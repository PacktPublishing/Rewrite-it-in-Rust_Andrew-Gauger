//! cairn-kernel: Chapter 16's Rust kernel. It owns the hardware,
//! the vector table, and the executor, and runs V1's C modules as
//! tasks, each behind its own MPU fence (src/fence.rs).

#![no_std]
#![no_main]

mod board;
mod breaker;
mod fence;
mod idle;
mod panic;
use cairn_v1_sys as v1;

use breaker::Breaker;
use defmt::{info, warn};
use core::mem::MaybeUninit;
use cortex_m_rt::entry;
use embassy_executor::raw::Executor;
use embassy_executor::Spawner;
use embassy_stm32::interrupt;
use embassy_stm32::interrupt::Interrupt;
use embassy_stm32::pac::rcc::vals::Stopwuck;
use embassy_stm32::rcc::mux::Adcsel;
use embassy_stm32::rcc::{LsConfig, LseDrive, LseMode};
use embassy_stm32::rcc::Sysclk;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{with_deadline, Duration, Instant, Timer};
use fence::{call_c, Domain};
use defmt_rtt as _;

static BOOT: Domain = Domain {
    name: "boot",
    bit: 0,
    irq: None,
};
static SENSOR: Domain = Domain {
    name: "sensor",
    bit: 1,
    irq: Some(Interrupt::EXTI9_5),
};
static GPS: Domain = Domain {
    name: "gps",
    bit: 2,
    irq: Some(Interrupt::UART4),
};
static RADIO: Domain = Domain {
    name: "radio",
    bit: 3,
    irq: Some(Interrupt::USART2),
};
static POWER: Domain = Domain {
    name: "power",
    bit: 4,
    irq: None,
};

/// The executor Embassy's `#[main]` would make, with the kernel's
/// own idle loop in place of Embassy's (src/idle.rs).
#[entry]
fn main() -> ! {
    static mut EXEC: MaybeUninit<Executor> = MaybeUninit::uninit();
    // What the executor does when a task wakes: SEV for WFE, or, for
    // Stop, a spare interrupt set pending (src/idle.rs).
    let exec: &'static Executor =
        EXEC.write(Executor::new(idle::PENDER as *mut ()));
    idle::init();
    exec.spawner().spawn(boot(exec.spawner()).unwrap());
    idle::run(exec)
}

#[embassy_executor::task]
async fn boot(spawner: Spawner) {
    let mut config = embassy_stm32::Config::default();
    config.rcc.hsi = true;
    config.rcc.sys = Sysclk::HSI; // 16 MHz, as V1 runs
    config.rcc.mux.adcsel = Adcsel::SYS; // as V1's adc_init sets it
    // The RTC on the Nucleo's X2 crystal: with `stop2`, it counts the
    // time asleep while the timer behind embassy-time is paused. Low
    // drive, the condition of the datasheet's Stop rows with the RTC
    // (DS10198 Rev 11, Tables 45 and 46).
    let mut ls = LsConfig::default_lse();
    if let Some(lse) = ls.lse.as_mut() {
        lse.mode = LseMode::Oscillator(LseDrive::Low);
    }
    config.rcc.ls = ls;
    #[cfg(feature = "stop2")]
    {
        // Stop at every idle, however short. With the default, 250
        // ms, a timer due sooner keeps the chip in Sleep.
        config.min_stop_pause = Duration::from_ticks(0);
    }
    let p = embassy_stm32::init(config);
    // Wake from Stop on HSI16, the clock everything here runs on. The
    // reset value is MSI at 4 MHz, and embassy-stm32 leaves it there.
    embassy_stm32::pac::RCC
        .cfgr()
        .modify(|w| w.set_stopwuck(Stopwuck::HSI));

    let last = panic::take();
    if let Some(r) = &last {
        warn!("last reset: {}", r);
    }
    fence::check_layout();
    fence::zero_v1_ram();
    let mut bus = board::init(p);
    if let Some(r) = &last {
        board::radio_send(&panic::frame(r));
    }
    fence::init();
    info!("cairn-kernel: V1's modules behind 6 MPU regions");

    bus.lend(&BOOT, || call_c(&BOOT, fence::ALL, v1::app_init))
        .unwrap();
    board::radio_listen();

    spawner.spawn(sensor(bus).unwrap());
    spawner.spawn(radio().unwrap());
    spawner.spawn(power().unwrap());
    spawner.spawn(status().unwrap());
    #[cfg(feature = "stop2")]
    spawner.spawn(radio_window().unwrap());
    #[cfg(feature = "drill")]
    if last.is_none() {
        spawner.spawn(drill().unwrap());
    }
    panic::boot_ok();
}

/// D1's 65th byte, as a Rust index: a bounds-check panic.
#[cfg(feature = "drill")]
#[embassy_executor::task]
async fn drill() {
    Timer::after_secs(25).await;
    #[cfg(feature = "drill-fault")]
    {
        warn!("drill: udf");
        cortex_m::asm::udf();
    }
    #[cfg(not(feature = "drill-fault"))]
    {
        let rx_buf = [0u8; 64];
        let index = core::hint::black_box(64);
        warn!("drill: rx_buf[{=usize}]", index);
        let byte = rx_buf[index];
        info!("drill: read {=u8}", byte);
    }
}

/// A task waits for its interrupt, not for a timer: V1's handlers
/// already hand over whole NMEA lines, whole radio messages, and the
/// accelerometer's INT1. Each wrapper below signals after its call.
type Wake = Signal<CriticalSectionRawMutex, ()>;
static SENSOR_WAKE: Wake = Signal::new();
static RADIO_WAKE: Wake = Signal::new();

/// The longest the sensor task sleeps with no interrupt. V1's
/// accelerometer poll needs it often; on the wake-up interrupt, only
/// the reading's deadline is left, and a second late is on time.
#[cfg(not(accel_wake))]
const SENSOR_TICK: Duration = Duration::from_millis(5);
#[cfg(accel_wake)]
const SENSOR_TICK: Duration = Duration::from_secs(1);

/// GPS lines, the accelerometer, a reading every REPORT_MS:
/// `sensor_poll` keeps V1's own timing. A reading may have gone into
/// ringlog, so the radio looks after every call.
///
/// The tick keeps a fixed grid: an interrupt in between, or the time
/// the call takes, does not move the next one. The task owns I2C1
/// and lends it to `sensor_poll` for each call.
#[embassy_executor::task]
async fn sensor(mut bus: board::Bus) {
    let open = fence::SENSOR | fence::NMEA | fence::LOG;
    let mut tick = Instant::now() + SENSOR_TICK;
    while bus
        .lend(&SENSOR, || call_c(&SENSOR, open, v1::sensor_poll))
        .is_ok()
    {
        RADIO_WAKE.signal(());
        let _ = with_deadline(tick, SENSOR_WAKE.wait()).await;
        while tick <= Instant::now() {
            tick += SENSOR_TICK;
        }
    }
    warn!("sensor: stopped");
}

/// Update messages in, frames out. `radio_poll` calls `ota_handle`
/// and `ringlog_pop` itself, so its fence opens theirs too. After a
/// fault, the radio restarts on the breaker's schedule.
#[embassy_executor::task]
async fn radio() {
    let open = fence::RADIO | fence::OTA | fence::LOG;
    let mut breaker = Breaker::new();
    loop {
        while call_c(&RADIO, open, v1::radio_poll).is_ok() {
            RADIO_WAKE.wait().await;
        }
        let ota = unsafe { &*core::ptr::addr_of!(v1::ota_state) };
        warn!(
            "radio: stopped. ota_state: write_addr={=u32:#010x} \
             received={=u32} active={=u32}",
            ota.write_addr, ota.received, ota.active
        );
        let (wait, tripped) = breaker.failed();
        if tripped {
            warn!("radio: breaker open, one try per hour");
        }
        warn!(
            "radio: failure {=u32}, restart in {=u64}s",
            breaker.failures(),
            wait.as_secs()
        );
        Timer::after(wait).await;
        fence::restart(&RADIO, fence::RADIO);
        breaker.restarted();
        info!("radio: restarted");
    }
}

/// Signalled by `uart2_write` (src/board.rs): the radio sent.
pub static RADIO_SENT: Wake = Signal::new();

/// USART2 cannot receive in Stop 2 (DS10198 Rev 11, Table 4). After
/// each send the radio listens for a reply, so the chip stays out of
/// Stop for the window a report takes (5.5 s, from Quectel's figures
/// for a report from PSM), and longer if it sends again.
#[cfg(feature = "stop2")]
#[embassy_executor::task]
async fn radio_window() {
    use embassy_stm32::rcc::{StopMode, WakeGuard};
    use embassy_time::with_timeout;
    const WINDOW: Duration = Duration::from_millis(5500);
    loop {
        RADIO_SENT.wait().await;
        // A Stop 1 count blocks both Stop modes: Sleep only.
        let _listening = WakeGuard::new(StopMode::Stop1);
        while with_timeout(WINDOW, RADIO_SENT.wait()).await.is_ok() {}
    }
}

/// `power_poll` does its work every 500 ms, so it runs every 500.
#[embassy_executor::task]
async fn power() {
    while call_c(&POWER, fence::POWER, v1::power_poll).is_ok() {
        Timer::after_millis(500).await;
    }
    warn!("power: stopped");
}

/// Once every 10 s, which domains still run.
#[embassy_executor::task]
async fn status() {
    loop {
        Timer::after_secs(10).await;
        let up = |d: &Domain| !fence::failed(d);
        info!(
            "up {=u64}s: sensor={} gps={} radio={} power={}",
            embassy_time::Instant::now().as_secs(),
            up(&SENSOR),
            up(&GPS),
            up(&RADIO),
            up(&POWER)
        );
    }
}

// The kernel owns the vector table. Each of V1's interrupt handlers
// runs behind its own module's fence, and nothing else.

#[interrupt]
fn USART2() {
    let _ = call_c(&RADIO, fence::RADIO, v1::USART2_IRQHandler);
    RADIO_WAKE.signal(()); // after a fault too: the task sees it
}

#[interrupt]
fn UART4() {
    let _ = call_c(&GPS, fence::NMEA, v1::UART4_IRQHandler);
    SENSOR_WAKE.signal(());
}

#[interrupt]
fn EXTI9_5() {
    let _ = call_c(&SENSOR, fence::SENSOR, v1::EXTI9_5_IRQHandler);
    SENSOR_WAKE.signal(());
}
