//! The bench around D2: clocks, the pulse train, the interrupt, the
//! marker pin, and the count. Each program in `src/bin` supplies the
//! shared state, the handler's update, and the main loop's take.
//!
//! - TIM3_CH1 on PB4 (D5): a 20 kHz square wave, jumpered to PA8.
//! - PA8 (D7): EXTI8, rising edge, the shock interrupt.
//! - PB5 (D4): high from the handler's first line to its last.
//! - `TRUTH`: every interrupt, counted by the handler alone.
#![no_std]

use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use cortex_m::peripheral::DWT;
use embassy_stm32::gpio::{
    Input, Level, Output, OutputType, Pull, Speed,
};
use embassy_stm32::interrupt::{InterruptExt, Priority};
use embassy_stm32::peripherals::TIM3;
use embassy_stm32::rcc::Sysclk;
use embassy_stm32::time::Hertz;
use embassy_stm32::timer::low_level::CountingMode;
use embassy_stm32::timer::simple_pwm::{PwmPin, SimplePwm};
use embassy_stm32::{interrupt, pac};

pub const PULSE_HZ: u32 = 20_000;
pub const RUN_SECS: u32 = 10;
const CLOCK_HZ: u32 = 16_000_000; // HSI16, as V1 runs

/// Every interrupt. Written only by the handler, so a plain load
/// and store cannot race: nothing preempts the handler.
static TRUTH: AtomicU32 = AtomicU32::new(0);

pub struct Bench {
    pwm: SimplePwm<'static, TIM3>,
}

pub fn init() -> Bench {
    let mut config = embassy_stm32::Config::default();
    config.rcc.hsi = true;
    config.rcc.sys = Sysclk::HSI;
    let p = embassy_stm32::init(config);

    // The marker and the input keep their modes for the whole run.
    let marker = Output::new(p.PB5, Level::Low, Speed::VeryHigh);
    core::mem::forget(marker);
    core::mem::forget(Input::new(p.PA8, Pull::None));

    let pin = PwmPin::new(p.PB4, OutputType::PushPull);
    let pwm = SimplePwm::new(
        p.TIM3,
        Some(pin),
        None,
        None,
        None,
        Hertz(PULSE_HZ),
        CountingMode::EdgeAlignedUp,
    );

    pac::RCC.apb2enr().modify(|w| w.set_syscfgen(true));
    pac::SYSCFG.exticr(2).modify(|w| w.set_exti(0, 0)); // PA8
    pac::EXTI.rtsr(0).modify(|w| w.set_line(8, true));
    interrupt::EXTI9_5.set_priority(Priority::P1);

    let mut cp = cortex_m::Peripherals::take().unwrap();
    cp.DCB.enable_trace();
    cp.DWT.enable_cycle_counter();
    Bench { pwm }
}

#[inline(always)]
pub fn marker_high() {
    pac::GPIOB.bsrr().write(|w| w.set_bs(5, true));
}

#[inline(always)]
pub fn marker_low() {
    pac::GPIOB.bsrr().write(|w| w.set_br(5, true));
}

/// Clears EXTI8's pending bit, and returns this shock's reading: a
/// made-up magnitude in mg, different each time.
#[inline(always)]
pub fn shock() -> u16 {
    pac::EXTI.pr(0).write(|w| w.set_line(8, true));
    let n = TRUTH.load(Relaxed).wrapping_add(1);
    TRUTH.store(n, Relaxed);
    (n % 1999) as u16 + 1
}

/// Runs the pulse train for `RUN_SECS`, calling `take` as fast as the
/// loop goes, as `sample_take_shock` would if it never slept. Then
/// stops, takes what is left, and reports.
pub fn run(
    b: &mut Bench,
    name: &str,
    mut take: impl FnMut() -> u16,
) -> ! {
    let mut taken: u32 = 0;
    pac::EXTI.imr(0).modify(|w| w.set_line(8, true));
    unsafe { interrupt::EXTI9_5.enable() };
    {
        let mut ch = b.pwm.ch1();
        ch.set_duty_cycle_percent(50);
        ch.enable();
    }

    let mut last = DWT::cycle_count();
    let mut elapsed: u64 = 0;
    let end = u64::from(RUN_SECS) * u64::from(CLOCK_HZ);
    // The pulses and the CPU share one clock, so a loop of fixed
    // length meets every edge at the same instruction. V1's superloop
    // never runs the same length twice; a spin of 0 to 255 cycles
    // stands in.
    let mut seed: u32 = 0x2545_f491;
    while elapsed < end {
        taken += u32::from(take());
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        cortex_m::asm::delay(seed & 0xff);
        let now = DWT::cycle_count();
        elapsed += u64::from(now.wrapping_sub(last));
        last = now;
    }

    b.pwm.ch1().disable();
    interrupt::EXTI9_5.disable();
    pac::EXTI.imr(0).modify(|w| w.set_line(8, false));
    taken += u32::from(take());

    let truth = TRUTH.load(Relaxed);
    let lost = truth - taken;
    defmt::info!(
        "{=str}: {=u32} interrupts in {=u32} s at {=u32} Hz; \
         {=u32} counted, {=u32} lost",
        name,
        truth,
        RUN_SECS,
        PULSE_HZ,
        taken,
        lost
    );
    loop {
        cortex_m::asm::wfi();
    }
}
