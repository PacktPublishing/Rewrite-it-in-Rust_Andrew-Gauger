use super::*;
use iis2dlpc_rs::blocking::from_fs4_lp1_to_mg;

/// 1 g at ±4 g in low-power mode 1: 512 digits of 1.952 mg (12
/// bits), left-justified in the 16-bit register, as the chip sends
/// it.
const ONE_G_REGISTER: u16 = 512 << 4;

#[test]
fn one_g_reads_1000_mg() {
    let raw = OutX::from_bits(ONE_G_REGISTER).x();
    assert_eq!(raw, 2048); // the 14-bit field, not 512
    assert_eq!(to_mg(raw), 999);
}

#[test]
fn the_lp1_conversion_reads_four_times_too_much() {
    let raw = OutX::from_bits(ONE_G_REGISTER).x();
    assert_eq!(from_fs4_lp1_to_mg(raw) as i16, 3997);
}

#[test]
fn v1_and_the_driver_agree() {
    for reg in [0x0000u16, 0x2000, 0x7ff0, 0x8000, 0xe000, 0xfff0] {
        let v = reg as i16;
        let v1 = (((v >> 4) as i32 * 1952) / 1000) as i16;
        let st = to_mg(OutX::from_bits(reg).x());
        assert!((v1 - st).abs() <= 1, "{reg:#06x}: V1 {v1}, ST {st}");
    }
}

#[test]
fn wake_steps_as_v1() {
    assert_eq!(wake_step(0), 1);
    assert_eq!(wake_step(500), 8);
    assert_eq!(wake_step(2500), 40);
    assert_eq!(wake_step(9999), 63);
}

/// The chip's registers, as I2C sees them: a write is the register
/// then its bytes, a read continues from the register (IF_ADD_INC).
struct Chip([u8; 0x40]);

impl embedded_hal::i2c::ErrorType for Chip {
    type Error = core::convert::Infallible;
}

impl embedded_hal::i2c::I2c for Chip {
    fn transaction(
        &mut self,
        _addr: u8,
        ops: &mut [embedded_hal::i2c::Operation<'_>],
    ) -> Result<(), Self::Error> {
        use embedded_hal::i2c::Operation;
        let mut at = 0usize;
        for op in ops {
            match op {
                Operation::Write(b) => {
                    at = b[0] as usize;
                    for (i, v) in b[1..].iter().enumerate() {
                        self.0[at + i] = *v;
                    }
                }
                Operation::Read(b) => {
                    let n = b.len();
                    b.copy_from_slice(&self.0[at..at + n]);
                }
            }
        }
        Ok(())
    }
}

struct NoDelay;
impl DelayNs for NoDelay {
    fn delay_ns(&mut self, _: u32) {}
}

const CTRL6: usize = 0x25;
const FDS: u8 = 1 << 3;

#[test]
fn the_polled_build_clears_the_wake_builds_high_pass() {
    let mut chip = Chip([0; 0x40]);
    chip.0[0x0F] = WHO_AM_I;
    init(&mut chip, NoDelay, true, 500).unwrap();
    assert_eq!(chip.0[CTRL6] & FDS, FDS);
    // A reflash resets the MCU, not the chip.
    init(&mut chip, NoDelay, false, 500).unwrap();
    assert_eq!(chip.0[CTRL6] & FDS, 0);
}
