//! The IIS2DLPC through ST's driver (`iis2dlpc-rs`, blocking), set
//! up as V1's `iis2dlpc.c` set it: 50 Hz, low-power mode 1, ±4 g,
//! and the wake-up interrupt on INT1. V1's `ACCEL_WAKE` build also
//! puts the outputs on the high-pass path, so a reading is change
//! from rest, and the caller ratchets the threshold.
#![no_std]

use embedded_hal::delay::DelayNs;
use embedded_hal::i2c::I2c;
use iis2dlpc_rs::blocking::prelude::*;
use iis2dlpc_rs::blocking::{
    Error, I2CAddress, Iis2dlpc, from_fs4_to_mg,
};

/// SA0 is tied to GND on the bench.
const ADDRESS: I2CAddress = I2CAddress::I2cAddL;

/// What `WHO_AM_I` reads on an IIS2DLPC (DS12249).
pub const WHO_AM_I: u8 = 0x44;

/// Why a call failed: the bus, or a chip that is not an IIS2DLPC.
#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    Bus,
    NotIis2dlpc(u8),
}

fn fault<E>(e: Error<E>) -> Fault {
    match e {
        Error::WhoAmIError(id) => Fault::NotIis2dlpc(id),
        _ => Fault::Bus,
    }
}

/// Checks `WHO_AM_I`, sets the chip up, and arms the wake-up at
/// `wake_mg`. `high_pass` puts the outputs on the high-pass path.
pub fn init<I: I2c, D: DelayNs>(
    i2c: I,
    delay: D,
    high_pass: bool,
    wake_mg: u16,
) -> Result<(), Fault> {
    let mut s = Iis2dlpc::new_i2c(i2c, ADDRESS, delay);
    let id = s.device_id_get().map_err(fault)?;
    if id != WHO_AM_I {
        return Err(Fault::NotIis2dlpc(id));
    }
    s.block_data_update_set(1).map_err(fault)?;
    s.auto_increment_set(1).map_err(fault)?;
    s.full_scale_set(Fs::_4g).map_err(fault)?;
    // Set both ways: the chip keeps its registers across the MCU's
    // reset, and the driver's setters change only their own bits.
    let path = if high_pass {
        Fds::HighPassOnOut
    } else {
        Fds::LpfOnOut
    };
    s.filter_path_set(path).map_err(fault)?;
    s.power_mode_set(Mode::ContLowPwr1).map_err(fault)?;
    s.data_rate_set(Odr::_50hz).map_err(fault)?;
    s.wkup_threshold_set(wake_step(wake_mg)).map_err(fault)?;
    let mut int1 = Ctrl4Int1PadCtrl::new();
    int1.set_int1_wu(1);
    // Also sets CTRL7's INTERRUPTS_ENABLE, as V1 wrote by hand.
    s.pin_int1_route_set(&int1).map_err(fault)
}

/// Moves the wake-up threshold to `mg`.
pub fn wake_at<I: I2c, D: DelayNs>(
    i2c: I,
    delay: D,
    mg: u16,
) -> Result<(), Fault> {
    let mut s = Iis2dlpc::new_i2c(i2c, ADDRESS, delay);
    s.wkup_threshold_set(wake_step(mg)).map_err(fault)
}

/// One reading, in mg per axis.
pub fn read_mg<I: I2c, D: DelayNs>(
    i2c: I,
    delay: D,
) -> Result<[i16; 3], Fault> {
    let mut s = Iis2dlpc::new_i2c(i2c, ADDRESS, delay);
    let raw = s.acceleration_raw_get().map_err(fault)?;
    Ok(raw.map(to_mg))
}

/// The driver's raw value is the 14-bit field (`OutX::x`), shifted
/// down 2. In low-power mode 1 its two low bits are zero, but it is
/// still in 14-bit digits, so the scale is `from_fs4_to_mg`'s 0.488
/// mg, not `from_fs4_lp1_to_mg`'s 1.952, which wants 12-bit digits.
pub fn to_mg(raw: i16) -> i16 {
    from_fs4_to_mg(raw) as i16
}

/// WK_THS is 1/64 of full scale: 62.5 mg at ±4 g, 1 to 63. Rounded
/// down, as V1's `iis2dlpc_wake_at`.
pub fn wake_step(mg: u16) -> u8 {
    (u32::from(mg) * 64 / 4000).clamp(1, 63) as u8
}

#[cfg(test)]
mod tests;
