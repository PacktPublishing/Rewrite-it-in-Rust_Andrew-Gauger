//! V1's names and signatures (`nmea.h`) for the C that still calls
//! them. `nmea_init`, `nmea_poll` and `UART4_IRQHandler` are the
//! kernel's: they touch the UART and the clock.

use core::cell::UnsafeCell;
use core::ffi::{CStr, c_char};

use super::{Fix, Tracker};

struct Shared(UnsafeCell<Tracker>);

// SAFETY: one context uses the tracker: the sensor task, whose C
// calls `nmea_poll` and `nmea_fix`, and V1's host test. The UART
// interrupt never touches it.
unsafe impl Sync for Shared {}

static TRACKER: Shared = Shared(UnsafeCell::new(Tracker::new()));

/// One line into the fix, from the sensor task.
pub fn line(line: &[u8], now_ms: u32) {
    // SAFETY: see `Shared`.
    let _ = unsafe { &mut *TRACKER.0.get() }.line(line, now_ms);
}

/// # Safety
/// `line` is a NUL-terminated string, as V1's callers pass.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nmea_parse(line: *mut c_char, now_ms: u32) {
    let s = unsafe { CStr::from_ptr(line) };
    self::line(s.to_bytes(), now_ms);
}

/// The fix, at a fixed address: `app.c` reads it through the pointer.
#[unsafe(no_mangle)]
pub extern "C" fn nmea_fix() -> *const Fix {
    // SAFETY: see `Shared`.
    unsafe { (*TRACKER.0.get()).fix() }
}
