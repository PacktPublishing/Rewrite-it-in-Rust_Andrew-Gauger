use super::*;
use std::sync::Mutex;
use std::thread;

extern crate std;

// The state is global, as V1's was: one test at a time.
static ONE: Mutex<()> = Mutex::new(());

#[test]
fn the_clamp_clamps() {
    assert_eq!(temp_cc(2150), 2150);
    assert_eq!(temp_cc(-4500), -4500);
    assert_eq!(temp_cc(-5100), -5000); // V1: +125.00 C (D7)
    assert_eq!(temp_cc(-5000), -5000);
    assert_eq!(temp_cc(13000), 12500);
    assert_eq!(temp_cc(i32::MIN), -5000);
}

#[test]
fn peak_and_shock() {
    let _one = ONE.lock().unwrap();
    take_peak();
    take_shock();
    accel([10, -900, 30]);
    accel([2600, 0, 0]);
    accel([0, 0, -1000]);
    assert!(take_shock());
    assert!(!take_shock());
    assert_eq!(take_peak(), 2600);
    assert_eq!(take_peak(), 0);
    assert_eq!(next_wake_mg(), SHOCK_FLOOR_MG);
    accel([-i16::MAX, 0, 0]);
    assert_eq!(next_wake_mg(), 32767 + WAKE_STEP_MG);
    take_peak();
}

/// One sample peaks once per round while this thread keeps taking.
/// Returns the rounds whose peak no take reported.
fn race(take: fn() -> u16) -> u16 {
    use std::sync::Barrier;
    use std::sync::atomic::AtomicBool;
    const ROUNDS: u16 = 5_000;
    take();
    let start = Barrier::new(2);
    let written = AtomicBool::new(false);
    let mut lost = 0;
    thread::scope(|s| {
        s.spawn(|| {
            for round in 0..ROUNDS {
                start.wait();
                accel([1000 + round as i16, 0, 0]);
                written.store(true, Ordering::Release);
                start.wait();
            }
        });
        for round in 0..ROUNDS {
            start.wait();
            let mut seen = 0;
            while !written.load(Ordering::Acquire) {
                seen = seen.max(take());
            }
            seen = seen.max(take());
            if seen != 1000 + round {
                lost += 1;
            }
            written.store(false, Ordering::Relaxed);
            start.wait();
        }
    });
    lost
}

/// D2: with `swap`, some take reports every round's peak.
#[test]
fn a_take_racing_an_update_loses_nothing() {
    let _one = ONE.lock().unwrap();
    assert_eq!(race(take_peak), 0);
}

/// V1's `sample_take_peak`: read, then clear. A peak written between
/// the two is cleared unreported. Run with `--ignored`; how many it
/// loses depends on the machine.
fn v1_take_peak() -> u16 {
    let p = PEAK_MG.load(Ordering::Relaxed);
    core::hint::spin_loop();
    PEAK_MG.store(0, Ordering::Relaxed);
    p
}

#[test]
#[ignore = "V1's race: it loses peaks, a few per 5,000 rounds"]
fn v1s_take_loses_peaks() {
    let _one = ONE.lock().unwrap();
    let lost = race(v1_take_peak);
    std::println!("V1's take lost {lost} of 5000 peaks");
    assert!(lost > 0);
}
