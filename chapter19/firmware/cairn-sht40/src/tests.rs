use super::*;

#[test]
fn the_datasheets_crc_example() {
    assert_eq!(crc8(&[0xBE, 0xEF]), 0x92);
}

fn bytes(t: u16, h: u16) -> [u8; 6] {
    let [t0, t1] = t.to_be_bytes();
    let [h0, h1] = h.to_be_bytes();
    [t0, t1, crc8(&[t0, t1]), h0, h1, crc8(&[h0, h1])]
}

#[test]
fn a_reading() {
    // 21.88 C: (2188 + 4500) * 65535 / 17500 = 25045.5
    let r = convert(&bytes(25046, 30000)).unwrap();
    assert_eq!(
        r,
        Reading {
            temp_cc: 2188,
            rh_cp: 5122
        }
    );
}

/// D10: V1 converted a zeroed buffer, -45.00 C and 0 %RH. Zero bytes
/// fail the CRC (CRC of 00 00 is 0x81), so they are no reading.
#[test]
fn zeroes_are_not_a_reading() {
    assert_eq!(convert(&[0; 6]), Err(Fault::Crc));
    let r = convert(&bytes(0, 0)).unwrap();
    assert_eq!(r.temp_cc, -4500); // a real zero tick still reads
}

#[test]
fn a_flipped_bit_is_caught() {
    let mut b = bytes(25046, 30000);
    b[1] ^= 0x04;
    assert_eq!(convert(&b), Err(Fault::Crc));
    let mut b = bytes(25046, 30000);
    b[4] ^= 0x80;
    assert_eq!(convert(&b), Err(Fault::Crc));
}

#[test]
fn humidity_is_clamped() {
    assert_eq!(convert(&bytes(25046, 0)).unwrap().rh_cp, 0);
    assert_eq!(convert(&bytes(25046, 65535)).unwrap().rh_cp, 10000);
}
