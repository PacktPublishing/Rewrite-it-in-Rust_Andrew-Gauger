//! The GPS stand-in's NMEA 0183: a generated route, and the lost
//! fixes and corrupt sentences V1 has to survive. Generated, not
//! recorded, and every log says so on its first line. No I/O here.
//!
//! One burst a second, `$GPGGA` then `$GPRMC`, the talker V1 parses.
//! A sentence is `$`, comma-separated fields, `*`, and two hex digits:
//! the XOR of every byte between `$` and `*`.

/// The XOR of every byte of `body`, the part between `$` and `*`.
pub fn checksum(body: &str) -> u8 {
    body.bytes().fold(0, |x, b| x ^ b)
}

/// `$body*hh`.
pub fn sentence(body: &str) -> String {
    format!("${body}*{:02X}", checksum(body))
}

/// The route: a refrigerated container from the Maasvlakte terminal
/// to a cold store in Barendrecht, along the A15. Degrees, WGS 84.
pub const ROUTE: [(f64, f64); 6] = [
    (51.9550, 4.0480),
    (51.9030, 4.2170),
    (51.8780, 4.3000),
    (51.8700, 4.3600),
    (51.8640, 4.5200),
    (51.8560, 4.5350),
];

/// Parked at the terminal for 2 hours, an hour on the road (the
/// movement the five-year budget assumes), then parked.
pub const DEPART_S: u64 = 7_200;
pub const ARRIVE_S: u64 = 10_800;

/// 2026-12-17 18:12:00 UTC, the start of the 24-hour frame capture
/// (`captures/v1-24h-600s.txt`), so the two pair up.
pub const START_UNIX: u64 = 1_797_531_120;

const EARTH_M: f64 = 6_371_000.0;

fn metres(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la, lb) = (a.0.to_radians(), b.0.to_radians());
    let dla = lb - la;
    let dlo = (b.1 - a.1).to_radians();
    let h = (dla / 2.0).sin().powi(2)
        + la.cos() * lb.cos() * (dlo / 2.0).sin().powi(2);
    2.0 * EARTH_M * h.sqrt().asin()
}

fn bearing(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la, lb) = (a.0.to_radians(), b.0.to_radians());
    let dlo = (b.1 - a.1).to_radians();
    let y = dlo.sin() * lb.cos();
    let x = la.cos() * lb.sin() - la.sin() * lb.cos() * dlo.cos();
    (y.atan2(x).to_degrees() + 360.0) % 360.0
}

/// The route's length in metres.
pub fn route_m() -> f64 {
    ROUTE.windows(2).map(|w| metres(w[0], w[1])).sum()
}

/// Where the container is `t` seconds into the log, its speed in m/s,
/// and its course in degrees (none while parked).
pub fn position(t: u64) -> ((f64, f64), f64, Option<f64>) {
    if t < DEPART_S {
        return (ROUTE[0], 0.0, None);
    }
    if t >= ARRIVE_S {
        return (ROUTE[ROUTE.len() - 1], 0.0, None);
    }
    let speed = route_m() / (ARRIVE_S - DEPART_S) as f64;
    let mut left = speed * (t - DEPART_S) as f64;
    for w in ROUTE.windows(2) {
        let leg = metres(w[0], w[1]);
        if left <= leg {
            let f = left / leg;
            let at = (
                w[0].0 + (w[1].0 - w[0].0) * f,
                w[0].1 + (w[1].1 - w[0].1) * f,
            );
            return (at, speed, Some(bearing(w[0], w[1])));
        }
        left -= leg;
    }
    (ROUTE[ROUTE.len() - 1], 0.0, None)
}

/// A small deterministic wander, so a parked receiver does not report
/// the same position to the last digit for hours. xorshift64.
struct Wander(u64);

impl Wander {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }
}

/// `ddmm.mmmmm` (two degree digits for latitude, three for
/// longitude) and the hemisphere letter.
pub fn ddmm(deg: f64, lat: bool) -> (String, char) {
    let hemi = match (lat, deg < 0.0) {
        (true, false) => 'N',
        (true, true) => 'S',
        (false, false) => 'E',
        (false, true) => 'W',
    };
    // In units of 1e-5 minutes, so 59.999996 rounds into the degree.
    let total = (deg.abs() * 60.0 * 100_000.0).round() as u64;
    let (d, m) = (total / 6_000_000, total % 6_000_000);
    let text = if lat {
        format!("{d:02}{:02}.{:05}", m / 100_000, m % 100_000)
    } else {
        format!("{d:03}{:02}.{:05}", m / 100_000, m % 100_000)
    };
    (text, hemi)
}

/// Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
fn civil(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + u64::from(m <= 2);
    (y, m, d)
}

/// `hhmmss.00` and `ddmmyy` for a Unix time.
pub fn clock(unix: u64) -> (String, String) {
    let s = unix % 86_400;
    let (y, m, d) = civil(unix / 86_400);
    (
        format!("{:02}{:02}{:02}.00", s / 3600, s / 60 % 60, s % 60),
        format!("{d:02}{m:02}{:02}", y % 100),
    )
}

/// What the receiver is doing in one second of a chaos log. A clean
/// log is `Fix` throughout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Second {
    /// A good fix.
    Fix,
    /// Lost fix: the receiver still sends, with every position field
    /// empty, quality 0 and status V. D8: V1 reads Null Island.
    Lost,
    /// A noisy line: each `$GPRMC` has its latitude's first digit
    /// changed and keeps the old checksum. D8: V1 parses it as good.
    Noisy,
    /// A brown-out mid-sentence: one `$GPRMC` that lost its first
    /// four commas, so its first field is 27 bytes. D9: V1's `strcpy`
    /// into `field[16]` writes 12 bytes over the last fix (position,
    /// satellites, the `ever` flag) and stops short of its time. The
    /// checksum still passes: four of one byte, and XOR cancels each
    /// pair. A checksum is not a bound on a field.
    BrownOut,
    /// The receiver is off. Nothing is sent.
    Silent,
}

/// Every hour of a chaos log, by minute and second of the hour. Each
/// window is 12 minutes, longer than the 10-minute report interval,
/// so at least one report lands inside it at any phase.
pub fn chaos(t: u64) -> Second {
    match t % 3600 {
        300..=1019 => Second::Lost,
        1500..=2219 => Second::Noisy,
        2700 => Second::BrownOut,
        2701..=3419 => Second::Silent,
        _ => Second::Fix,
    }
}

/// The log's lines for second `t`, without line endings. `Wander`
/// keeps its state across calls, so call in order from `t = 0`.
pub struct Log {
    wander: Wander,
    pub chaos: bool,
    pub start_unix: u64,
}

impl Log {
    pub fn new(chaos: bool) -> Log {
        Log {
            wander: Wander(0x9E37_79B9_7F4A_7C15),
            chaos,
            start_unix: START_UNIX,
        }
    }

    /// The comment the log starts with. Replay skips `#` lines.
    pub fn header(&self, hours: u64) -> String {
        format!(
            "# Generated by cairn-gateway nmea-gen, not recorded. {hours} h \
             from {} UTC, one $GPGGA and one $GPRMC a second. Route: \
             Maasvlakte to Barendrecht along the A15, {:.1} km, driven \
             from {} s to {} s. Chaos: {}.",
            {
                let (time, date) = clock(self.start_unix);
                format!("{date} {}", &time[..6])
            },
            route_m() / 1000.0,
            DEPART_S,
            ARRIVE_S,
            if self.chaos {
                "each hour, lost fix 05:00-16:59, noisy RMC \
                 25:00-36:59, brown-out at 45:00 then silent to 56:59"
            } else {
                "none"
            },
        )
    }

    pub fn second(&mut self, t: u64) -> Vec<String> {
        let ((lat, lon), speed, course) = position(t);
        // About 1.5 m either way; a degree of latitude is 111 km.
        let lat = lat + self.wander.next() * 1.35e-5;
        let lon = lon + self.wander.next() * 2.2e-5;
        let sats = 7 + (t / 300 * 7 + 3) % 5;
        let hdop = 0.8 + (t / 300 % 7) as f64 * 0.1;
        let (time, date) = clock(self.start_unix + t);
        let (la, ns) = ddmm(lat, true);
        let (lo, ew) = ddmm(lon, false);
        let knots = speed * 3600.0 / 1852.0;
        let course = course.map_or(String::new(), |c| format!("{c:.2}"));

        let state = if self.chaos { chaos(t) } else { Second::Fix };
        let gga = format!(
            "GPGGA,{time},{la},{ns},{lo},{ew},1,{sats:02},{hdop:.1},\
             4.8,M,47.0,M,,"
        );
        let rmc = format!(
            "GPRMC,{time},A,{la},{ns},{lo},{ew},{knots:.3},{course},\
             {date},,,A"
        );
        match state {
            Second::Fix => vec![sentence(&gga), sentence(&rmc)],
            Second::Lost => vec![
                sentence(&format!("GPGGA,{time},,,,,0,00,99.99,,,,,,")),
                sentence(&format!("GPRMC,{time},V,,,,,,,{date},,,N")),
            ],
            Second::Noisy => {
                let good = sentence(&rmc);
                // `$GPRMC,hhmmss.00,A,` is 19 bytes; the next is the
                // latitude's tens digit. 5 becomes 1: 51 N reads 11 N.
                let mut bad = good.into_bytes();
                bad[19] = if bad[19] == b'1' { b'5' } else { b'1' };
                vec![sentence(&gga), String::from_utf8(bad).unwrap()]
            }
            Second::BrownOut => {
                let lost = sentence(&rmc).replacen(',', "", 4);
                vec![sentence(&gga), lost]
            }
            Second::Silent => Vec::new(),
        }
    }
}

/// Seconds of the log a line belongs to, from its time field
/// (`hhmmss.00`), as seconds of the day. None for a line whose time
/// field is lost (a brown-out), which belongs to the burst before it.
pub fn time_of_day(line: &str) -> Option<u64> {
    let mut fields = line.split(',');
    if fields.next()?.len() != 6 {
        return None; // not `$GPxxx`: the brown-out's merged field
    }
    let t = fields.next()?;
    let b = t.as_bytes();
    if t.len() < 6 || !b[..6].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let n = |i: usize| u64::from(b[i] - b'0') * 10 + u64::from(b[i + 1] - b'0');
    Some(n(0) * 3600 + n(2) * 60 + n(4))
}

/// Groups a log into bursts: (seconds from the first burst, lines).
/// Comments and blank lines are skipped. A time of day earlier than
/// the last one is the next day.
pub fn bursts(log: &str) -> Vec<(u64, Vec<String>)> {
    let mut out: Vec<(u64, Vec<String>)> = Vec::new();
    let (mut first, mut last, mut days) = (None, 0u64, 0u64);
    for line in log.lines() {
        let line = line.trim_end();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match time_of_day(line) {
            Some(tod) => {
                if first.is_some() && tod < last {
                    days += 1;
                }
                last = tod;
                let at = days * 86_400 + tod;
                let at = at - *first.get_or_insert(at);
                match out.last_mut() {
                    Some((t, lines)) if *t == at => lines.push(line.into()),
                    _ => out.push((at, vec![line.into()])),
                }
            }
            None => match out.last_mut() {
                Some((_, lines)) => lines.push(line.into()),
                None => out.push((0, vec![line.into()])),
            },
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// gpsd's "NMEA Revealed" worked example.
    #[test]
    fn checksum_matches_a_published_sentence() {
        let body = "GPGGA,123519,4807.038,N,01131.000,E,1,08,0.9,\
                    545.4,M,46.9,M,,";
        assert_eq!(sentence(body), format!("${body}*47"));
    }

    #[test]
    fn coordinates_in_ddmm() {
        assert_eq!(ddmm(51.9550, true), ("5157.30000".into(), 'N'));
        assert_eq!(ddmm(4.0480, false), ("00402.88000".into(), 'E'));
        assert_eq!(ddmm(-33.5, true), ("3330.00000".into(), 'S'));
        // 59.999996 minutes rounds up into the next degree.
        assert_eq!(ddmm(1.0 - 1e-9, true), ("0100.00000".into(), 'N'));
    }

    #[test]
    fn clock_and_date_at_the_capture_start() {
        assert_eq!(clock(START_UNIX), ("181200.00".into(), "171226".into()));
    }

    #[test]
    fn the_route_is_driven_in_an_hour() {
        let km = route_m() / 1000.0;
        assert!((30.0..50.0).contains(&km), "{km} km");
        assert_eq!(position(0).0, ROUTE[0]);
        assert_eq!(position(ARRIVE_S).0, ROUTE[5]);
        let (_, v, c) = position((DEPART_S + ARRIVE_S) / 2);
        assert!(v > 0.0 && c.is_some());
    }

    #[test]
    fn every_clean_sentence_checks_and_fits_v1s_line() {
        let mut log = Log::new(false);
        for t in 0..ARRIVE_S + 60 {
            let lines = log.second(t);
            assert_eq!(lines.len(), 2);
            for l in &lines {
                let (body, hh) = l[1..].split_once('*').unwrap();
                assert_eq!(u8::from_str_radix(hh, 16).unwrap(), checksum(body));
                assert!(l.len() < 96, "V1's LINE_MAX: {l}");
            }
        }
    }

    #[test]
    fn chaos_sentences_do_what_they_say() {
        let mut log = Log::new(true);
        let lines: Vec<Vec<String>> = (0..3600).map(|t| log.second(t)).collect();
        let ok = |l: &str| {
            let (body, hh) = l[1..].split_once('*').unwrap();
            u8::from_str_radix(hh, 16).unwrap() == checksum(body)
        };
        // Lost fix: checksums good, position empty.
        assert!(lines[300].iter().all(|l| ok(l)));
        assert!(lines[300][0].contains(",,,,,0,00,"));
        assert!(lines[300][1].contains(",V,,,,,,,"));
        // Noisy: GGA good, RMC 11 N with a stale checksum.
        assert!(ok(&lines[1500][0]));
        assert!(!ok(&lines[1500][1]));
        assert_eq!(&lines[1500][1][19..21], "11");
        // Brown-out: the first field is 27 bytes, so 28 with V1's NUL:
        // 12 past field[16], up to the last fix's at_ms and no further.
        // The checksum cannot tell: four commas lost, XOR'd in pairs.
        let first = lines[2700][1].split(',').next().unwrap();
        assert_eq!(first.len(), 27, "{first}");
        assert!(ok(&lines[2700][1]));
        // Silent, then clean again.
        assert!(lines[2701].is_empty() && lines[3419].is_empty());
        assert!(lines[3420].iter().all(|l| ok(l)));
    }

    #[test]
    fn bursts_group_by_second_and_keep_the_gaps() {
        let mut log = Log::new(true);
        let mut text = log.header(1) + "\n";
        for t in 2695..2701 {
            for l in log.second(t) {
                text += &l;
                text += "\n";
            }
        }
        text += &log.second(3420).join("\n");
        let b = bursts(&text);
        assert_eq!(b.len(), 7);
        assert_eq!(b[0].0, 0);
        assert_eq!(b[5].0, 5);
        assert_eq!(b[5].1.len(), 2); // the brown-out joins its burst
        assert_eq!(time_of_day(&b[5].1[1]), None);
        assert_eq!(b[6].0, 3420 - 2695); // silence kept
    }

    #[test]
    fn bursts_cross_midnight() {
        let a = sentence("GPGGA,235959.00,,,,,0,00,99.99,,,,,,");
        let b = sentence("GPGGA,000000.00,,,,,0,00,99.99,,,,,,");
        let got = bursts(&format!("{a}\n{b}\n"));
        assert_eq!(got.iter().map(|x| x.0).collect::<Vec<_>>(), [0, 1]);
    }
}
