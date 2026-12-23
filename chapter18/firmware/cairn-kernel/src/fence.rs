//! The kernel's fence around V1's modules. Each module's data is one
//! MPU region, read-only except while that module's code runs. The
//! only way into C is `call_c`, which opens the regions a call needs
//! and closes them after.

use core::arch::global_asm;
use core::cell::UnsafeCell;
use core::ptr::addr_of_mut;
use core::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

use cortex_m::asm::{dsb, isb};
use cortex_m::peripheral::{MPU, NVIC, SCB};
use defmt::{error, Format};
use embassy_stm32::interrupt::Interrupt;

/// A set of regions, one bit each, in `REGIONS` order.
pub type Regions = u8;
pub const LOG: Regions = 1 << 0;
pub const NMEA: Regions = 1 << 1;
pub const SENSOR: Regions = 1 << 2;
pub const POWER: Regions = 1 << 3;
pub const RADIO: Regions = 1 << 4;
pub const OTA: Regions = 1 << 5;
pub const ALL: Regions = 0x3f;

struct Region {
    name: &'static str,
    base: u32,
    size: u32,
}

/// The same addresses as memory.x.
const REGIONS: [Region; 6] = [
    Region {
        name: "ringlog",
        base: 0x2000_0000,
        size: 512,
    },
    Region {
        name: "nmea",
        base: 0x2000_0200,
        size: 256,
    },
    Region {
        name: "sensor",
        base: 0x2000_0300,
        size: 32,
    },
    Region {
        name: "power",
        base: 0x2000_0320,
        size: 32,
    },
    Region {
        name: "radio",
        base: 0x2000_0380,
        size: 128,
    },
    Region {
        name: "ota",
        base: 0x2000_0400,
        size: 32,
    },
];

/// Who is blamed when a call faults, and what to silence after.
pub struct Domain {
    pub name: &'static str,
    pub bit: u8,
    pub irq: Option<Interrupt>,
}

/// The call into C faulted, now or earlier, and was abandoned.
#[derive(Debug, Format)]
pub struct Failed;

// RASR: execute never, read-write or read-only, normal memory.
const XN: u32 = 1 << 28;
const AP_RW: u32 = 0b011 << 24;
const AP_RO: u32 = 0b110 << 24;
const NORMAL: u32 = (1 << 18) | (1 << 17); // shareable, cacheable

fn rasr(r: &Region, open: bool) -> u32 {
    let size = (r.size.trailing_zeros() - 1) << 1;
    let ap = if open { AP_RW } else { AP_RO };
    XN | ap | NORMAL | size | 1
}

fn zero(r: &Region) {
    for a in (r.base..r.base + r.size).step_by(4) {
        unsafe { (a as *mut u32).write_volatile(0) };
    }
}

/// Zeroes V1's data. Call once, before any C runs.
pub fn zero_v1_ram() {
    REGIONS.iter().for_each(zero);
}

/// Brings a failed domain back as it was at boot: zeroes `regions`,
/// clears the failure, and unmasks the domain's interrupt.
pub fn restart(d: &Domain, regions: Regions) {
    cortex_m::interrupt::free(|_| {
        let prev = OPEN.load(Ordering::Relaxed);
        apply(prev | regions); // the kernel writes them too
        for (i, r) in REGIONS.iter().enumerate() {
            if regions & 1 << i != 0 {
                zero(r);
            }
        }
        apply(prev);
        FAILED.fetch_and(!(1 << d.bit), Ordering::Relaxed);
    });
    if let Some(irq) = d.irq {
        unsafe { NVIC::unmask(irq) };
    }
}

/// V1's layout, as the linker placed it: rx_buf ends radio's
/// region, and ota_state starts ota's.
pub fn check_layout() {
    let rx = core::ptr::addr_of!(cairn_v1_sys::rx_buf);
    let ota = core::ptr::addr_of!(cairn_v1_sys::ota_state);
    let (radio, ota_r) = (&REGIONS[4], &REGIONS[5]);
    assert_eq!(rx as u32 + 64, radio.base + radio.size);
    assert_eq!(ota as u32, ota_r.base);
}

/// Programs the regions, all closed, and turns on the MPU and the
/// MemManage fault. Everything else keeps the default memory map.
pub fn init() {
    let mpu = unsafe { &*MPU::PTR };
    for (i, r) in REGIONS.iter().enumerate() {
        assert!(r.size.is_power_of_two() && r.size >= 32);
        assert!(r.base % r.size == 0);
        unsafe {
            mpu.rnr.write(i as u32);
            mpu.rbar.write(r.base);
            mpu.rasr.write(rasr(r, false));
        }
    }
    unsafe {
        mpu.ctrl.write(0b101); // ENABLE | PRIVDEFENA
        (*SCB::PTR).shcsr.modify(|v| v | 1 << 16); // MEMFAULTENA
    }
    dsb();
    isb();
}

fn apply(open: Regions) {
    let mpu = unsafe { &*MPU::PTR };
    for (i, r) in REGIONS.iter().enumerate() {
        unsafe {
            mpu.rnr.write(i as u32);
            mpu.rasr.write(rasr(r, open & 1 << i != 0));
        }
    }
    dsb();
    isb();
}

// What the fault handler needs to unwind a call: the stack pointer
// `c_enter` saved, and whose call it was. One per nested call: a
// task's, and an interrupt's on top of it.
const DEPTH_MAX: usize = 4;

#[derive(Clone, Copy)]
struct Entry {
    sp: u32,
    domain: *const Domain,
}

struct Entries(UnsafeCell<[Entry; DEPTH_MAX]>);
unsafe impl Sync for Entries {}

static ENTRIES: Entries = Entries(UnsafeCell::new(
    [Entry {
        sp: 0,
        domain: core::ptr::null(),
    }; DEPTH_MAX],
));
static DEPTH: AtomicUsize = AtomicUsize::new(0);
static OPEN: AtomicU8 = AtomicU8::new(0);
static FAILED: AtomicU8 = AtomicU8::new(0);

/// The domain whose C is running now, if any.
pub fn running() -> Option<&'static Domain> {
    let depth = DEPTH.load(Ordering::Relaxed);
    let entries = unsafe { &*ENTRIES.0.get() };
    let entry = entries.get(depth.checked_sub(1)?)?;
    unsafe { entry.domain.as_ref() }
}

pub fn failed(d: &Domain) -> bool {
    FAILED.load(Ordering::Relaxed) & 1 << d.bit != 0
}

unsafe extern "C" {
    fn c_enter(f: unsafe extern "C" fn(), sp: *mut u32) -> u32;
    fn c_abort();
}

/// Runs one C function with `open` writable and every other module
/// read-only, then puts back the fence it found.
pub fn call_c(
    d: &'static Domain,
    open: Regions,
    f: unsafe extern "C" fn(),
) -> Result<(), Failed> {
    if failed(d) {
        return Err(Failed);
    }
    let (prev, depth) = cortex_m::interrupt::free(|_| {
        let prev = OPEN.swap(open, Ordering::Relaxed);
        apply(open);
        let depth = DEPTH.fetch_add(1, Ordering::Relaxed);
        assert!(depth < DEPTH_MAX);
        unsafe { (*ENTRIES.0.get())[depth].domain = d };
        (prev, depth)
    });
    let sp = unsafe { addr_of_mut!((*ENTRIES.0.get())[depth].sp) };
    let abandoned = unsafe { c_enter(f, sp) };
    cortex_m::interrupt::free(|_| {
        DEPTH.store(depth, Ordering::Relaxed);
        OPEN.store(prev, Ordering::Relaxed);
        apply(prev);
    });
    match abandoned {
        0 => Ok(()),
        _ => Err(Failed),
    }
}

// c_enter saves the registers a C call must preserve and the stack
// pointer, then calls f. c_abort is where a faulted call resumes: it
// puts the stack pointer back and returns 1 from c_enter.
global_asm!(
    ".section .text.c_enter,\"ax\",%progbits",
    ".global c_enter",
    ".type c_enter,%function",
    ".thumb_func",
    "c_enter:",
    "  push {{r3-r11, lr}}",
    "  vpush {{s16-s31}}",
    "  mov r2, sp",
    "  str r2, [r1]",
    "  blx r0",
    "  movs r0, #0",
    "c_leave:",
    "  vpop {{s16-s31}}",
    "  pop {{r3-r11, pc}}",
    ".global c_abort",
    ".type c_abort,%function",
    ".thumb_func",
    "c_abort:",
    "  mov sp, r0",
    "  movs r0, #1",
    "  b c_leave",
);

// MemManage hands its stacked registers to `fence_fault`.
global_asm!(
    ".section .text.MemoryManagement,\"ax\",%progbits",
    ".global MemoryManagement",
    ".type MemoryManagement,%function",
    ".thumb_func",
    "MemoryManagement:",
    "  tst lr, #4",
    "  ite eq",
    "  mrseq r0, msp",
    "  mrsne r0, psp",
    "  b fence_fault",
);

fn region_of(addr: u32) -> &'static str {
    REGIONS
        .iter()
        .find(|r| (r.base..r.base + r.size).contains(&addr))
        .map_or("the kernel", |r| r.name)
}

/// A write hit a closed region. Logs it, fails the domain whose call
/// was running, and makes the exception return into `c_abort`.
#[unsafe(no_mangle)]
unsafe extern "C" fn fence_fault(frame: *mut u32) {
    // SAFETY: frame is the exception frame MemManage pushed, eight
    // words; SCB::PTR is the core's own register block.
    unsafe {
        let scb = &*SCB::PTR;
        let cfsr = scb.cfsr.read();
        let mmfar = scb.mmfar.read();
        let (lr, pc) = (*frame.add(5), *frame.add(6));
        let depth = DEPTH.load(Ordering::Relaxed);
        if depth == 0 {
            defmt::panic!(
                "MemManage outside C: pc={=u32:#010x} \
                 cfsr={=u32:#010x}",
                pc,
                cfsr
            );
        }
        let entry = (*ENTRIES.0.get())[depth - 1];
        let d = &*entry.domain;
        if cfsr & 1 << 7 != 0 {
            error!(
                "fence: {} wrote {=u32:#010x}, in {}'s region",
                d.name,
                mmfar,
                region_of(mmfar)
            );
        } else {
            error!("fence: {} faulted, no address", d.name);
        }
        error!(
            "  pc={=u32:#010x} lr={=u32:#010x} cfsr={=u32:#010x}",
            pc, lr, cfsr
        );
        FAILED.fetch_or(1 << d.bit, Ordering::Relaxed);
        if let Some(irq) = d.irq {
            NVIC::mask(irq);
        }
        error!("  {}: failed, abandoned, and fenced off", d.name);
        scb.cfsr.write(cfsr & 0xff); // clear the MemManage bits

        *frame.add(0) = entry.sp; // r0 for c_abort
        let resume = c_abort as unsafe extern "C" fn() as usize;
        *frame.add(6) = resume as u32 & !1;
        // Thumb state, no IT block.
        *frame.add(7) = (*frame.add(7) & 0x1ff) | 1 << 24;
    }
}
