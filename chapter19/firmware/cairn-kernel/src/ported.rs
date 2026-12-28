//! The C-callable side of the ported modules: V1's own names and
//! signatures, for the C that still calls them. Since `app.c` was
//! ported, that is `radio.c` alone: `frame_pack` and `ringlog_pop`.
//! The log itself is here too.

use core::cell::UnsafeCell;

use cairn_log::batch::Batches;
use cairn_log::{Fault, Log, PAGE, Reading, Storage};
use cairn_v1_sys as v1;
use cairn_wire::{FRAME_LEN, Frame};
use defmt::{info, warn};
use embassy_time::Instant;

use crate::app::parse_ms;
use crate::board::{self, millis};

// frame.c

/// `frame_pack`, which `radio.c` calls, over `cairn-wire`. Rust lays
/// the frame out field by field, so D3's `-fpack-struct` no longer
/// decides where the bytes go.
///
/// # Safety
/// `r` points at a reading and `out` at 32 writable bytes, as
/// `frame.h` declares.
#[unsafe(no_mangle)]
unsafe extern "C" fn frame_pack(
    r: *const v1::reading_t,
    seq: u16,
    out: *mut u8,
) {
    let r = unsafe { &*r };
    let frame = Frame {
        version: 1,
        device_id: v1::DEVICE_ID,
        sequence: seq,
        timestamp: r.timestamp,
        temp_cc: r.temp_cc,
        rh_cp: r.rh_cp,
        peak_mg: r.peak_mg,
        flags: r.flags,
        batt_20mv: r.batt_20mv,
        lat_e7: r.lat_e7,
        lon_e7: r.lon_e7,
        fix_age_min: r.fix_age_min,
        sats: r.sats,
    };
    unsafe { out.cast::<[u8; FRAME_LEN]>().write(frame.encode()) };
}

// ringlog.c

/// The log's flash: bank 2 from `0x0808_0000`, 224 pages of readings
/// and 2 of cursor, 452 KB (MISSION.md, "Flash layout").
const LOG_OFFSET: u32 = 0x0008_0000;
const LOG_RING: u32 = 224;

struct Bank2;

impl Storage for Bank2 {
    fn read(&mut self, offset: u32, buf: &mut [u8]) {
        let at = LOG_OFFSET + offset;
        if board::flash().blocking_read(at, buf).is_err() {
            buf.fill(0xFF);
        }
    }
    fn program(
        &mut self,
        offset: u32,
        data: &[u8],
    ) -> Result<(), Fault> {
        let at = LOG_OFFSET + offset;
        board::flash().blocking_write(at, data).map_err(|_| Fault)
    }
    /// Interrupts wait while the page erases: the log says how long.
    fn erase(&mut self, page: u32) -> Result<(), Fault> {
        let from = LOG_OFFSET + page * PAGE;
        let t = Instant::now();
        let done = board::flash().blocking_erase(from, from + PAGE);
        let us = t.elapsed().as_micros();
        info!("log: page {=u32} erased in {=u64} us", page, us);
        done.map_err(|_| Fault)
    }
}

/// A check-in every 6 hours, 4 a day; `CHECKIN_MS` at build time
/// sets another (the bench uses minutes).
const CHECKIN_MS: u32 = match option_env!("CHECKIN_MS") {
    Some(ms) => parse_ms(ms),
    None => 6 * 3_600_000,
};

struct Ringlog {
    log: Option<Log<Bank2>>,
    when: Schedule,
}

/// When to send, beside the log.
struct Schedule {
    batches: Batches,
    sending: bool,
}

struct Single(UnsafeCell<Ringlog>);

// SAFETY: `ringlog_push` (the sensor task's C) and `ringlog_pop` (the
// radio task's) run on the one executor, one at a time; no interrupt
// touches the log.
unsafe impl Sync for Single {}

static RINGLOG: Single = Single(UnsafeCell::new(Ringlog {
    log: None,
    when: Schedule {
        batches: Batches::new(CHECKIN_MS, 0),
        sending: false,
    },
}));

/// The log, opened from flash on first use, and its batches.
fn ringlog() -> (&'static mut Log<Bank2>, &'static mut Schedule) {
    // SAFETY: see `Single`. One `&mut` to the whole, split below.
    let Ringlog { log, when } = unsafe { &mut *RINGLOG.0.get() };
    let log = log.get_or_insert_with(|| {
        let log = Log::open(Bank2, LOG_RING);
        info!(
            "log: {=u32} readings written, {=u32} unsent",
            log.written(),
            log.unsent()
        );
        log
    });
    (log, when)
}

/// One reading into flash, from `report` (src/app.rs).
pub(crate) fn log_push(r: &Reading) {
    let (log, when) = ringlog();
    if log.push(r).is_err() {
        warn!("log: the flash refused a reading");
    }
    when.batches.pushed(r.flags);
}

/// `ringlog_pop`, which `radio_poll` calls: false until a batch is
/// due, then each unsent reading, oldest first. The cursor in flash
/// moves on the pop: a reading popped is a reading sent.
///
/// # Safety
/// `r` points at a writable reading, as `ringlog.h` declares.
#[unsafe(no_mangle)]
unsafe extern "C" fn ringlog_pop(r: *mut v1::reading_t) -> bool {
    let (log, rl) = ringlog();
    if !rl.batches.open(millis()) {
        return false;
    }
    if !rl.sending {
        info!("log: a batch of {=u32}", log.unsent());
        rl.sending = true;
    }
    let got = match log.pop() {
        Ok(got) => got,
        Err(_) => {
            warn!("log: the flash refused the cursor");
            None
        }
    };
    let Some(x) = got else {
        rl.batches.close();
        rl.sending = false;
        return false;
    };
    unsafe {
        r.write(v1::reading_t {
            timestamp: x.timestamp,
            temp_cc: x.temp_cc,
            rh_cp: x.rh_cp,
            peak_mg: x.peak_mg,
            flags: x.flags,
            batt_20mv: x.batt_20mv,
            lat_e7: x.lat_e7,
            lon_e7: x.lon_e7,
            fix_age_min: x.fix_age_min,
            sats: x.sats,
        })
    };
    true
}
