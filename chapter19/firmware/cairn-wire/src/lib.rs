//! V1's 32-byte radio frame, byte for byte.
//!
//! The frame is fixed: V1 sends it, the gateway decodes it, and V2
//! must send the same bytes, because during the migration the
//! gateway cannot know which firmware built a frame. Big-endian,
//! CRC-16/CCITT-FALSE over bytes 0 to 29.
//!
//! | Offset | Field | Type |
//! |---|---|---|
//! | 0 | magic `0xCA` | u8 |
//! | 1 | version | u8 |
//! | 2 | device id | u32 |
//! | 6 | sequence | u16 |
//! | 8 | timestamp, s | u32 |
//! | 12 | temperature, 0.01 °C | i16 |
//! | 14 | humidity, 0.01 %RH | u16 |
//! | 16 | peak shock, mg | u16 |
//! | 18 | flags | u8 |
//! | 19 | battery, mV / 20 | u8 |
//! | 20 | latitude, 1e-7 degrees | i32 |
//! | 24 | longitude, 1e-7 degrees | i32 |
//! | 28 | fix age, minutes (255: never) | u8 |
//! | 29 | satellites | u8 |
//! | 30 | CRC-16 | u16 |
//!
//! [`Frame`] writes and reads each field at its offset with
//! `to_be_bytes` and `from_be_bytes`. Nothing depends on how a
//! compiler lays out a struct, or on which flags it was given.
#![cfg_attr(not(test), no_std)]

pub mod packed;

/// The reading's flags (V1's `reading.h`, and one V1 never set).
pub mod flags {
    pub const SHOCK: u8 = 0x01;
    pub const LOW_BATTERY: u8 = 0x02;
    pub const GPS_STALE: u8 = 0x04;
    /// The SHT40 gave no reading: temperature and humidity are zero
    /// and mean nothing (Chapter 19).
    pub const NO_TEMP_RH: u8 = 0x08;
}

pub const FRAME_LEN: usize = 32;
pub const MAGIC: u8 = 0xCA;

/// One reading, as the frame carries it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub version: u8,
    pub device_id: u32,
    pub sequence: u16,
    pub timestamp: u32,
    pub temp_cc: i16,
    pub rh_cp: u16,
    pub peak_mg: u16,
    pub flags: u8,
    pub batt_20mv: u8,
    pub lat_e7: i32,
    pub lon_e7: i32,
    pub fix_age_min: u8,
    pub sats: u8,
}

/// Why a frame was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Magic(u8),
    Crc { sent: u16, computed: u16 },
    /// A panic report of a kind this crate does not know.
    Kind(u8),
    /// Bytes that are not one frame long.
    Len(usize),
}

impl Frame {
    pub fn encode(&self) -> [u8; FRAME_LEN] {
        let mut b = [0u8; FRAME_LEN];
        b[0] = MAGIC;
        b[1] = self.version;
        b[2..6].copy_from_slice(&self.device_id.to_be_bytes());
        b[6..8].copy_from_slice(&self.sequence.to_be_bytes());
        b[8..12].copy_from_slice(&self.timestamp.to_be_bytes());
        b[12..14].copy_from_slice(&self.temp_cc.to_be_bytes());
        b[14..16].copy_from_slice(&self.rh_cp.to_be_bytes());
        b[16..18].copy_from_slice(&self.peak_mg.to_be_bytes());
        b[18] = self.flags;
        b[19] = self.batt_20mv;
        b[20..24].copy_from_slice(&self.lat_e7.to_be_bytes());
        b[24..28].copy_from_slice(&self.lon_e7.to_be_bytes());
        b[28] = self.fix_age_min;
        b[29] = self.sats;
        let crc = crc16(&b[..30]);
        b[30..].copy_from_slice(&crc.to_be_bytes());
        b
    }

    #[cfg_attr(feature = "no-panic", no_panic::no_panic)]
    pub fn decode(b: &[u8; FRAME_LEN]) -> Result<Frame, Error> {
        if b[0] != MAGIC {
            return Err(Error::Magic(b[0]));
        }
        let sent = u16::from_be_bytes([b[30], b[31]]);
        let computed = crc16(&b[..30]);
        if sent != computed {
            return Err(Error::Crc { sent, computed });
        }
        let u16_at = |i: usize| [b[i], b[i + 1]];
        let u32_at = |i: usize| [b[i], b[i + 1], b[i + 2], b[i + 3]];
        Ok(Frame {
            version: b[1],
            device_id: u32::from_be_bytes(u32_at(2)),
            sequence: u16::from_be_bytes(u16_at(6)),
            timestamp: u32::from_be_bytes(u32_at(8)),
            temp_cc: i16::from_be_bytes(u16_at(12)),
            rh_cp: u16::from_be_bytes(u16_at(14)),
            peak_mg: u16::from_be_bytes(u16_at(16)),
            flags: b[18],
            batt_20mv: b[19],
            lat_e7: i32::from_be_bytes(u32_at(20)),
            lon_e7: i32::from_be_bytes(u32_at(24)),
            fix_age_min: b[28],
            sats: b[29],
        })
    }

    /// For bytes off a stream, whose length the type does not know.
    #[cfg_attr(feature = "no-panic", no_panic::no_panic)]
    pub fn from_bytes(b: &[u8]) -> Result<Frame, Error> {
        let b = b.try_into().map_err(|_| Error::Len(b.len()))?;
        Frame::decode(b)
    }
}

/// CRC-16/CCITT-FALSE: polynomial 0x1021, initial value 0xFFFF.
pub fn crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &byte in data {
        crc ^= (byte as u16) << 8;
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

#[cfg(test)]
mod tests;

pub mod report;
