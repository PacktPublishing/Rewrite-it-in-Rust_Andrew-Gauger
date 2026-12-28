//! When the log sends: at each check-in, or on an alert, through a
//! token bucket of one that refills an hour after it is spent. Once a
//! batch opens it sends everything unsent, then closes.

/// Flags that ask for a batch now: a shock, or no temperature.
pub const ALERT_FLAGS: u8 =
    cairn_wire::flags::SHOCK | cairn_wire::flags::NO_TEMP_RH;
pub const HOUR_MS: u32 = 3_600_000;

pub struct Batches {
    checkin_ms: u32,
    last_checkin: u32,
    token_at: u32,
    alert: bool,
    open: bool,
}

impl Batches {
    /// Check-ins every `checkin_ms`, the first that long after `now`.
    pub const fn new(checkin_ms: u32, now: u32) -> Self {
        Batches {
            checkin_ms,
            last_checkin: now,
            token_at: now,
            alert: false,
            open: false,
        }
    }

    /// A reading was logged with `flags`.
    pub fn pushed(&mut self, flags: u8) {
        if flags & ALERT_FLAGS != 0 {
            self.alert = true;
        }
    }

    /// Whether a batch is open now. Opens one at a check-in, or for a
    /// waiting alert if the bucket has its token.
    pub fn open(&mut self, now: u32) -> bool {
        if self.open {
            return true;
        }
        if now.wrapping_sub(self.last_checkin) >= self.checkin_ms {
            self.last_checkin = now;
            self.open = true;
        } else if self.alert
            && now.wrapping_sub(self.token_at) < 1 << 31
        {
            self.token_at = now.wrapping_add(HOUR_MS);
            self.open = true;
        }
        if self.open {
            self.alert = false;
        }
        self.open
    }

    /// The batch sent everything.
    pub fn close(&mut self) {
        self.open = false;
    }
}
