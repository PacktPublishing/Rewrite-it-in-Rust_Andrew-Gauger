//! Pin finder for the logic analyzer: which CN10 pin is which.
//!
//! Every Arduino pin from D2 to D13 sends bursts of its own number
//! of pulses: D4 four, D5 five, D7 seven, and so on. Pulses are
//! 0.5 ms high and 0.5 ms low; bursts are 20 ms apart. Count the
//! pulses in one burst on a lead, and that is its Arduino pin. A
//! flat lead is on a pin this program leaves alone.
//!
//! D7 (PA8) is not driven by default: the accelerometer's INT1
//! drives it too, and two outputs must not fight. Its weak pull-up
//! and pull-down are switched instead, which an analyzer whose
//! inputs float high can overpower (seen on the bench, 2026-12-22).
//! With INT1 unplugged from D7, build with `--features drive-d7` to
//! drive it push-pull and see its seven pulses.
//!
//! Left alone: D0 and D1 (the ST-LINK's serial port), D14 and D15
//! (the I2C bus, with both sensors on it).

#![no_std]
#![no_main]

use defmt::info;
use embassy_executor::Spawner;
use embassy_stm32::gpio::{AnyPin, Flex, Level, Output, Pull, Speed};
use embassy_stm32::Peri;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_stm32::init(Default::default());
    let out = |pin: Peri<'static, AnyPin>| {
        Output::new(pin, Level::Low, Speed::Low)
    };
    // (Arduino number, pin), driven push-pull.
    let mut pins = [
        (2, out(p.PA10.into())),
        (3, out(p.PB3.into())),
        (4, out(p.PB5.into())),
        (5, out(p.PB4.into())),
        (6, out(p.PB10.into())),
        (8, out(p.PA9.into())),
        (9, out(p.PC7.into())),
        (10, out(p.PB6.into())),
        (11, out(p.PA7.into())),
        (12, out(p.PA6.into())),
        (13, out(p.PA5.into())),
    ];
    let mut d7 = Flex::new(p.PA8);
    d7.set_as_input(Pull::Down);
    #[cfg(feature = "drive-d7")]
    {
        d7.set_low();
        d7.set_as_output(Speed::Low);
    }

    info!("pin finder: D2..D13 pulse their own number; D7 by pull-up");
    loop {
        for k in 1..=13 {
            for (n, pin) in pins.iter_mut() {
                if *n >= k {
                    pin.set_high();
                }
            }
            if k <= 7 {
                d7_high(&mut d7);
            }
            Timer::after_micros(500).await;
            for (_, pin) in pins.iter_mut() {
                pin.set_low();
            }
            d7_low(&mut d7);
            Timer::after_micros(500).await;
        }
        Timer::after_millis(20).await;
    }
}

#[cfg(not(feature = "drive-d7"))]
fn d7_high(d7: &mut Flex<'_>) {
    d7.set_as_input(Pull::Up);
}

#[cfg(not(feature = "drive-d7"))]
fn d7_low(d7: &mut Flex<'_>) {
    d7.set_as_input(Pull::Down);
}

#[cfg(feature = "drive-d7")]
fn d7_high(d7: &mut Flex<'_>) {
    d7.set_high();
}

#[cfg(feature = "drive-d7")]
fn d7_low(d7: &mut Flex<'_>) {
    d7.set_low();
}
