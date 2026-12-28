//! V1's `sht40.c`: one high-repeatability measurement from the
//! Sensirion SHT40. V1 ignored the bus and both checksums, so a
//! failed read was a zeroed buffer, and zero ticks is -45.00 °C
//! (D10). Here a read is a reading or a fault, never both.
#![no_std]

use embedded_hal::delay::DelayNs;
use embedded_hal::i2c::I2c;

/// The SHT40-AD1B's address.
pub const ADDRESS: u8 = 0x44;
/// Measure T and RH, high repeatability (SHT4x datasheet V7.3).
const MEASURE: u8 = 0xFD;
/// The datasheet's 8.3 ms maximum, rounded up as V1 did.
const MEASURE_MS: u32 = 10;

/// One measurement, in hundredths: °C (clamped as V1's
/// `sample_temp_cc`) and %RH (clamped to 0 to 100).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub temp_cc: i16,
    pub rh_cp: u16,
}

/// Why there is no reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The write or the read failed: a NACK, a stuck bus, a refused
    /// lease.
    Bus,
    /// A word's CRC-8 does not match.
    Crc,
}

/// CRC-8, polynomial 0x31, initial value 0xFF (datasheet, 4.4).
pub fn crc8(data: &[u8]) -> u8 {
    data.iter().fold(0xFF, |mut crc, &b| {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 {
                crc << 1 ^ 0x31
            } else {
                crc << 1
            };
        }
        crc
    })
}

/// Measures once: the command, the wait, six bytes.
pub fn read<I: I2c, D: DelayNs>(
    i2c: &mut I,
    delay: &mut D,
) -> Result<Reading, Fault> {
    i2c.write(ADDRESS, &[MEASURE]).map_err(|_| Fault::Bus)?;
    delay.delay_ms(MEASURE_MS);
    let mut b = [0u8; 6];
    i2c.read(ADDRESS, &mut b).map_err(|_| Fault::Bus)?;
    convert(&b)
}

/// Six bytes, `[T T crc H H crc]`, into a reading.
pub fn convert(b: &[u8; 6]) -> Result<Reading, Fault> {
    if crc8(&b[0..2]) != b[2] || crc8(&b[3..5]) != b[5] {
        return Err(Fault::Crc);
    }
    let t = u32::from(u16::from_be_bytes([b[0], b[1]]));
    let h = u32::from(u16::from_be_bytes([b[3], b[4]]));
    // V1's integer formulas: -45 + 175 t / 65535, -6 + 125 h / 65535.
    let cc = -4500 + (17500 * t / 65535) as i32;
    let rh = (-600 + (12500 * h / 65535) as i32).clamp(0, 10000);
    Ok(Reading {
        temp_cc: cairn_sample::temp_cc(cc),
        rh_cp: rh as u16,
    })
}

#[cfg(test)]
mod tests;
