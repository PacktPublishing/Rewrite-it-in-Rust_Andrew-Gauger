//! V1's `app.c`, ported last: the sensor loop and the reading, in
//! Rust, calling the crates directly. The one C it still calls is
//! `power.c`, through the fence.

use core::cell::RefCell;
use core::sync::atomic::{
    AtomicBool, AtomicU8, AtomicU32, Ordering,
};

use cairn_log::Reading;
use cairn_nmea::{Assembler, LINE_MAX, Refused, Tracker};
use cairn_sample as sample;
use cairn_v1_sys as v1;
use cairn_wire::flags;
use critical_section::Mutex;
use defmt::warn;
use embassy_stm32::pac;
use embassy_time::Delay;

use crate::board::{Bus, exti8_init, millis, uart4_init};
use crate::fence::{self, call_c};
use crate::ported;

/// A reading every `REPORT_MS` (10 s on the bench; Cairn's units
/// build with 600000), the accelerometer every `ACCEL_MS`, as V1's
/// Makefile passes them.
const REPORT_MS: u32 = match option_env!("REPORT_MS") {
    Some(ms) => parse_ms(ms),
    None => 10_000,
};
#[cfg(not(accel_wake))]
const ACCEL_MS: u32 = match option_env!("ACCEL_MS") {
    Some(ms) => parse_ms(ms),
    None => 20,
};
/// A fix older than this many minutes sets the GPS-stale flag.
const STALE_MIN: u8 = 10;

pub(crate) const fn parse_ms(s: &str) -> u32 {
    let b = s.as_bytes();
    let (mut i, mut n) = (0, 0u32);
    while i < b.len() {
        assert!(b[i].is_ascii_digit(), "a time in ms: digits only");
        n = n * 10 + (b[i] - b'0') as u32;
        i += 1;
    }
    n
}

pub struct App {
    gps: Tracker,
    last_accel: u32,
    last_report: u32,
}

impl App {
    /// V1's `app_init`.
    pub fn init(bus: &mut Bus) -> App {
        let _ = call_c(&crate::BOOT, fence::POWER, v1::power_init);
        uart4_init();
        let floor = sample::SHOCK_FLOOR_MG;
        let accel = cairn_accel::init(
            &mut **bus,
            Delay,
            cfg!(accel_wake),
            floor,
        );
        if let Err(e) = accel {
            warn!(
                "iis2dlpc: init failed: {}",
                defmt::Debug2Format(&e)
            );
        }
        exti8_init();
        App {
            gps: Tracker::new(),
            last_accel: 0,
            last_report: 0,
        }
    }

    /// V1's `sensor_poll`: one GPS line, the accelerometer, and a
    /// reading when one is due.
    pub fn poll(&mut self, bus: &mut Bus) {
        let mut line = [0u8; LINE_MAX];
        let len = take_line(&mut line);
        if len > 0 {
            let got = self.gps.line(&line[..len], millis());
            if got == Err(Refused::Checksum) {
                let lost = GPS_OVERRUNS.load(Ordering::Relaxed);
                warn!("gps: bad checksum ({=u32} bytes lost)", lost);
            }
        }
        self.accel(bus);
        let now = millis();
        if now.wrapping_sub(self.last_report) >= REPORT_MS {
            if cfg!(accel_wake) {
                // Called once a second here, so a reading can run up
                // to a second late. Count from when it was due; more
                // than an interval behind, start over.
                self.last_report =
                    self.last_report.wrapping_add(REPORT_MS);
                if millis().wrapping_sub(self.last_report)
                    >= REPORT_MS
                {
                    self.last_report = millis();
                }
            } else {
                self.last_report = now;
            }
            self.report(bus);
        }
    }

    #[cfg(not(accel_wake))]
    fn accel(&mut self, bus: &mut Bus) {
        if millis().wrapping_sub(self.last_accel) >= ACCEL_MS {
            self.last_accel = millis();
            if let Ok(xyz) = cairn_accel::read_mg(&mut **bus, Delay) {
                sample::accel(xyz);
            }
        }
    }

    /// The ratchet: the accelerometer wakes the task for a sample at
    /// the floor or above the peak so far, and the threshold moves a
    /// step past each new peak.
    #[cfg(accel_wake)]
    fn accel(&mut self, bus: &mut Bus) {
        let _ = self.last_accel;
        if sample::take_wake() {
            tl_event(c"accel_wake");
            if let Ok(xyz) = cairn_accel::read_mg(&mut **bus, Delay) {
                sample::accel(xyz);
            }
            let next = sample::next_wake_mg();
            let _ = cairn_accel::wake_at(&mut **bus, Delay, next);
        }
    }

    /// V1's `report`: one reading into the log.
    fn report(&mut self, bus: &mut Bus) {
        let mut r = Reading {
            timestamp: millis() / 1000,
            ..Reading::default()
        };
        match cairn_sht40::read(&mut **bus, &mut Delay) {
            Ok(t) => {
                r.temp_cc = t.temp_cc;
                r.rh_cp = t.rh_cp;
            }
            Err(e) => {
                warn!(
                    "sht40: no reading: {}",
                    defmt::Debug2Format(&e)
                );
                r.flags |= flags::NO_TEMP_RH;
            }
        }
        r.peak_mg = sample::take_peak();
        if cfg!(accel_wake) {
            // A new window: back down to the floor.
            let floor = sample::SHOCK_FLOOR_MG;
            let _ = cairn_accel::wake_at(&mut **bus, Delay, floor);
        }
        let (batt, low) = power();
        r.batt_20mv = batt;
        let fix = self.gps.fix();
        r.lat_e7 = fix.lat_e7;
        r.lon_e7 = fix.lon_e7;
        r.sats = fix.sats;
        r.fix_age_min = 255;
        if fix.ever != 0 {
            let age = millis().wrapping_sub(fix.at_ms) / 60_000;
            r.fix_age_min = age.min(254) as u8;
        }
        if sample::take_shock() {
            r.flags |= flags::SHOCK;
        }
        if low {
            r.flags |= flags::LOW_BATTERY;
        }
        if r.fix_age_min > STALE_MIN {
            r.flags |= flags::GPS_STALE;
        }
        ported::log_push(&r);
    }
}

// power.c, still C. `call_c` takes an `extern "C" fn()`, so this
// runs inside power's fence and leaves the two answers here.

static BATT_20MV: AtomicU8 = AtomicU8::new(0);
static BATT_LOW: AtomicBool = AtomicBool::new(false);

unsafe extern "C" fn read_power() {
    let (batt, low) = unsafe {
        (v1::power_battery_20mv(), v1::power_battery_low() != 0)
    };
    BATT_20MV.store(batt, Ordering::Relaxed);
    BATT_LOW.store(low, Ordering::Relaxed);
}

/// The battery, from `power.c`. Zero and not low if power has
/// faulted: the frame then reads 0 mV, plainly no measurement.
fn power() -> (u8, bool) {
    match call_c(&crate::POWER, fence::POWER, read_power) {
        Ok(()) => (
            BATT_20MV.load(Ordering::Relaxed),
            BATT_LOW.load(Ordering::Relaxed),
        ),
        Err(_) => (0, false),
    }
}

// GPS lines. The interrupt assembles them; the sensor task takes one
// per poll. One line waits at a time, as in V1: a line that ends
// while another waits is dropped.

struct GpsLines {
    asm: Assembler,
    ready: [u8; LINE_MAX],
    ready_len: usize,
}

static GPS_LINES: Mutex<RefCell<GpsLines>> =
    Mutex::new(RefCell::new(GpsLines {
        asm: Assembler::new(),
        ready: [0; LINE_MAX],
        ready_len: 0,
    }));

/// Bytes UART4 lost: one arrived before the last was read.
static GPS_OVERRUNS: AtomicU32 = AtomicU32::new(0);

/// UART4's interrupt: one byte. Reading RDR clears RXNE; an overrun
/// needs its own clear, as V1's `uart_rx_byte` did.
pub fn gps_rx() {
    let uart = pac::UART4;
    let isr = uart.isr().read();
    if !(isr.rxne() || isr.ore()) {
        return;
    }
    let b = uart.rdr().read().dr() as u8;
    if isr.ore() {
        // A byte came while the last was unread: it is gone.
        GPS_OVERRUNS.fetch_add(1, Ordering::Relaxed);
        uart.icr().write(|w| w.set_ore(true));
    }
    critical_section::with(|cs| {
        let lines = &mut *GPS_LINES.borrow_ref_mut(cs);
        let ready_now = lines.ready_len == 0;
        if let Some(line) = lines.asm.push(b)
            && ready_now
        {
            lines.ready[..line.len()].copy_from_slice(line);
            lines.ready_len = line.len();
        }
    });
}

fn take_line(line: &mut [u8; LINE_MAX]) -> usize {
    critical_section::with(|cs| {
        let lines = &mut *GPS_LINES.borrow_ref_mut(cs);
        let len = lines.ready_len;
        line[..len].copy_from_slice(&lines.ready[..len]);
        lines.ready_len = 0;
        len
    })
}

#[cfg(all(accel_wake, feature = "timeline"))]
fn tl_event(name: &core::ffi::CStr) {
    unsafe extern "C" {
        fn tl_event(name: *const core::ffi::c_char);
    }
    unsafe { tl_event(name.as_ptr()) };
}

#[cfg(all(accel_wake, not(feature = "timeline")))]
fn tl_event(_: &core::ffi::CStr) {}
