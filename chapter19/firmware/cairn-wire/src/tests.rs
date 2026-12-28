use super::*;
use crate::packed::Packed;
use std::{fs, path::Path};

fn sample() -> Frame {
    Frame {
        version: 1,
        device_id: 0x00C4_1201,
        sequence: 0x0102,
        timestamp: 0x0304_0506,
        temp_cc: -1234,
        rh_cp: 5837,
        peak_mg: 919,
        flags: 0x06,
        batt_20mv: 73,
        lat_e7: -337_123_456,
        lon_e7: 1_512_345_678,
        fix_age_min: 255,
        sats: 7,
    }
}

#[test]
fn crc16_check_value() {
    assert_eq!(crc16(b"123456789"), 0x29B1);
}

/// What `frame.c` does: swap each field to big-endian, store it in
/// the packed struct, copy the struct out, then append the CRC.
fn like_frame_c(f: &Frame) -> [u8; FRAME_LEN] {
    let p = Packed {
        magic: MAGIC,
        version: f.version,
        device_id: f.device_id.to_be(),
        sequence: f.sequence.to_be(),
        timestamp: f.timestamp.to_be(),
        temp_cc: f.temp_cc.to_be(),
        rh_cp: f.rh_cp.to_be(),
        peak_mg: f.peak_mg.to_be(),
        flags: f.flags,
        batt_20mv: f.batt_20mv,
        lat_e7: f.lat_e7.to_be(),
        lon_e7: f.lon_e7.to_be(),
        fix_age_min: f.fix_age_min,
        sats: f.sats,
        crc: 0,
    };
    // Packed has no padding: its size is checked in packed.rs.
    let mut b: [u8; FRAME_LEN] = unsafe { core::mem::transmute(p) };
    let crc = crc16(&b[..30]);
    b[30..].copy_from_slice(&crc.to_be_bytes());
    b
}

#[test]
fn encode_matches_the_packed_struct() {
    let f = sample();
    assert_eq!(f.encode(), like_frame_c(&f));
}

#[test]
fn decode_refuses_bad_frames() {
    let mut b = sample().encode();
    b[13] ^= 1;
    assert!(matches!(Frame::decode(&b), Err(Error::Crc { .. })));
    b[0] = 0xCB;
    assert_eq!(Frame::decode(&b), Err(Error::Magic(0xCB)));
}

/// Every frame captured off the bench (part 3/captures/*.txt, one
/// "unix-time hex" line each) decodes, and encodes back to the same
/// 32 bytes. The `nmea-*.txt` files there are GPS logs, not frames.
#[test]
fn captured_frames_round_trip() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../captures");
    let mut count = 0;
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "txt") {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy();
        if name.starts_with("nmea-") {
            continue;
        }
        for line in fs::read_to_string(&path).unwrap().lines() {
            let Some((_, hex)) = line.split_once(' ') else {
                continue;
            };
            let byte = |i| u8::from_str_radix(&hex[i..i + 2], 16);
            let bytes: Vec<u8> = (0..hex.len())
                .step_by(2)
                .map(|i| byte(i).unwrap())
                .collect();
            let b: [u8; FRAME_LEN] = bytes.try_into().unwrap();
            let f = Frame::decode(&b).unwrap();
            assert_eq!(f.encode(), b, "{}: {line}", path.display());
            count += 1;
        }
    }
    println!("{count} captured frames round-trip");
    assert!(count > 0);
}

fn sample_report() -> report::Report {
    report::Report {
        device_id: 0x00C4_1201,
        kind: report::Kind::Panic,
        resets: 1,
        line: 136,
        pc: 0,
        file: report::Report::file_tail("cairn-kernel/src/main.rs"),
    }
}

#[test]
fn report_round_trips() {
    let r = sample_report();
    let b = r.encode();
    assert_eq!(b[0], 0xCB);
    assert_eq!(report::Report::decode(&b), Ok(r));
    assert_eq!(r.file_str(), "rnel/src/main.rs");
}

/// The bytes, written out, so the gateway's own decoder can be
/// checked against the same 32.
#[test]
fn report_bytes() {
    let hex: String = sample_report()
        .encode()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        hex,
        "cb0100c41201010100880000000072\
         6e656c2f7372632f6d61696e2e72737460"
    );
}

/// A reading's decoder refuses a report, and a report's decoder
/// refuses a reading: neither is ever read as the other.
#[test]
fn kinds_never_cross() {
    let report = sample_report().encode();
    assert_eq!(Frame::decode(&report), Err(Error::Magic(0xCB)));
    let reading = sample().encode();
    assert_eq!(
        report::Report::decode(&reading),
        Err(Error::Magic(0xCA))
    );
}

#[test]
fn report_refuses_unknown_kind() {
    let mut b = sample_report().encode();
    b[6] = 3;
    let crc = crc16(&b[..30]);
    b[30..].copy_from_slice(&crc.to_be_bytes());
    assert_eq!(report::Report::decode(&b), Err(Error::Kind(3)));
}

#[test]
fn file_tail_keeps_short_paths_whole() {
    let r = report::Report {
        file: report::Report::file_tail("src/x.rs"),
        ..sample_report()
    };
    assert_eq!(r.file_str(), "src/x.rs");
}
