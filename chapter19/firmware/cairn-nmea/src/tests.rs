extern crate std;
use super::*;
use std::fs;
use std::string::String;
use std::vec::Vec;

/// gpsd's example GGA (`*47`), and an RMC, as generated.
const GGA: &[u8] = concat!(
    "$GPGGA,123519,4807.038,N,01131.000,E,1,08,0.9,545.4,M,46.9,M,,",
    "*47"
)
.as_bytes();
const RMC: &[u8] = concat!(
    "$GPRMC,181200.00,A,5157.30070,N,00402.87960,E,0.000,0.0,171226,",
    ",,A*51"
)
.as_bytes();

#[test]
fn gpsd_example_parses() {
    assert_eq!(
        parse(GGA),
        Ok(Sentence::Gga {
            lat_e7: 481173000,
            lon_e7: 115166666,
            sats: 8
        })
    );
}

#[test]
fn a_bad_checksum_is_refused() {
    let mut bad = GGA.to_vec();
    *bad.last_mut().unwrap() = b'8';
    assert_eq!(parse(&bad), Err(Refused::Checksum));
    assert_eq!(parse(&GGA[..GGA.len() - 3]), Err(Refused::Checksum));
}

/// D8: the receiver's "no fix" is refused, not read as 0 N, 0 E.
#[test]
fn a_lost_fix_is_no_fix() {
    let line = sentence("GPGGA,181500.00,,,,,0,00,99.9,,,,,,");
    assert_eq!(parse(&line), Err(Refused::NoFix));
    let line = sentence("GPRMC,181500.00,V,,,,,,,171226,,,N");
    assert_eq!(parse(&line), Err(Refused::NoFix));
}

/// D9: the brown-out lost its first four commas, so its first field
/// is 27 bytes, the sentence type V1 `strcpy`s into `field[16]`. Its
/// checksum still matches; the port refuses the type.
#[test]
fn the_brown_out_is_refused() {
    let whole = sentence(concat!(
        "GPRMC,184500.00,A,5157.30070,N,00402.87960,E,0.000,0.0,",
        "171226,,,A"
    ));
    let s = String::from_utf8(whole).unwrap();
    let lost = s.replacen(',', "", 4);
    assert_eq!(parse(lost.as_bytes()), Err(Refused::Other));
}

#[test]
fn degrees() {
    assert_eq!(degrees_e7(b"4807.038", 2, 90), Some(481173000));
    assert_eq!(degrees_e7(b"5157.30070", 2, 90), Some(519550116));
    assert_eq!(degrees_e7(b"00402.87960", 3, 180), Some(40479933));
    assert_eq!(degrees_e7(b"9000.0", 2, 90), Some(900000000));
    assert_eq!(degrees_e7(b"9000.1", 2, 90), None);
    assert_eq!(degrees_e7(b"5160.0", 2, 90), None);
    assert_eq!(degrees_e7(b"515.73", 2, 90), None);
    assert_eq!(degrees_e7(b"5157.30070123", 2, 90), None);
    assert_eq!(degrees_e7(b"", 2, 90), None);
}

#[test]
fn the_assembler_drops_an_overlong_line() {
    let mut a = Assembler::new();
    let mut lines = Vec::new();
    let input = [&[b'x'; 120][..], b"\r\n", RMC, b"\r\n"].concat();
    for &b in &input {
        if let Some(l) = a.push(b) {
            lines.push(l.to_vec());
        }
    }
    assert_eq!(lines, [RMC.to_vec()]);
    assert!(parse(&lines[0]).is_ok());
}

#[test]
fn the_tracker_keeps_the_last_good_fix() {
    let mut t = Tracker::new();
    t.line(GGA, 1000).unwrap();
    assert!(t.line(&sentence("GPGGA,1,,,,,0,00"), 2000).is_err());
    assert_eq!(t.fix().lat_e7, 481173000);
    assert_eq!(t.fix().at_ms, 1000);
    assert_eq!(t.fix().ever, 1);
}

fn sentence(body: &str) -> Vec<u8> {
    let c = checksum(body.as_bytes());
    std::format!("${body}*{c:02X}").into_bytes()
}

/// Both generated logs (`part 3/captures`), every line through the
/// assembler and the tracker, a fix reported every 600 s as
/// `v1-nmea-host.c` reports V1's. The clean log's every report holds
/// the route, as V1's did; the chaos log's never leaves it. The chaos
/// log has 20 report points in 4 hours, not 24: each hour's 50:00
/// falls in the silence after the brown-out.
#[test]
fn the_logs() {
    for (name, chaos) in [
        ("nmea-route-24h.txt", false),
        ("nmea-route-24h-chaos.txt", true),
    ] {
        let path = std::format!("../../captures/{name}");
        let text = fs::read(&path).unwrap();
        let (mut asm, mut t) = (Assembler::new(), Tracker::new());
        let mut reports = 0;
        let mut refused = [0u32; 4];
        let mut second = 0u32;
        for &b in &text {
            if let Some(line) = asm.push(b) {
                if line.starts_with(b"#") {
                    continue;
                }
                if let Some(s) = time_of_day(line) {
                    second = s;
                }
                if let Err(r) = t.line(line, second * 1000) {
                    refused[r as usize] += 1;
                }
                if line.starts_with(b"$GPRMC")
                    && second.is_multiple_of(600)
                    && second < 4 * 3600
                {
                    reports += 1;
                    let f = t.fix();
                    assert!(
                        (51_85..=51_96)
                            .contains(&(f.lat_e7 / 100_000)),
                        "{name} t={second}: {f:?}"
                    );
                }
            }
        }
        assert_eq!(reports, if chaos { 20 } else { 24 }, "{name}");
        std::println!("{name}: refused {refused:?}");
        if !chaos {
            assert_eq!(refused, [0; 4]);
        }
    }
}

/// Seconds since midnight from a sentence's first field, `hhmmss.ss`.
fn time_of_day(line: &[u8]) -> Option<u32> {
    let t = line.split(|&b| b == b',').nth(1)?;
    if t.len() < 6 {
        return None;
    }
    let n = |i: usize| number(&t[i..i + 2], 2);
    Some(n(0)? * 3600 + n(2)? * 60 + n(4)?)
}
