//! The customer's settings, as the device accepts them.
//!
//! Settings come over the radio at a check-in, so they are input
//! from outside the device. A new set replaces the current one only
//! if it parses, its version is newer, and every value is inside the
//! bounds the hardware allows. Anything else keeps the last good set.
//!
//! Not here: the signature. *Chapter 21* signs the settings with the
//! same key path as the firmware images, and checks it before
//! `accept` runs.
//!
//! The message, little-endian, 10 bytes:
//!
//! | Offset | Field | Type |
//! |---|---|---|
//! | 0 | `b'S'` | u8 |
//! | 1 | version | u32 |
//! | 5 | shock floor, mg | u16 |
//! | 7 | shock limit, mg | u16 |
//! | 9 | reports a day | u8 |
#![no_std]

/// The settings the device runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub version: u32,
    /// Where the accelerometer's wake-up threshold starts after each
    /// report, and the ratchet climbs from.
    pub shock_floor_mg: u16,
    /// A window's peak at or above this sets the shock flag.
    pub shock_limit_mg: u16,
    /// Uploads of the flash log a day; each is also a check-in.
    pub reports_a_day: u8,
}

/// What a device ships with: V1's 500 mg threshold, a 2.5 g limit,
/// and four reports a day (Chapter 16, H5).
pub const DEFAULT: Settings = Settings {
    version: 0,
    shock_floor_mg: 500,
    shock_limit_mg: 2500,
    reports_a_day: 4,
};

/// Why a new set was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Not 10 bytes, or not a settings message.
    Malformed,
    /// Not newer than the set in use: a replay, or out of order.
    Stale,
    /// The IIS2DLPC's threshold is 1 to 63 steps of 62.5 mg at
    /// ±4 g (DS12249 Rev 4).
    Floor(u16),
    /// Above the floor, and inside the ±4 g full scale.
    Limit(u16),
    /// At least one a day, at most one an hour.
    Reports(u8),
}

pub const FLOOR_MG: core::ops::RangeInclusive<u16> = 63..=3937;
pub const FULL_SCALE_MG: u16 = 4000;
pub const REPORTS_A_DAY: core::ops::RangeInclusive<u8> = 1..=24;

/// Reads a settings message. Checks its shape and its bounds; not
/// its version, which needs the set in use.
pub fn parse(msg: &[u8]) -> Result<Settings, Refused> {
    let msg: &[u8; 10] =
        msg.try_into().map_err(|_| Refused::Malformed)?;
    if msg[0] != b'S' {
        return Err(Refused::Malformed);
    }
    let u16_at = |i: usize| u16::from_le_bytes([msg[i], msg[i + 1]]);
    let s = Settings {
        version: u32::from_le_bytes([msg[1], msg[2], msg[3], msg[4]]),
        shock_floor_mg: u16_at(5),
        shock_limit_mg: u16_at(7),
        reports_a_day: msg[9],
    };
    if !FLOOR_MG.contains(&s.shock_floor_mg) {
        return Err(Refused::Floor(s.shock_floor_mg));
    }
    let limit = s.shock_limit_mg;
    if limit <= s.shock_floor_mg || limit > FULL_SCALE_MG {
        return Err(Refused::Limit(limit));
    }
    if !REPORTS_A_DAY.contains(&s.reports_a_day) {
        return Err(Refused::Reports(s.reports_a_day));
    }
    Ok(s)
}

/// The set to run on after a check-in: the new one if it parses and
/// is newer, otherwise the one in use, with the reason it stayed.
pub fn accept(
    current: Settings,
    msg: &[u8],
) -> (Settings, Option<Refused>) {
    match parse(msg) {
        Ok(new) if new.version > current.version => (new, None),
        Ok(_) => (current, Some(Refused::Stale)),
        Err(why) => (current, Some(why)),
    }
}

/// The message for a set: what the gateway sends.
pub fn encode(s: &Settings) -> [u8; 10] {
    let mut m = [0u8; 10];
    m[0] = b'S';
    m[1..5].copy_from_slice(&s.version.to_le_bytes());
    m[5..7].copy_from_slice(&s.shock_floor_mg.to_le_bytes());
    m[7..9].copy_from_slice(&s.shock_limit_mg.to_le_bytes());
    m[9] = s.reports_a_day;
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(f: impl FnOnce(&mut Settings)) -> [u8; 10] {
        let mut s = Settings {
            version: 1,
            ..DEFAULT
        };
        f(&mut s);
        encode(&s)
    }

    #[test]
    fn a_newer_set_in_bounds_is_taken() {
        let msg = with(|s| s.shock_floor_mg = 800);
        let (s, why) = accept(DEFAULT, &msg);
        assert_eq!(
            (s.version, s.shock_floor_mg, why),
            (1, 800, None)
        );
    }

    #[test]
    fn an_old_version_keeps_the_last_good_set() {
        let now = Settings {
            version: 5,
            ..DEFAULT
        };
        let (s, why) = accept(now, &with(|_| ()));
        assert_eq!((s, why), (now, Some(Refused::Stale)));
    }

    #[test]
    fn each_bound_is_enforced() {
        let cases = [
            (with(|s| s.shock_floor_mg = 0), Refused::Floor(0)),
            (with(|s| s.shock_floor_mg = 3938), Refused::Floor(3938)),
            (with(|s| s.shock_limit_mg = 500), Refused::Limit(500)),
            (with(|s| s.shock_limit_mg = 4001), Refused::Limit(4001)),
            (with(|s| s.reports_a_day = 0), Refused::Reports(0)),
            (with(|s| s.reports_a_day = 25), Refused::Reports(25)),
        ];
        for (msg, refused) in cases {
            assert_eq!(
                accept(DEFAULT, &msg),
                (DEFAULT, Some(refused))
            );
        }
    }

    #[test]
    fn a_short_or_foreign_message_is_malformed() {
        let msg = with(|_| ());
        assert_eq!(parse(&msg[..9]), Err(Refused::Malformed));
        let mut b = msg;
        b[0] = b'B';
        assert_eq!(parse(&b), Err(Refused::Malformed));
    }

    #[test]
    fn encode_and_parse_agree() {
        let s = Settings {
            version: 7,
            ..DEFAULT
        };
        assert_eq!(parse(&encode(&s)), Ok(s));
    }
}
