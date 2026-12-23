//! V1's `sample.c`, ported as written: two `volatile` globals, a
//! read-modify-write in the handler, and a take that reads, then
//! zeroes. An interrupt between the read and the zero is lost.
#![no_std]
#![no_main]

use cortex_m_rt::entry;
use embassy_stm32::interrupt;
use lost_peak as bench;
use {defmt_rtt as _, panic_probe as _};

static mut SHOCK_COUNT: u16 = 0;
static mut PEAK_MG: u16 = 0;

#[interrupt]
fn EXTI9_5() {
    bench::marker_high();
    let mg = bench::shock();
    // SAFETY: none that holds. This is V1's code, race and all.
    unsafe {
        let count = &raw mut SHOCK_COUNT;
        count.write_volatile(count.read_volatile().wrapping_add(1));
        let peak = &raw mut PEAK_MG;
        if mg > peak.read_volatile() {
            peak.write_volatile(mg);
        }
    }
    bench::marker_low();
}

/// `sample_take_shock` and `sample_take_peak`: read, then zero.
fn take() -> u16 {
    // SAFETY: none that holds; see the handler.
    unsafe {
        let count = &raw mut SHOCK_COUNT;
        let n = count.read_volatile();
        count.write_volatile(0);
        let peak = &raw mut PEAK_MG;
        let _ = peak.read_volatile();
        peak.write_volatile(0);
        n
    }
}

#[entry]
fn main() -> ! {
    let mut b = bench::init();
    bench::run(&mut b, "volatile", take)
}
