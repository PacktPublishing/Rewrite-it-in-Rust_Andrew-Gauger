//! What a panic does on a device with no process to crash into.
//!
//! A panic, or a HardFault, writes one record into RAM the startup
//! code never zeroes, then resets. The next boot finds the record,
//! reports it, and clears it. Nothing here waits for a debugger: a
//! `bkpt` with the debug unit still enabled and no host attached
//! halts the core for good, which is V1's `while (1) {}` again.
//! (`panic-persist` does the same record-and-reset for panics alone.)

use core::fmt::{self, Write};
use core::mem::size_of;
use core::panic::PanicInfo;
use core::ptr::addr_of_mut;

use cortex_m::peripheral::SCB;
use cortex_m_rt::{exception, ExceptionFrame};
use heapless::String;

const MAGIC: u32 = 0x4341_4952; // "RIAC", little-endian
const FILE_LEN: usize = 48;
const MSG_LEN: usize = 96;

#[derive(Clone, Copy, PartialEq, defmt::Format)]
#[repr(u8)]
pub enum Kind {
    Panic = 1,
    HardFault = 2,
}

/// The record, as it sits in the `.panic` region. `check` ties
/// every field to `magic`, so RAM after a power-up, which holds
/// whatever it holds, does not read as a panic.
#[repr(C)]
struct Raw {
    magic: u32,
    kind: u8,
    file_len: u8,
    msg_len: u8,
    resets: u8,
    line: u32,
    pc: u32,
    file: [u8; FILE_LEN],
    msg: [u8; MSG_LEN],
    check: u32,
}

const _: () = assert!(size_of::<Raw>() <= 256);

#[unsafe(link_section = ".panic")]
static mut RECORD: Raw = Raw {
    magic: 0,
    kind: 0,
    file_len: 0,
    msg_len: 0,
    resets: 0,
    line: 0,
    pc: 0,
    file: [0; FILE_LEN],
    msg: [0; MSG_LEN],
    check: 0,
};

impl Raw {
    fn sum(&self) -> u32 {
        let lens = u32::from_le_bytes([
            self.kind,
            self.file_len,
            self.msg_len,
            self.resets,
        ]);
        self.magic ^ lens ^ self.line ^ self.pc.rotate_left(16)
    }
}

/// The last reset's panic, read back at boot.
pub struct Report {
    pub kind: Kind,
    pub file: String<FILE_LEN>,
    pub line: u32,
    pub pc: u32,
    pub msg: String<MSG_LEN>,
    /// Panics in a row, this one included.
    pub resets: u8,
}

impl defmt::Format for Report {
    fn format(&self, f: defmt::Formatter) {
        // Each kind prints what it records: a panic its source line
        // and message, a HardFault the address it stopped at.
        match self.kind {
            Kind::Panic => defmt::write!(
                f,
                "panic at {=str}:{=u32} ({=u8} in a row): {=str}",
                self.file.as_str(),
                self.line,
                self.resets,
                self.msg.as_str()
            ),
            Kind::HardFault => defmt::write!(
                f,
                "HardFault at pc={=u32:#010x} ({=u8} in a row)",
                self.pc,
                self.resets
            ),
        }
    }
}

/// Reads and clears the record. `None` after a clean reset or a
/// power-up. Call once, early in boot.
pub fn take() -> Option<Report> {
    // SAFETY: called once at boot, before any task runs and before
    // anything can panic again; nothing else holds the record.
    let raw = unsafe { &mut *addr_of_mut!(RECORD) };
    let valid = raw.magic == MAGIC
        && raw.check == raw.sum()
        && usize::from(raw.file_len) <= FILE_LEN
        && usize::from(raw.msg_len) <= MSG_LEN;
    let report = valid.then(|| Report {
        kind: if raw.kind == Kind::HardFault as u8 {
            Kind::HardFault
        } else {
            Kind::Panic
        },
        file: text(&raw.file[..usize::from(raw.file_len)]),
        line: raw.line,
        pc: raw.pc,
        msg: text(&raw.msg[..usize::from(raw.msg_len)]),
        resets: raw.resets,
    });
    // Keep the count of panics in a row; forget the rest.
    let resets = if valid { raw.resets } else { 0 };
    raw.magic = 0;
    raw.resets = resets;
    report
}

/// Called once boot has finished: the next panic is not "in a row".
pub fn boot_ok() {
    // SAFETY: as in `take`; a single byte, written by thread code.
    unsafe { (*addr_of_mut!(RECORD)).resets = 0 };
}

/// Bytes that were valid UTF-8 when written; anything else is
/// dropped rather than trusted.
fn text<const N: usize>(b: &[u8]) -> String<N> {
    let mut s = String::new();
    if let Ok(t) = core::str::from_utf8(b) {
        let _ = s.push_str(t);
    }
    s
}

/// A `fmt::Write` that keeps what fits and drops the rest, so a long
/// panic message is cut short instead of lost.
struct Truncate<'a, const N: usize>(&'a mut String<N>);

impl<const N: usize> Write for Truncate<'_, N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for c in s.chars() {
            if self.0.push(c).is_err() {
                break;
            }
        }
        Ok(())
    }
}

fn record(kind: Kind, file: &str, line: u32, pc: u32, msg: &str) {
    // The end of the path names the file; a dependency's path can
    // run past FILE_LEN, and its start is the registry directory.
    let mut cut = file.len().saturating_sub(FILE_LEN);
    while !file.is_char_boundary(cut) {
        cut += 1;
    }
    let file = &file.as_bytes()[cut..];
    let msg = &msg.as_bytes()[..msg.len().min(MSG_LEN)];
    // SAFETY: interrupts are off and this core is about to reset;
    // nothing else runs, so nothing else holds the record.
    let raw = unsafe { &mut *addr_of_mut!(RECORD) };
    // A record the last boot never cleared counts this one in a row.
    let before = raw.magic == MAGIC || raw.resets != 0;
    raw.resets = if before {
        raw.resets.saturating_add(1)
    } else {
        1
    };
    raw.kind = kind as u8;
    raw.line = line;
    raw.pc = pc;
    raw.file[..file.len()].copy_from_slice(file);
    raw.file_len = file.len() as u8;
    raw.msg[..msg.len()].copy_from_slice(msg);
    raw.msg_len = msg.len() as u8;
    raw.magic = MAGIC;
    raw.check = raw.sum();
}

/// The file and line for a record with no source location: a
/// HardFault, which the CPU raises mid-instruction, and a panic
/// without one. Displays print the pc for these instead.
const NOWHERE: (&str, u32) = ("", 0);

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    cortex_m::interrupt::disable();
    defmt::error!("{}", defmt::Display2Format(info));
    let (file, line) = info
        .location()
        .map_or(NOWHERE, |l| (l.file(), l.line()));
    let mut msg: String<MSG_LEN> = String::new();
    let _ = write!(Truncate(&mut msg), "{}", info.message());
    record(Kind::Panic, file, line, 0, &msg);
    SCB::sys_reset()
}

#[exception]
unsafe fn HardFault(frame: &ExceptionFrame) -> ! {
    defmt::error!("HardFault at pc={=u32:#010x}", frame.pc());
    let (file, line) = NOWHERE;
    record(Kind::HardFault, file, line, frame.pc(), "HardFault");
    SCB::sys_reset()
}

/// `defmt::panic!` logs its own message, then lands here; the record
/// gets the panic's place from the core panic this raises.
#[defmt::panic_handler]
fn defmt_panic() -> ! {
    core::panic!("defmt::panic (message in the defmt log)")
}

/// The report frame for `r`: `0xCB`, V1's device id, and what fits
/// of the record in 32 bytes. The message stays in the defmt log.
pub fn frame(r: &Report) -> [u8; cairn_wire::FRAME_LEN] {
    use cairn_wire::report::{self, Report as Wire};
    Wire {
        device_id: cairn_v1_sys::DEVICE_ID,
        kind: match r.kind {
            Kind::Panic => report::Kind::Panic,
            Kind::HardFault => report::Kind::HardFault,
        },
        resets: r.resets,
        line: u16::try_from(r.line).unwrap_or(u16::MAX),
        pc: r.pc,
        file: Wire::file_tail(r.file.as_str()),
    }
    .encode()
}
