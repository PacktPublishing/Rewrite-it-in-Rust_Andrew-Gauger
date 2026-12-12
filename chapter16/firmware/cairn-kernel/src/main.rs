//! cairn-kernel: Chapter 16's Rust kernel. It owns the hardware,
//! the vector table, and the executor, and runs V1's C modules as
//! tasks, each behind its own MPU fence (src/fence.rs).

#![no_std]
#![no_main]

mod board;
mod breaker;
mod fence;
mod v1;

use breaker::Breaker;
use defmt::{info, warn};
use embassy_executor::Spawner;
use embassy_stm32::interrupt;
use embassy_stm32::interrupt::Interrupt;
use embassy_stm32::rcc::mux::Adcsel;
use embassy_stm32::rcc::Sysclk;
use embassy_time::Timer;
use fence::{call_c, Domain};
use {defmt_rtt as _, panic_probe as _};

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

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let mut config = embassy_stm32::Config::default();
    config.rcc.hsi = true;
    config.rcc.sys = Sysclk::HSI; // 16 MHz, as V1 runs
    config.rcc.mux.adcsel = Adcsel::SYS; // as V1's adc_init sets it
    let p = embassy_stm32::init(config);

    fence::check_layout();
    fence::zero_v1_ram();
    board::init(p);
    fence::init();
    info!("cairn-kernel: V1's modules behind 6 MPU regions");

    call_c(&BOOT, fence::ALL, v1::app_init).unwrap();
    board::radio_listen();

    spawner.spawn(sensor().unwrap());
    spawner.spawn(radio().unwrap());
    spawner.spawn(power().unwrap());
    spawner.spawn(status().unwrap());
}

/// GPS lines, the accelerometer every 20 ms, a report every 10 s:
/// `sensor_poll` keeps V1's own timing.
#[embassy_executor::task]
async fn sensor() {
    let open = fence::SENSOR | fence::NMEA | fence::LOG;
    while call_c(&SENSOR, open, v1::sensor_poll).is_ok() {
        Timer::after_millis(5).await;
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
            Timer::after_millis(5).await;
        }
        let ota = unsafe { &v1::ota_state };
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

#[embassy_executor::task]
async fn power() {
    while call_c(&POWER, fence::POWER, v1::power_poll).is_ok() {
        Timer::after_millis(50).await;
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
}

#[interrupt]
fn UART4() {
    let _ = call_c(&GPS, fence::NMEA, v1::UART4_IRQHandler);
}

#[interrupt]
fn EXTI9_5() {
    let _ = call_c(&SENSOR, fence::SENSOR, v1::EXTI9_5_IRQHandler);
}
