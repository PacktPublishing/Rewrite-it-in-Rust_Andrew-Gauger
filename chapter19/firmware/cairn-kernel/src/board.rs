//! V1's board layer, `board.h` and `flash.h`, provided by the kernel.
//! V1's `board.c` and `flash.c` set up registers by hand; here the
//! kernel owns the peripherals, through embassy-stm32. I2C1 went to
//! Rust with the sensor modules; the radio's USART2, the ADC, and
//! flash are still called from C.

use core::cell::UnsafeCell;
use core::ops::{Deref, DerefMut};
use core::slice;

use defmt::{error, warn};
use embassy_stm32::adc::{Adc, SampleTime};
use embassy_stm32::flash::{Blocking as FlashBlocking, Flash};
use embassy_stm32::gpio::{Input, Pull};
use embassy_stm32::i2c::{self, I2c, Master};
use embassy_stm32::interrupt::{self, InterruptExt, Priority};
use embassy_stm32::mode::Blocking;
use embassy_stm32::peripherals::{ADC1, PA4};
use embassy_stm32::usart::{self, Uart, UartRx};
use embassy_stm32::{pac, Peri, Peripherals};
use embassy_time::Instant;

/// A peripheral that exactly one caller uses: V1 calls USART2 only
/// from `radio_poll` (and the kernel once, at boot, before it: see
/// `radio_send`), the ADC only from `power_poll`, and so on.
struct Owned<T>(UnsafeCell<Option<T>>);
unsafe impl<T> Sync for Owned<T> {}

impl<T> Owned<T> {
    const fn new() -> Self {
        Self(UnsafeCell::new(None))
    }
    fn put(&self, v: T) {
        unsafe { *self.0.get() = Some(v) };
    }
    #[allow(clippy::mut_from_ref)]
    fn get(&self) -> &mut T {
        unsafe { (*self.0.get()).as_mut().unwrap() }
    }
}

static USART2: Owned<Uart<'static, Blocking>> = Owned::new();
static UART4: Owned<UartRx<'static, Blocking>> = Owned::new();
static ADC: Owned<(Adc<'static, ADC1>, Peri<'static, PA4>)> =
    Owned::new();
static FLASH: Owned<Flash<'static, FlashBlocking>> = Owned::new();
static SHOCK_PIN: Owned<Input<'static>> = Owned::new();

type I2c1 = I2c<'static, Blocking, Master>;

/// I2C1. The sensor task owns it: since `app.c` was ported, no C
/// uses the bus, and the lease Chapter 17 built for it is gone.
pub struct Bus(I2c1);

impl Deref for Bus {
    type Target = I2c1;
    fn deref(&self) -> &I2c1 {
        &self.0
    }
}

impl DerefMut for Bus {
    fn deref_mut(&mut self) -> &mut I2c1 {
        &mut self.0
    }
}

/// The flash, for the log (src/ported.rs). The radio's C stages an
/// update through `flash_program` below; Chapter 21 keeps the two
/// apart.
pub(crate) fn flash() -> &'static mut Flash<'static, FlashBlocking> {
    FLASH.get()
}

const STAGING: u32 = 0x0008_0000; // offset of 0x08080000
const STAGING_SIZE: u32 = 0x0002_0000;

/// What V1's `board_init` did, before any C runs. The I2C bus comes
/// back to the caller, who lends it to C.
pub fn init(p: Peripherals) -> Bus {
    let i2c = I2c::new_blocking(
        p.I2C1,
        p.PB8,
        p.PB9,
        i2c::Config::default(),
    );

    let uart = usart::Config::default(); // 115200 8N1
    USART2.put(
        Uart::new_blocking(p.USART2, p.PA3, p.PA2, uart).unwrap(),
    );
    let mut gps = usart::Config::default();
    gps.baudrate = 9600;
    UART4.put(UartRx::new_blocking(p.UART4, p.PA1, gps).unwrap());

    ADC.put((Adc::new(p.ADC1), p.PA4));
    FLASH.put(Flash::new_blocking(p.FLASH));
    SHOCK_PIN.put(Input::new(p.PA8, Pull::None));
    Bus(i2c)
}

/// V1's interrupts run below the MemManage fault (priority 0), so a
/// fault in one can preempt it rather than escalate to HardFault.
const V1_IRQ: Priority = Priority::P2;

/// V1's `board_init` also enabled the radio's receive interrupt.
/// The kernel's one write to the radio: the panic report, at boot,
/// before `radio_poll` first runs, so it never splits one of V1's
/// frames.
pub fn radio_send(frame: &[u8]) {
    let _ = USART2.get().blocking_write(frame);
}

pub fn radio_listen() {
    pac::USART2.cr1().modify(|w| w.set_rxneie(true));
    interrupt::USART2.set_priority(V1_IRQ);
    unsafe { interrupt::USART2.enable() };
}

#[unsafe(no_mangle)]
extern "C" fn board_init() {}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn millis() -> u32 {
    Instant::now().as_millis() as u32
}

#[unsafe(no_mangle)]
unsafe extern "C" fn uart2_write(p: *const u8, n: usize) {
    // SAFETY: board.h's contract: p points at n readable bytes.
    let data = unsafe { slice::from_raw_parts(p, n) };
    let _ = USART2.get().blocking_write(data);
    crate::RADIO_SENT.signal(());
}

#[unsafe(no_mangle)]
pub(crate) extern "C" fn uart4_init() {
    pac::UART4.cr1().modify(|w| w.set_rxneie(true));
    interrupt::UART4.set_priority(V1_IRQ);
    unsafe { interrupt::UART4.enable() };
}

/// INT1 from the accelerometer on PA8, rising edge.
#[unsafe(no_mangle)]
pub(crate) extern "C" fn exti8_init() {
    pac::RCC.apb2enr().modify(|w| w.set_syscfgen(true));
    pac::SYSCFG.exticr(2).modify(|w| w.set_exti(0, 0)); // port A
    pac::EXTI.imr(0).modify(|w| w.set_line(8, true));
    pac::EXTI.rtsr(0).modify(|w| w.set_line(8, true));
    interrupt::EXTI9_5.set_priority(V1_IRQ);
    unsafe { interrupt::EXTI9_5.enable() };
}

#[unsafe(no_mangle)]
pub extern "C" fn exti8_clear() {
    pac::EXTI.pr(0).write(|w| w.set_line(8, true));
}

#[unsafe(no_mangle)]
extern "C" fn adc_init() {}

/// The battery divider on PA4, ADC1 channel 9.
#[unsafe(no_mangle)]
extern "C" fn adc_read() -> u16 {
    let (adc, pin) = ADC.get();
    adc.blocking_read(pin, SampleTime::CYCLES640_5)
}

#[unsafe(no_mangle)]
extern "C" fn flash_unlock() {}

#[unsafe(no_mangle)]
extern "C" fn flash_erase_staging() {
    let end = STAGING + STAGING_SIZE;
    if let Err(e) = FLASH.get().blocking_erase(STAGING, end) {
        error!("flash: erase failed: {}", e);
    }
}

/// Writes `n` bytes in 8-byte double words, the last one padded with
/// erased bytes, as V1's `flash.c` did. Unlike V1, it refuses any
/// address outside the staging area.
#[unsafe(no_mangle)]
unsafe extern "C" fn flash_program(
    addr: u32,
    p: *const u8,
    n: usize,
) {
    let off = addr.wrapping_sub(0x0800_0000);
    let inside = off >= STAGING
        && off % 8 == 0
        && off as u64 + n as u64 <= (STAGING + STAGING_SIZE) as u64;
    if !inside {
        warn!("flash: refused {} bytes at {=u32:#010x}", n, addr);
        return;
    }
    // SAFETY: board.h's contract: p points at n readable bytes.
    let data = unsafe { slice::from_raw_parts(p, n) };
    for (i, chunk) in data.chunks(8).enumerate() {
        let mut word = [0xff; 8];
        word[..chunk.len()].copy_from_slice(chunk);
        let at = off + 8 * i as u32;
        if let Err(e) = FLASH.get().blocking_write(at, &word) {
            error!("flash: write at {=u32:#x} failed: {}", at, e);
            return;
        }
    }
}

/// V1 copies the staged image over itself here. The kernel has no
/// bootloader to do that safely until Chapter 21, so it says what it
/// was asked and restarts on the image it has.
#[unsafe(no_mangle)]
extern "C" fn flash_apply_image(len: u32) -> ! {
    warn!("ota: {} bytes staged; no bootloader yet, restarting", len);
    cortex_m::peripheral::SCB::sys_reset()
}
