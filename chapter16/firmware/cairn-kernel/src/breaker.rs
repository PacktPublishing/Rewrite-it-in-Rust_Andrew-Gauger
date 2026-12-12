//! When to restart a domain that faulted. Each restart costs
//! energy, and a fault that came back once will likely come back
//! again. So the kernel waits longer after each failure, and after
//! enough of them in a row it tries only once an hour.

use embassy_time::{Duration, Instant};

/// The first wait. Each failure after it doubles the wait.
const FIRST: Duration = Duration::from_secs(2);
/// Failures in a row before the breaker opens.
const TRIP_AFTER: u32 = 5;
/// While open, one try per cooldown.
const COOLDOWN: Duration = Duration::from_secs(3600);
/// Up this long without a fault, and the count starts over.
const HEALTHY: Duration = Duration::from_secs(600);

pub struct Breaker {
    failures: u32,
    up_since: Instant,
}

impl Breaker {
    pub fn new() -> Self {
        Self {
            failures: 0,
            up_since: Instant::now(),
        }
    }

    /// The domain faulted. Returns how long to wait before
    /// restarting it, and whether the breaker is open.
    pub fn failed(&mut self) -> (Duration, bool) {
        if self.up_since.elapsed() >= HEALTHY {
            self.failures = 0;
        }
        self.failures += 1;
        if self.failures > TRIP_AFTER {
            return (COOLDOWN, true);
        }
        (FIRST * (1 << (self.failures - 1)), false)
    }

    /// The domain is running again.
    pub fn restarted(&mut self) {
        self.up_since = Instant::now();
    }

    pub fn failures(&self) -> u32 {
        self.failures
    }
}
