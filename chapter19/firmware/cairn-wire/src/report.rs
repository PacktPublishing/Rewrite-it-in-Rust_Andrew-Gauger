//! The panic report: a second kind of frame, sent once after a reset
//! that a panic or a HardFault caused.
//!
//! V1's frame has no type field, and nothing reads its version
//! byte: a gateway accepts any 32 bytes that start with `0xCA` and
//! carry a good CRC. So the report starts with its own magic byte,
//! `0xCB`. A gateway that knows only readings scans past it, a byte
//! at a time, to the next `0xCA`.
//!
//! | Offset | Field | Type |
//! |---|---|---|
//! | 0 | magic `0xCB` | u8 |
//! | 1 | version | u8 |
//! | 2 | device id | u32 |
//! | 6 | kind: 1 panic, 2 HardFault | u8 |
//! | 7 | panics in a row | u8 |
//! | 8 | line (0: none) | u16 |
//! | 10 | PC (0 for a panic) | u32 |
//! | 14 | the file path's last 16 bytes, zero-padded | [u8; 16] |
//! | 30 | CRC-16, as the reading's | u16 |

use crate::{crc16, Error, FRAME_LEN};

pub const MAGIC: u8 = 0xCB;
pub const VERSION: u8 = 1;
pub const FILE_LEN: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Panic = 1,
    HardFault = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub device_id: u32,
    pub kind: Kind,
    pub resets: u8,
    pub line: u16,
    pub pc: u32,
    pub file: [u8; FILE_LEN],
}

impl Report {
    /// The last `FILE_LEN` bytes of `path`, the part that names the
    /// file. Cut at a character boundary, so it stays UTF-8.
    pub fn file_tail(path: &str) -> [u8; FILE_LEN] {
        let mut cut = path.len().saturating_sub(FILE_LEN);
        while !path.is_char_boundary(cut) {
            cut += 1;
        }
        let tail = &path.as_bytes()[cut..];
        let mut file = [0u8; FILE_LEN];
        file[..tail.len()].copy_from_slice(tail);
        file
    }

    /// The file, up to its first zero byte.
    pub fn file_str(&self) -> &str {
        let n = self.file.iter().position(|&b| b == 0);
        let bytes = &self.file[..n.unwrap_or(FILE_LEN)];
        core::str::from_utf8(bytes).unwrap_or("?")
    }

    pub fn encode(&self) -> [u8; FRAME_LEN] {
        let mut b = [0u8; FRAME_LEN];
        b[0] = MAGIC;
        b[1] = VERSION;
        b[2..6].copy_from_slice(&self.device_id.to_be_bytes());
        b[6] = self.kind as u8;
        b[7] = self.resets;
        b[8..10].copy_from_slice(&self.line.to_be_bytes());
        b[10..14].copy_from_slice(&self.pc.to_be_bytes());
        b[14..30].copy_from_slice(&self.file);
        let crc = crc16(&b[..30]);
        b[30..].copy_from_slice(&crc.to_be_bytes());
        b
    }

    pub fn decode(b: &[u8; FRAME_LEN]) -> Result<Report, Error> {
        if b[0] != MAGIC {
            return Err(Error::Magic(b[0]));
        }
        let sent = u16::from_be_bytes([b[30], b[31]]);
        let computed = crc16(&b[..30]);
        if sent != computed {
            return Err(Error::Crc { sent, computed });
        }
        let kind = match b[6] {
            1 => Kind::Panic,
            2 => Kind::HardFault,
            k => return Err(Error::Kind(k)),
        };
        let mut file = [0u8; FILE_LEN];
        file.copy_from_slice(&b[14..30]);
        Ok(Report {
            device_id: u32::from_be_bytes([b[2], b[3], b[4], b[5]]),
            kind,
            resets: b[7],
            line: u16::from_be_bytes([b[8], b[9]]),
            pc: u32::from_be_bytes([b[10], b[11], b[12], b[13]]),
            file,
        })
    }
}
