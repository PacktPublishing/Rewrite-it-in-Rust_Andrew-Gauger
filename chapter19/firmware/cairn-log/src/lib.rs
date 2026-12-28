//! V1's `ringlog.c` kept 16 readings in RAM and lost them on every
//! reset. This keeps them in flash, in the half of the chip an update
//! is staged in (MISSION.md, "Flash layout"), and sends them in
//! batches.
//!
//! Layout, in 2 KB pages: the ring, then two cursor pages. A ring
//! page is an 8-byte header (the page's sequence number and its
//! complement) and 85 records of 24 bytes: a reading's 22 bytes and
//! a CRC-16. A cursor page holds 256 entries of 8 bytes: the index of
//! the next reading to send, and its complement. At boot a scan finds
//! the newest page, its first erased slot, and the highest cursor.
//! A reading is sent when it is popped: the cursor moves before the
//! radio has it, and nothing acknowledges it.
#![no_std]

pub mod batch;

pub const PAGE: u32 = 2048;
pub const RECORD: u32 = 24;
pub const PER_PAGE: u32 = 85;
const HEADER: u32 = 8;
const CURSOR_SLOTS: u32 = PAGE / 8;

/// One reading, the fields of V1's `reading_t`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reading {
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

impl Reading {
    fn encode(&self) -> [u8; RECORD as usize] {
        let mut b = [0u8; RECORD as usize];
        b[0..4].copy_from_slice(&self.timestamp.to_le_bytes());
        b[4..6].copy_from_slice(&self.temp_cc.to_le_bytes());
        b[6..8].copy_from_slice(&self.rh_cp.to_le_bytes());
        b[8..10].copy_from_slice(&self.peak_mg.to_le_bytes());
        b[10] = self.flags;
        b[11] = self.batt_20mv;
        b[12..16].copy_from_slice(&self.lat_e7.to_le_bytes());
        b[16..20].copy_from_slice(&self.lon_e7.to_le_bytes());
        b[20] = self.fix_age_min;
        b[21] = self.sats;
        let crc = cairn_wire::crc16(&b[..22]);
        b[22..].copy_from_slice(&crc.to_le_bytes());
        b
    }

    /// `None` for an erased slot, a torn write, or anything else
    /// whose CRC does not match.
    fn decode(b: &[u8; RECORD as usize]) -> Option<Reading> {
        let crc = u16::from_le_bytes([b[22], b[23]]);
        if crc != cairn_wire::crc16(&b[..22]) {
            return None;
        }
        let u32_at = |i: usize| [b[i], b[i + 1], b[i + 2], b[i + 3]];
        Some(Reading {
            timestamp: u32::from_le_bytes(u32_at(0)),
            temp_cc: i16::from_le_bytes([b[4], b[5]]),
            rh_cp: u16::from_le_bytes([b[6], b[7]]),
            peak_mg: u16::from_le_bytes([b[8], b[9]]),
            flags: b[10],
            batt_20mv: b[11],
            lat_e7: i32::from_le_bytes(u32_at(12)),
            lon_e7: i32::from_le_bytes(u32_at(16)),
            fix_age_min: b[20],
            sats: b[21],
        })
    }
}

/// The flash under the log. Offsets are from the log's start.
/// `program` takes 8-byte-aligned multiples of 8, each written once
/// after an erase, as the L4 requires.
pub trait Storage {
    fn read(&mut self, offset: u32, buf: &mut [u8]);
    fn program(
        &mut self,
        offset: u32,
        data: &[u8],
    ) -> Result<(), Fault>;
    fn erase(&mut self, page: u32) -> Result<(), Fault>;
}

/// The flash refused a program or an erase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fault;

/// The log. Indexes count every reading ever written: index `i` is
/// in the page with sequence number `i / PER_PAGE`, at slot
/// `i % PER_PAGE`, and that page is at `seq % ring` in the ring.
pub struct Log<S> {
    s: S,
    ring: u32,
    /// The index the next push writes.
    write: u32,
    /// The oldest index still in the ring.
    oldest: u32,
    /// The index the next pop sends, as the flash last recorded it.
    cursor: u32,
    /// Where the next cursor entry goes: page (0 or 1), slot.
    cursor_at: (u32, u32),
}

fn erased(b: &[u8]) -> bool {
    b.iter().all(|&x| x == 0xFF)
}

fn pair(b: &[u8; 8]) -> Option<u32> {
    let v = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let n = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
    (v == !n).then_some(v)
}

fn pair_bytes(v: u32) -> [u8; 8] {
    let mut b = [0u8; 8];
    b[..4].copy_from_slice(&v.to_le_bytes());
    b[4..].copy_from_slice(&(!v).to_le_bytes());
    b
}

impl<S: Storage> Log<S> {
    /// Finds the log in `s`: `ring` pages of readings, then the two
    /// cursor pages.
    pub fn open(mut s: S, ring: u32) -> Self {
        let mut newest: Option<u32> = None;
        let mut oldest: Option<u32> = None;
        for page in 0..ring {
            let mut h = [0u8; 8];
            s.read(page * PAGE, &mut h);
            if let Some(seq) = pair(&h)
                && seq % ring == page
            {
                newest = Some(newest.map_or(seq, |n| n.max(seq)));
                oldest = Some(oldest.map_or(seq, |o| o.min(seq)));
            }
        }
        let (write, oldest) = match (newest, oldest) {
            (Some(newest), Some(oldest)) => {
                let base = newest % ring * PAGE;
                let mut slot = PER_PAGE;
                for i in 0..PER_PAGE {
                    let mut r = [0u8; RECORD as usize];
                    s.read(base + HEADER + i * RECORD, &mut r);
                    if erased(&r) {
                        slot = i;
                        break;
                    }
                }
                (newest * PER_PAGE + slot, oldest * PER_PAGE)
            }
            _ => (0, 0),
        };
        let mut cursor = 0;
        let mut cursor_at = (0, 0);
        let mut best: Option<(u32, u32, u32)> = None;
        for page in 0..2 {
            for slot in 0..CURSOR_SLOTS {
                let mut e = [0u8; 8];
                s.read((ring + page) * PAGE + slot * 8, &mut e);
                if let Some(v) = pair(&e)
                    && best.is_none_or(|(b, _, _)| v >= b)
                {
                    best = Some((v, page, slot));
                }
            }
        }
        if let Some((v, page, slot)) = best {
            cursor = v;
            cursor_at = (page, slot + 1);
        }
        Log {
            s,
            ring,
            write,
            oldest,
            cursor,
            cursor_at,
        }
    }

    /// Readings written and not yet sent.
    pub fn unsent(&self) -> u32 {
        self.write - self.cursor.max(self.oldest)
    }

    pub fn written(&self) -> u32 {
        self.write
    }

    /// Writes one reading. Starting a page erases it first: once the
    /// ring is full, that drops the oldest 85, sent or not.
    pub fn push(&mut self, r: &Reading) -> Result<(), Fault> {
        let slot = self.write % PER_PAGE;
        let seq = self.write / PER_PAGE;
        let page = seq % self.ring;
        if slot == 0 {
            self.s.erase(page)?;
            self.s.program(page * PAGE, &pair_bytes(seq))?;
            if seq >= self.ring {
                self.oldest = (seq + 1 - self.ring) * PER_PAGE;
            }
        }
        let at = page * PAGE + HEADER + slot * RECORD;
        self.s.program(at, &r.encode())?;
        self.write += 1;
        Ok(())
    }

    /// The oldest unsent reading, and the cursor moved past it in
    /// flash before it is returned. A record that fails its CRC (a
    /// write a reset cut short) is skipped.
    pub fn pop(&mut self) -> Result<Option<Reading>, Fault> {
        loop {
            let next = self.cursor.max(self.oldest);
            if next >= self.write {
                return Ok(None);
            }
            let page = next / PER_PAGE % self.ring;
            let slot = next % PER_PAGE;
            let mut b = [0u8; RECORD as usize];
            self.s.read(page * PAGE + HEADER + slot * RECORD, &mut b);
            self.set_cursor(next + 1)?;
            if let Some(r) = Reading::decode(&b) {
                return Ok(Some(r));
            }
        }
    }

    fn set_cursor(&mut self, v: u32) -> Result<(), Fault> {
        let (mut page, mut slot) = self.cursor_at;
        if slot == CURSOR_SLOTS {
            page ^= 1;
            slot = 0;
            self.s.erase(self.ring + page)?;
        }
        let at = (self.ring + page) * PAGE + slot * 8;
        let mut e = [0u8; 8];
        self.s.read(at, &mut e);
        if !erased(&e) {
            // A first boot over old bytes: start this page clean.
            self.s.erase(self.ring + page)?;
            slot = 0;
        }
        let at = (self.ring + page) * PAGE + slot * 8;
        self.s.program(at, &pair_bytes(v))?;
        self.cursor = v;
        self.cursor_at = (page, slot + 1);
        Ok(())
    }

    pub fn into_storage(self) -> S {
        self.s
    }
}

#[cfg(test)]
mod tests;
