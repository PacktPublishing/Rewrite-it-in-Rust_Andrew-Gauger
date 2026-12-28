//! The wire formats the gateway speaks to V1. No I/O here.

pub mod nmea;

pub const FRAME_LEN: usize = 32;
pub const CHUNK: usize = 56; // 'D' plus 56 is 57 bytes, under 64
pub const STAGING_BASE: u32 = 0x0808_0000;

/// CRC-16/CCITT-FALSE: polynomial 0x1021, init 0xFFFF.
pub fn crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

#[derive(Debug, PartialEq)]
pub struct Frame {
    pub seq: u16,
    pub timestamp: u32,
    pub temp_cc: i16,
    pub rh_cp: u16,
    pub shock_mg: u16,
    pub flags: u8,
    pub batt_mv: u32,
    pub fix_age: u8,
    pub sats: u8,
}

/// Decodes one 32-byte frame. None if the magic or CRC is wrong.
pub fn decode_frame(f: &[u8]) -> Option<Frame> {
    if f.len() != FRAME_LEN || f[0] != 0xCA {
        return None;
    }
    let u16_at = |i: usize| u16::from_be_bytes([f[i], f[i + 1]]);
    if crc16(&f[..30]) != u16_at(30) {
        return None;
    }
    Some(Frame {
        seq: u16_at(6),
        timestamp: u32::from_be_bytes([f[8], f[9], f[10], f[11]]),
        temp_cc: u16_at(12) as i16,
        rh_cp: u16_at(14),
        shock_mg: u16_at(16),
        flags: f[18],
        batt_mv: f[19] as u32 * 20,
        fix_age: f[28],
        sats: f[29],
    })
}

/// Finds every valid frame in a byte stream.
pub fn find_frames(buf: &[u8]) -> Vec<Frame> {
    let (mut out, mut i) = (Vec::new(), 0);
    while i + FRAME_LEN <= buf.len() {
        match decode_frame(&buf[i..i + FRAME_LEN]) {
            Some(f) => {
                out.push(f);
                i += FRAME_LEN;
            }
            None => i += 1,
        }
    }
    out
}

/// `Report::kind` for a panic: the report carries a file and line.
pub const KIND_PANIC: u8 = 1;
/// `Report::kind` for a HardFault: the report carries a pc.
pub const KIND_HARDFAULT: u8 = 2;

/// The panic report V2's kernel sends once after a reset a panic or
/// a HardFault caused: magic `0xCB`, laid out in `cairn-wire`'s
/// `report` module. V1 never sends one.
#[derive(Debug, PartialEq)]
pub struct Report {
    pub device_id: u32,
    /// `KIND_PANIC` or `KIND_HARDFAULT`.
    pub kind: u8,
    pub resets: u8,
    pub line: u16,
    pub pc: u32,
    pub file: String,
}

/// Decodes one 32-byte panic report. None if the magic or CRC is
/// wrong.
pub fn decode_report(f: &[u8]) -> Option<Report> {
    if f.len() != FRAME_LEN || f[0] != 0xCB {
        return None;
    }
    let u16_at = |i: usize| u16::from_be_bytes([f[i], f[i + 1]]);
    if crc16(&f[..30]) != u16_at(30) {
        return None;
    }
    let file = &f[14..30];
    let n = file.iter().position(|&b| b == 0).unwrap_or(16);
    Some(Report {
        device_id: u32::from_be_bytes([f[2], f[3], f[4], f[5]]),
        kind: f[6],
        resets: f[7],
        line: u16_at(8),
        pc: u32::from_be_bytes([f[10], f[11], f[12], f[13]]),
        file: String::from_utf8_lossy(&file[..n]).into_owned(),
    })
}

/// A reading or a panic report, in the order they arrived.
#[derive(Debug, PartialEq)]
pub enum Message {
    Reading(Frame),
    Report(Report),
}

/// Finds every valid reading and report in a byte stream.
pub fn find_messages(buf: &[u8]) -> Vec<Message> {
    let (mut out, mut i) = (Vec::new(), 0);
    while i + FRAME_LEN <= buf.len() {
        let f = &buf[i..i + FRAME_LEN];
        if let Some(r) = decode_frame(f) {
            out.push(Message::Reading(r));
        } else if let Some(r) = decode_report(f) {
            out.push(Message::Report(r));
        } else {
            i += 1;
            continue;
        }
        i += FRAME_LEN;
    }
    out
}

/// Takes every valid frame off the front of a byte stream, as raw
/// bytes, and drops what was scanned past. What is left is shorter
/// than a frame, or the start of one still arriving.
pub fn take_frames(buf: &mut Vec<u8>) -> Vec<[u8; FRAME_LEN]> {
    let (mut out, mut i) = (Vec::new(), 0);
    while i + FRAME_LEN <= buf.len() {
        let f = &buf[i..i + FRAME_LEN];
        if decode_frame(f).is_some() {
            out.push(f.try_into().unwrap());
            i += FRAME_LEN;
        } else {
            i += 1;
        }
    }
    buf.drain(..i);
    out
}

/// One capture line: host Unix time, a space, the frame in hex.
pub fn capture_line(unix_s: u64, f: &[u8; FRAME_LEN]) -> String {
    let hex: String = f.iter().map(|b| format!("{b:02x}")).collect();
    format!("{unix_s} {hex}")
}

/// The radio's message framing: `+IPD,<length>:<bytes>`.
pub fn ipd(msg: &[u8]) -> Vec<u8> {
    let mut out = format!("+IPD,{}:", msg.len()).into_bytes();
    out.extend_from_slice(msg);
    out
}

pub fn begin() -> Vec<u8> {
    vec![b'B']
}

pub fn end() -> Vec<u8> {
    vec![b'E']
}

fn data(payload: &[u8]) -> Vec<u8> {
    let mut m = vec![b'D'];
    m.extend_from_slice(payload);
    m
}

/// The clean update: the image in 56-byte data messages.
pub fn clean_chunks(image: &[u8]) -> Vec<Vec<u8>> {
    image.chunks(CHUNK).map(data).collect()
}

/// The D1 update. The first message is 73 bytes long, and `radio.c`
/// keeps 64. Bytes 64 to 72 of the message land on `ota_state`:
/// `write_addr` (64 to 67), `received` (68 to 71) and the low byte
/// of `active` (72). The gateway sets them so that `received` stays
/// right and `write_addr` points `bogus` bytes into the staging
/// region. Every later chunk follows `write_addr`, so the whole image
/// lands there, and the start of staging stays erased.
pub fn d1_chunks(image: &[u8], bogus: u32) -> Vec<Vec<u8>> {
    const LONG: usize = 72;
    let mut first = image[..LONG.min(image.len())].to_vec();
    first.resize(LONG, 0xFF);
    // payload offset = message offset - 1, since byte 0 is 'D'
    first[63..67].copy_from_slice(&bogus.to_le_bytes());
    first[67..71].copy_from_slice(&0u32.to_le_bytes());
    first[71] = 1;
    let mut out = vec![data(&first)];
    if image.len() > LONG {
        out.extend(clean_chunks(&image[LONG..]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc16_check_value() {
        assert_eq!(crc16(b"123456789"), 0x29B1);
    }

    #[test]
    fn a_frame_round_trips() {
        let mut f = [0u8; FRAME_LEN];
        f[0] = 0xCA;
        f[6..8].copy_from_slice(&7u16.to_be_bytes());
        f[12..14].copy_from_slice(&(-4500i16).to_be_bytes());
        let c = crc16(&f[..30]);
        f[30..32].copy_from_slice(&c.to_be_bytes());
        let d = decode_frame(&f).unwrap();
        assert_eq!((d.seq, d.temp_cc), (7, -4500));
        f[5] ^= 1;
        assert!(decode_frame(&f).is_none());
    }

    #[test]
    fn take_frames_keeps_a_partial_frame() {
        let mut f = [0u8; FRAME_LEN];
        f[0] = 0xCA;
        let c = crc16(&f[..30]);
        f[30..32].copy_from_slice(&c.to_be_bytes());
        let mut buf = b"OK\r\n".to_vec();
        buf.extend_from_slice(&f);
        buf.extend_from_slice(&f[..10]);
        assert_eq!(take_frames(&mut buf), vec![f]);
        assert_eq!(buf, f[..10].to_vec());
        let line = capture_line(7, &f);
        assert!(line.starts_with("7 ca000000"));
        assert_eq!(line.len(), 2 + 2 * FRAME_LEN);
    }

    #[test]
    fn ipd_frames_a_message() {
        assert_eq!(ipd(b"abc"), b"+IPD,3:abc".to_vec());
    }

    #[test]
    fn clean_chunks_fit_in_the_buffer() {
        let image = vec![0u8; 1000];
        let c = clean_chunks(&image);
        assert!(c.iter().all(|m| m.len() <= 57));
        let n: usize = c.iter().map(|m| m.len() - 1).sum();
        assert_eq!(n, 1000);
    }

    #[test]
    fn d1_lands_bytes_on_ota_state() {
        let image: Vec<u8> = (0..300).map(|i| i as u8).collect();
        let c = d1_chunks(&image, STAGING_BASE + 0x4000);
        let m = &c[0];
        assert_eq!(m.len(), 73);
        assert_eq!(m[0], b'D');
        let word = |i: usize| {
            u32::from_le_bytes([m[i], m[i + 1], m[i + 2], m[i + 3]])
        };
        assert_eq!(word(64), STAGING_BASE + 0x4000);
        assert_eq!(word(68), 0);
        assert_eq!(m[72], 1);
        let sent: usize = c.iter().map(|m| m.len() - 1).sum();
        assert_eq!(sent, image.len());
    }

    /// The same 32 bytes as cairn-wire's `report_bytes` test.
    const REPORT: &str = "cb0100c412010101008800000000726e\
                          656c2f7372632f6d61696e2e72737460";

    fn unhex(h: &str) -> Vec<u8> {
        let h: String = h.split_whitespace().collect();
        (0..h.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn decodes_cairn_wires_report() {
        let r = decode_report(&unhex(REPORT)).unwrap();
        assert_eq!(r.device_id, 0x00C4_1201);
        assert_eq!((r.kind, r.resets, r.line, r.pc), (1, 1, 136, 0));
        assert_eq!(r.file, "rnel/src/main.rs");
    }

    /// A report among readings: both found, in order, and the old
    /// scan still finds only the readings.
    #[test]
    fn report_between_readings() {
        // The first frame of captures/test-kernel-10s.txt.
        let reading = unhex(
            "ca0100c41201003600000244ee6c000003a10644\
             0000000000000000ff002584",
        );
        let mut buf = reading.clone();
        buf.extend(unhex(REPORT));
        buf.extend(&reading);
        let all = find_messages(&buf);
        assert_eq!(all.len(), 3);
        assert!(matches!(all[1], Message::Report(_)));
        assert_eq!(find_frames(&buf).len(), 2);
    }
}
