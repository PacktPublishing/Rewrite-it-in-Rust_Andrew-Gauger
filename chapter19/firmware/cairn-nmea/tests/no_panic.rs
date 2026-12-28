//! Built with `--features no-panic` in release, for the host: if any
//! panic path is left in `parse` or `Assembler::push`, this test does
//! not link. For the firmware target it would link anyway (see the
//! feature's note in Cargo.toml).

use cairn_nmea::{Assembler, Refused, Sentence, parse};
use std::hint::black_box;

const GGA: &[u8] = b"$GPGGA,201200.00,5157.30070,N,00402.87960,\
E,1,08,1.1,4.8,M,47.0,M,,*6E";

#[test]
fn parse_links_without_a_panic_path() {
    let fix = parse(black_box(GGA));
    assert!(matches!(fix, Ok(Sentence::Gga { sats: 8, .. })));
    let noisy = parse(black_box(b"$GPGGA,*00"));
    assert_eq!(noisy, Err(Refused::Checksum));
}

#[test]
fn push_links_without_a_panic_path() {
    let mut a = Assembler::new();
    for &b in black_box(GGA) {
        assert_eq!(a.push(b), None);
    }
    assert_eq!(a.push(b'\n'), Some(GGA));
}
