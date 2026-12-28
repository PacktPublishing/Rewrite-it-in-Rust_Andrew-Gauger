//! The same counter as atomics. `swap(0)` reads and zeroes in one
//! step, so nothing lands between them, and interrupts are never
//! masked. The count and the peak are two atomics: each is whole,
//! but the pair is not one snapshot.
#![no_std]
#![no_main]

use core::sync::atomic::{AtomicU16, Ordering::Relaxed};

use cortex_m_rt::entry;
use embassy_stm32::interrupt;
use lost_peak as bench;
use {defmt_rtt as _, panic_probe as _};

static SHOCK_COUNT: AtomicU16 = AtomicU16::new(0);
static PEAK_MG: AtomicU16 = AtomicU16::new(0);

#[interrupt]
fn EXTI9_5() {
    bench::marker_high();
    let mg = bench::shock();
    SHOCK_COUNT.fetch_add(1, Relaxed);
    PEAK_MG.fetch_max(mg, Relaxed);
    bench::marker_low();
}

fn take() -> u16 {
    PEAK_MG.swap(0, Relaxed);
    SHOCK_COUNT.swap(0, Relaxed)
}

#[entry]
fn main() -> ! {
    let mut b = bench::init();
    bench::run(&mut b, "atomic", take)
}
