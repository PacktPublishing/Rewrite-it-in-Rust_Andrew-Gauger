//! The same counter behind `critical_section::Mutex`. The take
//! masks interrupts for its read and its zero, so no interrupt
//! lands between them; it waits, and runs after.
#![no_std]
#![no_main]

use core::cell::Cell;

use cortex_m_rt::entry;
use critical_section::Mutex;
use embassy_stm32::interrupt;
use lost_peak as bench;
use {defmt_rtt as _, panic_probe as _};

static SHOCK_COUNT: Mutex<Cell<u16>> = Mutex::new(Cell::new(0));
static PEAK_MG: Mutex<Cell<u16>> = Mutex::new(Cell::new(0));

#[interrupt]
fn EXTI9_5() {
    bench::marker_high();
    let mg = bench::shock();
    critical_section::with(|cs| {
        let count = SHOCK_COUNT.borrow(cs);
        count.set(count.get().wrapping_add(1));
        let peak = PEAK_MG.borrow(cs);
        peak.set(peak.get().max(mg));
    });
    bench::marker_low();
}

fn take() -> u16 {
    critical_section::with(|cs| {
        PEAK_MG.borrow(cs).set(0);
        SHOCK_COUNT.borrow(cs).replace(0)
    })
}

#[entry]
fn main() -> ! {
    let mut b = bench::init();
    bench::run(&mut b, "critical", take)
}
