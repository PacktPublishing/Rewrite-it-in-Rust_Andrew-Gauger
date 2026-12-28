extern crate std;
use super::batch::*;
use super::*;
use std::vec;
use std::vec::Vec;

/// Flash in RAM, with the L4's rules: erased is 0xFF, a byte is
/// programmed once after an erase, programs are aligned 8-byte units.
struct Ram {
    bytes: Vec<u8>,
    erases: Vec<u32>,
}

impl Ram {
    fn new(pages: u32) -> Self {
        Ram {
            bytes: vec![0xFF; (pages * PAGE) as usize],
            erases: vec![0; pages as usize],
        }
    }
}

impl Storage for &mut Ram {
    fn read(&mut self, offset: u32, buf: &mut [u8]) {
        let o = offset as usize;
        buf.copy_from_slice(&self.bytes[o..o + buf.len()]);
    }
    fn program(
        &mut self,
        offset: u32,
        data: &[u8],
    ) -> Result<(), Fault> {
        assert!(offset % 8 == 0 && data.len() % 8 == 0);
        let o = offset as usize;
        let dst = &mut self.bytes[o..o + data.len()];
        assert!(
            dst.iter().all(|&b| b == 0xFF),
            "programmed twice at {o}"
        );
        dst.copy_from_slice(data);
        Ok(())
    }
    fn erase(&mut self, page: u32) -> Result<(), Fault> {
        let o = (page * PAGE) as usize;
        self.bytes[o..o + PAGE as usize].fill(0xFF);
        self.erases[page as usize] += 1;
        Ok(())
    }
}

const RING: u32 = 4;

fn reading(n: u32) -> Reading {
    Reading {
        timestamp: n,
        temp_cc: 2100,
        flags: 0,
        ..Reading::default()
    }
}

fn pop_all(log: &mut Log<&mut Ram>) -> Vec<u32> {
    let mut out = Vec::new();
    while let Some(r) = log.pop().unwrap() {
        out.push(r.timestamp);
    }
    out
}

#[test]
fn readings_come_back_in_order() {
    let mut ram = Ram::new(RING + 2);
    let mut log = Log::open(&mut ram, RING);
    for n in 0..10 {
        log.push(&reading(n)).unwrap();
    }
    assert_eq!(log.unsent(), 10);
    assert_eq!(pop_all(&mut log), (0..10).collect::<Vec<_>>());
    assert_eq!(log.pop().unwrap(), None);
}

/// V1 lost its 16 readings on every reset. Here a reset mid-log
/// keeps every unsent reading, and the cursor keeps what was sent.
#[test]
fn a_reset_keeps_the_unsent_and_the_cursor() {
    let mut ram = Ram::new(RING + 2);
    let mut log = Log::open(&mut ram, RING);
    for n in 0..100 {
        log.push(&reading(n)).unwrap();
    }
    for _ in 0..30 {
        log.pop().unwrap();
    }
    drop(log);
    let mut log = Log::open(&mut ram, RING);
    assert_eq!(log.written(), 100);
    assert_eq!(log.unsent(), 70);
    log.push(&reading(100)).unwrap();
    assert_eq!(pop_all(&mut log), (30..101).collect::<Vec<_>>());
}

/// The ring full: starting a page erases it, and its 85 readings go,
/// sent or not. Oldest is dropped, as in V1.
#[test]
fn a_full_ring_drops_the_oldest_page() {
    let mut ram = Ram::new(RING + 2);
    let mut log = Log::open(&mut ram, RING);
    let n = RING * PER_PAGE + 1;
    for i in 0..n {
        log.push(&reading(i)).unwrap();
    }
    let sent = pop_all(&mut log);
    assert_eq!(sent.first(), Some(&PER_PAGE));
    assert_eq!(sent.len() as u32, n - PER_PAGE);
    drop(log);
    let log = Log::open(&mut ram, RING);
    assert_eq!(log.written(), n);
    assert_eq!(log.unsent(), 0);
}

/// The two cursor pages take turns: 256 pops fill one, and the next
/// erases the other. A reset at any point finds the highest entry.
#[test]
fn the_cursor_pages_take_turns() {
    let mut ram = Ram::new(RING + 2);
    let mut log = Log::open(&mut ram, RING);
    let n = 3 * CURSOR_SLOTS + 7;
    for i in 0..n {
        log.push(&reading(i)).unwrap();
        assert_eq!(log.pop().unwrap().unwrap().timestamp, i);
    }
    drop(log);
    let erases = ram.erases.clone();
    // 775 pops: page 0 (fresh), page 1 (erased once), page 0
    // (erased once), page 1 again (its second erase).
    assert_eq!(&erases[RING as usize..], [1, 2]);
    let log = Log::open(&mut ram, RING);
    assert_eq!(log.unsent(), 0);
}

/// A reset during a program leaves a record that fails its CRC: the
/// pop skips it, and the push after the reset goes to the next slot.
#[test]
fn a_torn_record_is_skipped() {
    let mut ram = Ram::new(RING + 2);
    let mut log = Log::open(&mut ram, RING);
    for n in 0..3 {
        log.push(&reading(n)).unwrap();
    }
    drop(log);
    // Slot 3's first 8 bytes programmed, the rest not.
    let at = (HEADER + 3 * RECORD) as usize;
    ram.bytes[at..at + 8].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
    let mut log = Log::open(&mut ram, RING);
    assert_eq!(log.written(), 4);
    log.push(&reading(4)).unwrap();
    assert_eq!(pop_all(&mut log), [0, 1, 2, 4]);
}

/// Chapter 21 owns flushing the log before an update image lands in
/// the same flash. Until then, image bytes there are no readings.
#[test]
fn image_bytes_are_not_a_log() {
    let mut ram = Ram::new(RING + 2);
    let mut x = 0x1234_5678u32;
    for b in ram.bytes.iter_mut() {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        *b = x as u8;
    }
    let mut log = Log::open(&mut ram, RING);
    assert_eq!(log.written(), 0);
    assert_eq!(log.pop().unwrap(), None);
    log.push(&reading(7)).unwrap();
    assert_eq!(pop_all(&mut log), [7]);
}

#[test]
fn a_record_is_24_bytes_and_round_trips() {
    let r = Reading {
        timestamp: 600,
        temp_cc: -1825,
        rh_cp: 5512,
        peak_mg: 2600,
        flags: 0x05,
        batt_20mv: 163,
        lat_e7: 519_550_116,
        lon_e7: -40_479_933,
        fix_age_min: 3,
        sats: 9,
    };
    let b = r.encode();
    assert_eq!(b.len(), 24);
    assert_eq!(Reading::decode(&b), Some(r));
    assert_eq!(Reading::decode(&[0xFF; 24]), None);
}

#[test]
fn check_ins_and_the_bucket() {
    let six_h = 6 * HOUR_MS;
    let mut b = Batches::new(six_h, 0);
    assert!(!b.open(1000));
    b.pushed(0x04); // GPS stale is not an alert
    assert!(!b.open(2000));
    b.pushed(0x01); // a shock: the token is there
    assert!(b.open(3000));
    b.close();
    b.pushed(0x01); // another, ten minutes later: no token
    assert!(!b.open(603_000));
    assert!(!b.open(3000 + HOUR_MS - 1));
    assert!(b.open(3000 + HOUR_MS)); // the token is back
    b.close();
    assert!(!b.open(six_h - 1));
    assert!(b.open(six_h)); // the check-in
    b.close();
    assert!(!b.open(six_h + 1));
}
