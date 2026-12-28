//! V1's `nmea.c`: NMEA sentences from the GPS, keeping the last fix.
//! A sentence counts only if its checksum matches (D8), every field
//! it uses parses whole and in range, and the receiver says the fix
//! is valid. Nothing is copied: fields are slices of the line (D9).
//! Degrees are integers, so there is no `atof` and no heap.
#![no_std]

/// V1's `LINE_MAX`: the longest line, terminator included.
pub const LINE_MAX: usize = 96;

/// The last fix, laid out as V1's `nmea_fix_t`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fix {
    pub lat_e7: i32,
    pub lon_e7: i32,
    pub sats: u8,
    /// Non-zero once any fix arrived.
    pub ever: u8,
    pub at_ms: u32,
}

/// Bytes from the UART into lines. A line longer than V1's buffer is
/// dropped whole; V1 kept its first 95 bytes and parsed them.
pub struct Assembler {
    buf: [u8; LINE_MAX],
    len: usize,
    overflow: bool,
}

impl Default for Assembler {
    fn default() -> Self {
        Self::new()
    }
}

impl Assembler {
    pub const fn new() -> Self {
        Self {
            buf: [0; LINE_MAX],
            len: 0,
            overflow: false,
        }
    }

    /// One byte. Returns a whole line, without its terminator, when
    /// a CR or LF ends one.
    #[cfg_attr(feature = "no-panic", no_panic::no_panic)]
    pub fn push(&mut self, b: u8) -> Option<&[u8]> {
        if b == b'\r' || b == b'\n' {
            let (len, overflow) = (self.len, self.overflow);
            self.len = 0;
            self.overflow = false;
            if len == 0 || overflow {
                return None;
            }
            // `get`, not `[..len]`: `len` is a field, so the compiler
            // cannot see it stay under LINE_MAX, and keeps a panic.
            return self.buf.get(..len);
        }
        if self.len < LINE_MAX - 1 {
            self.buf[self.len] = b;
            self.len += 1;
        } else {
            self.overflow = true;
        }
        None
    }
}

/// What one sentence says about the fix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sentence {
    /// `$GPGGA` with a fix: position and satellites.
    Gga { lat_e7: i32, lon_e7: i32, sats: u8 },
    /// `$GPRMC` with status A: position.
    Rmc { lat_e7: i32, lon_e7: i32 },
}

/// Why a line did not count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// No `$`, no `*hh`, or the checksum does not match.
    Checksum,
    /// Neither `$GPGGA` nor `$GPRMC`.
    Other,
    /// The receiver says there is no fix: GGA quality 0, RMC V.
    NoFix,
    /// A field is missing, empty, too long, or out of range.
    Field,
}

/// The XOR of the bytes between `$` and `*`, as `*hh` states it.
pub fn checksum(body: &[u8]) -> u8 {
    body.iter().fold(0, |x, b| x ^ b)
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'A'..=b'F' => Some(b - b'A' + 10),
        b'a'..=b'f' => Some(b - b'a' + 10),
        _ => None,
    }
}

/// The part between `$` and `*`, if the checksum matches.
fn checked(line: &[u8]) -> Result<&[u8], Refused> {
    let rest = line.strip_prefix(b"$").ok_or(Refused::Checksum)?;
    let star = rest.len().checked_sub(3).ok_or(Refused::Checksum)?;
    let (body, tail) = rest.split_at(star);
    let [b'*', hi, lo] = *tail else {
        return Err(Refused::Checksum);
    };
    let stated = hex(hi).zip(hex(lo)).map(|(h, l)| h << 4 | l);
    match stated {
        Some(s) if s == checksum(body) => Ok(body),
        _ => Err(Refused::Checksum),
    }
}

/// Parses one line, terminator removed.
#[cfg_attr(feature = "no-panic", no_panic::no_panic)]
pub fn parse(line: &[u8]) -> Result<Sentence, Refused> {
    let body = checked(line)?;
    let mut f = body.split(|&b| b == b',');
    let kind = f.next().ok_or(Refused::Other)?;
    let mut next = || f.next().ok_or(Refused::Field);
    match kind {
        b"GPGGA" => {
            next()?; // time
            let (lat, ns, lon, ew) =
                (next()?, next()?, next()?, next()?);
            let quality = next()?;
            let sats = next()?;
            if quality == b"0" {
                return Err(Refused::NoFix);
            }
            let (lat_e7, lon_e7) = position(lat, ns, lon, ew)?;
            let sats = number(sats, 2)
                .filter(|&n| n <= 99)
                .ok_or(Refused::Field)? as u8;
            Ok(Sentence::Gga {
                lat_e7,
                lon_e7,
                sats,
            })
        }
        b"GPRMC" => {
            next()?; // time
            let status = next()?;
            let (lat, ns, lon, ew) =
                (next()?, next()?, next()?, next()?);
            if status != b"A" {
                return Err(Refused::NoFix);
            }
            let (lat_e7, lon_e7) = position(lat, ns, lon, ew)?;
            Ok(Sentence::Rmc { lat_e7, lon_e7 })
        }
        _ => Err(Refused::Other),
    }
}

/// Decimal digits only, at most `max` of them.
fn number(s: &[u8], max: usize) -> Option<u32> {
    if s.is_empty() || s.len() > max {
        return None;
    }
    s.iter().try_fold(0u32, |n, &b| {
        b.is_ascii_digit().then(|| n * 10 + u32::from(b - b'0'))
    })
}

fn position(
    lat: &[u8],
    ns: &[u8],
    lon: &[u8],
    ew: &[u8],
) -> Result<(i32, i32), Refused> {
    let lat = degrees_e7(lat, 2, 90).ok_or(Refused::Field)?;
    let lon = degrees_e7(lon, 3, 180).ok_or(Refused::Field)?;
    let lat = match ns {
        b"N" => lat,
        b"S" => -lat,
        _ => return Err(Refused::Field),
    };
    let lon = match ew {
        b"E" => lon,
        b"W" => -lon,
        _ => return Err(Refused::Field),
    };
    Ok((lat, lon))
}

/// `ddmm.mmmmm` (`deg` digits of degrees) to degrees * 1e7, rounded
/// down as V1's cast did. At most 7 decimals of minutes.
fn degrees_e7(s: &[u8], deg: usize, max_deg: u32) -> Option<i32> {
    let dot = s.iter().position(|&b| b == b'.')?;
    if dot != deg + 2 {
        return None;
    }
    let (whole, frac) = (&s[..dot], &s[dot + 1..]);
    let d = number(&whole[..deg], deg)?;
    let m = number(&whole[deg..], 2)?;
    let f = if frac.is_empty() { 0 } else { number(frac, 7)? };
    if d > max_deg || m >= 60 || (d == max_deg && (m > 0 || f > 0)) {
        return None;
    }
    // minutes * 10^7 as an integer, then / 60.
    let scale = 10u64.pow(frac.len() as u32);
    let min_e7 = (u64::from(m) * scale + u64::from(f)) * 10_000_000;
    // `checked_div`: `number` kept `frac` to 7 digits, but the
    // compiler cannot see that `scale` is not zero: a panic path.
    let min_deg_e7 = min_e7.checked_div(60 * scale)?;
    let e7 = u64::from(d) * 10_000_000 + min_deg_e7;
    i32::try_from(e7).ok()
}

/// The last fix, from the sentences that count.
#[derive(Default)]
pub struct Tracker {
    fix: Fix,
}

impl Tracker {
    pub const fn new() -> Self {
        Self {
            fix: Fix {
                lat_e7: 0,
                lon_e7: 0,
                sats: 0,
                ever: 0,
                at_ms: 0,
            },
        }
    }

    pub fn fix(&self) -> &Fix {
        &self.fix
    }

    /// One line at `now_ms`. Returns why it did not count, if not.
    pub fn line(
        &mut self,
        line: &[u8],
        now_ms: u32,
    ) -> Result<(), Refused> {
        match parse(line)? {
            Sentence::Gga {
                lat_e7,
                lon_e7,
                sats,
            } => {
                self.fix.lat_e7 = lat_e7;
                self.fix.lon_e7 = lon_e7;
                self.fix.sats = sats;
            }
            Sentence::Rmc { lat_e7, lon_e7 } => {
                self.fix.lat_e7 = lat_e7;
                self.fix.lon_e7 = lon_e7;
            }
        }
        self.fix.at_ms = now_ms;
        self.fix.ever = 1;
        Ok(())
    }
}

#[cfg(feature = "v1-abi")]
pub mod ffi;

#[cfg(test)]
mod tests;
