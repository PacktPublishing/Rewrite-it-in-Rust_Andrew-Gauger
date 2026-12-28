//! The kernel's idle loop. Embassy's own thread executor polls its
//! tasks and then sleeps with WFE; this loop does the same, so the
//! kernel decides what sleeping means. By default it is the
//! Cortex-M4's Sleep mode at 16 MHz. With `--features stop2` it is
//! the deepest Stop mode the peripherals allow, through
//! embassy-stm32's `low_power::sleep`.
//!
//! With the `timeline` feature it also times every wake, and each
//! second logs the time in each state for power-model:
//!
//!     t=4000.000 state=run16
//!     t=4000.815 state=stop2_rtc
//!
//! A second's wakes are logged as one block at its start, then each
//! sleeping state's total. power-model only adds up the time in each
//! state, so the totals are the same.
//!
//! The probe cannot read SRAM while the chip is in Stop: reads come
//! back zero, and probe-rs loses RTT. So each second also goes into
//! `TL_RAM`. When it is full (310 seconds, or `TL_SECONDS` at build
//! time) the run is over: the kernel stays out of Stop, and
//! `../tl-dump.py` reads the table over SWD.

use embassy_executor::raw::Executor;

/// What the core did while it waited.
#[derive(Clone, Copy)]
#[allow(dead_code)]
pub enum Slept {
    /// WFE or WFI with SLEEPDEEP clear: Sleep mode, HSI16 running.
    Sleep,
    Stop1,
    Stop2,
    /// A task was woken while the last poll ran: no sleep at all.
    Not,
}

pub fn run(exec: &'static Executor) -> ! {
    let mut tl = timeline::Timeline::new();
    loop {
        unsafe { exec.poll() };
        tl.sleep(wait);
    }
}

#[cfg(not(feature = "stop2"))]
mod pend {
    /// The context Embassy's thread executor passes: its pender wakes
    /// WFE with SEV.
    pub const PENDER: usize = usize::MAX;

    pub fn init() {}
}

#[cfg(not(feature = "stop2"))]
fn wait() -> Slept {
    cortex_m::asm::wfe();
    Slept::Sleep
}

#[cfg(feature = "stop2")]
mod pend {
    use core::sync::atomic::{AtomicBool, Ordering};

    use embassy_stm32::interrupt::Interrupt;
    use embassy_stm32::interrupt::{self, InterruptExt, Priority};

    /// WFI does not wake on SEV, so the pender sets a spare interrupt
    /// pending instead (embassy-executor's `executor-interrupt`). Its
    /// handler notes that there is work, for a wake that lands while
    /// a poll is still running.
    pub const PENDER: usize = Interrupt::SWPMI1 as u16 as usize;
    pub static WORK: AtomicBool = AtomicBool::new(false);

    #[embassy_stm32::interrupt]
    fn SWPMI1() {
        WORK.store(true, Ordering::SeqCst);
    }

    pub fn init() {
        interrupt::SWPMI1.set_priority(Priority::P15);
        unsafe { interrupt::SWPMI1.enable() };
    }
}

pub use pend::{init, PENDER};

/// Sleep in whatever mode `low_power::sleep` chose, and say which:
/// it leaves SLEEPDEEP set after a Stop, and LPMS names which one.
#[cfg(feature = "stop2")]
fn wait() -> Slept {
    use core::sync::atomic::Ordering;
    use embassy_stm32::pac::pwr::vals::Lpms;
    use embassy_stm32::pac::PWR;

    critical_section::with(|cs| {
        if pend::WORK.swap(false, Ordering::SeqCst) {
            return Slept::Not;
        }
        unsafe { embassy_stm32::low_power::sleep(cs) };
        let scb = cortex_m::peripheral::SCB::PTR;
        let scr = unsafe { (*scb).scr.read() };
        if scr & (1 << 2) == 0 {
            return Slept::Sleep;
        }
        match PWR.cr1().read().lpms() {
            Lpms::STOP2 => Slept::Stop2,
            _ => Slept::Stop1,
        }
    })
}

#[cfg(feature = "timeline")]
mod timeline {
    use core::ffi::{c_char, CStr};
    use defmt::info;
    use embassy_time::Instant;

    use super::Slept;

    const WINDOW_US: u64 = 1_000_000;
    const MS: u64 = 1000;
    /// The RTC runs on the crystal in both Stop modes: power-model's
    /// `_rtc` rows.
    const NAMES: [&str; 3] = ["sleep16", "stop1_rtc", "stop2_rtc"];

    const WINDOWS: usize = match option_env!("TL_SECONDS") {
        Some(s) => parse(s),
        None => 310,
    };
    const EVENTS: usize = 64;

    const fn parse(s: &str) -> usize {
        let b = s.as_bytes();
        let (mut i, mut n) = (0, 0);
        while i < b.len() {
            assert!(b[i].is_ascii_digit(), "TL_SECONDS: digits only");
            n = n * 10 + (b[i] - b'0') as usize;
            i += 1;
        }
        n
    }

    /// Every second and every event, for `tl-dump.py`: a window is
    /// its start in ms, then µs awake, in Sleep, Stop 1, and Stop 2;
    /// an event is its time in µs and 1 for `report`, 2 for
    /// `accel_wake`, 0 for anything else. 6.7 KB of SRAM at 310 s.
    #[repr(C)]
    pub struct TlRam {
        magic: u32,
        capacity: [u32; 2],
        windows: u32,
        events: u32,
        window: [[u32; 5]; WINDOWS],
        event: [[u32; 2]; EVENTS],
    }

    #[unsafe(no_mangle)]
    #[used]
    static mut TL_RAM: TlRam = TlRam {
        magic: 0x544C_524D, // "TLRM"
        capacity: [WINDOWS as u32, EVENTS as u32],
        windows: 0,
        events: 0,
        window: [[0; 5]; WINDOWS],
        event: [[0; 2]; EVENTS],
    };

    pub struct Timeline {
        /// Where the current second starts.
        start: u64,
        /// Microseconds awake since `start`.
        awake: u64,
        /// Microseconds in each of `NAMES` since `start`.
        slept: [u64; 3],
        /// When the core last woke.
        woke: u64,
    }

    impl Timeline {
        pub fn new() -> Self {
            let now = Instant::now().as_micros();
            Self {
                start: now - now % WINDOW_US,
                awake: 0,
                slept: [0; 3],
                woke: now,
            }
        }

        /// Sleeps, counts the time since the last wake as awake, and
        /// the time asleep against the state the core was in.
        pub fn sleep(&mut self, wait: fn() -> Slept) {
            let now = Instant::now().as_micros();
            let slept = wait();
            let i = match slept {
                Slept::Sleep => 0,
                Slept::Stop1 => 1,
                Slept::Stop2 => 2,
                Slept::Not => return,
            };
            self.awake += now - self.woke;
            self.woke = Instant::now().as_micros();
            self.slept[i] += self.woke - now;
            if self.woke >= self.start + WINDOW_US {
                self.log();
            }
        }

        fn log(&mut self) {
            // Only this loop and `tl_event` touch TL_RAM, and the
            // event hook runs inside a poll, never during this call.
            let ram = unsafe { &mut *(&raw mut TL_RAM) };
            let n = ram.windows as usize;
            if let Some(w) = ram.window.get_mut(n) {
                let [a, b, c] = self.slept.map(|us| us as u32);
                let ms = (self.start / MS) as u32;
                *w = [ms, self.awake as u32, a, b, c];
                ram.windows += 1;
                #[cfg(feature = "stop2")]
                if ram.windows as usize == WINDOWS {
                    use embassy_stm32::rcc::{StopMode, WakeGuard};
                    // The run is over: Sleep from here on, so the
                    // probe can read the table.
                    core::mem::forget(WakeGuard::new(StopMode::Stop1));
                }
            }
            let mut t = self.start;
            let (ms, us) = (t / MS, t % MS);
            info!("t={=u64}.{=u64:03} state=run16", ms, us);
            t += self.awake;
            for (us, name) in self.slept.iter().zip(NAMES) {
                if *us > 0 {
                    let (ms, f) = (t / MS, t % MS);
                    info!(
                        "t={=u64}.{=u64:03} state={=str}",
                        ms, f, name
                    );
                    t += us;
                }
            }
            self.start = self.woke - self.woke % WINDOW_US;
            self.awake = 0;
            self.slept = [0; 3];
        }
    }

    /// V1's hook (`src/timeline.h`), called from `radio_poll` when
    /// a frame goes out.
    #[unsafe(no_mangle)]
    unsafe extern "C" fn tl_event(name: *const c_char) {
        // SAFETY: V1 passes a string literal.
        let name = unsafe { CStr::from_ptr(name) };
        let name = name.to_str().unwrap_or("?");
        let t = Instant::now().as_micros();
        // SAFETY: as in `log`, which never runs during a poll.
        let ram = unsafe { &mut *(&raw mut TL_RAM) };
        if let Some(e) = ram.event.get_mut(ram.events as usize) {
            let code = match name {
                "report" => 1,
                "accel_wake" => 2,
                _ => 0,
            };
            *e = [t as u32, code];
            ram.events += 1;
        }
        let (ms, us) = (t / MS, t % MS);
        info!("t={=u64}.{=u64:03} event={=str}", ms, us, name);
    }
}

#[cfg(not(feature = "timeline"))]
mod timeline {
    use super::Slept;

    pub struct Timeline;

    impl Timeline {
        pub fn new() -> Self {
            Self
        }

        pub fn sleep(&mut self, wait: fn() -> Slept) {
            wait();
        }
    }
}
