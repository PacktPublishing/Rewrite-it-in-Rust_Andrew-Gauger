//! V1's `sample.c`: raw values to engineering units, and the shock
//! rule. The peak and the shock are shared with the accelerometer's
//! interrupt, so they are atomics: a take is one `swap`, and an
//! interrupt between reading the peak and clearing it can no longer
//! lose a sample (D2). The clamp clamps (D7).
#![no_std]

use core::sync::atomic::{AtomicBool, AtomicU16, Ordering};

/// The customer's two shock settings, compiled in until Chapter 21's
/// signed settings arrive: the floor a peak must clear to be
/// recorded at all, and the shock that sets the reading's flag.
pub const SHOCK_FLOOR_MG: u16 = 500;
pub const SHOCK_LIMIT_MG: u16 = 2500;

/// The range the cloud accepts, in hundredths of a degree.
pub const TEMP_MIN_CC: i32 = -5000;
pub const TEMP_MAX_CC: i32 = 12500;

/// One step of the accelerometer's wake-up threshold at ±4 g, in mg,
/// rounded up: the ratchet moves at least this far past a peak.
pub const WAKE_STEP_MG: u16 = 63;

static LAST_MG: AtomicU16 = AtomicU16::new(0);
static PEAK_MG: AtomicU16 = AtomicU16::new(0);
static SHOCKED: AtomicBool = AtomicBool::new(false);
static WOKE: AtomicBool = AtomicBool::new(false);

/// A temperature clamped to the range the cloud accepts.
pub fn temp_cc(centi_c: i32) -> i16 {
    centi_c.clamp(TEMP_MIN_CC, TEMP_MAX_CC) as i16
}

/// One accelerometer sample, in mg per axis.
pub fn accel(xyz: [i16; 3]) {
    let mg = xyz.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
    LAST_MG.store(mg, Ordering::Relaxed);
    PEAK_MG.fetch_max(mg, Ordering::Relaxed);
    if mg > SHOCK_LIMIT_MG {
        SHOCKED.store(true, Ordering::Relaxed);
    }
}

/// The peak for this report, and a new window.
pub fn take_peak() -> u16 {
    PEAK_MG.swap(0, Ordering::Relaxed)
}

/// Whether a shock came since the last call.
pub fn take_shock() -> bool {
    SHOCKED.swap(false, Ordering::Relaxed)
}

/// The peak so far, for the ratchet.
pub fn peak() -> u16 {
    PEAK_MG.load(Ordering::Relaxed)
}

/// Where the ratchet sets the wake-up threshold next: a step past
/// the peak so far, and never below the floor.
pub fn next_wake_mg() -> u16 {
    peak().saturating_add(WAKE_STEP_MG).max(SHOCK_FLOOR_MG)
}

/// The accelerometer's INT1, polled build: count a shock and keep
/// the last sample as a peak, as V1's handler did.
pub fn on_shock() {
    SHOCKED.store(true, Ordering::Relaxed);
    let last = LAST_MG.load(Ordering::Relaxed);
    PEAK_MG.fetch_max(last, Ordering::Relaxed);
}

/// The accelerometer's INT1, ratchet build (`ACCEL_WAKE`): only note
/// it. The task reads the sample, since I2C1 is the task's.
pub fn on_wake() {
    WOKE.store(true, Ordering::Relaxed);
}

/// Whether INT1 fired since the last call.
pub fn take_wake() -> bool {
    WOKE.swap(false, Ordering::Relaxed)
}

#[cfg(feature = "v1-abi")]
pub mod ffi;

#[cfg(test)]
mod tests;
