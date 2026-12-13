//! First check for the Part III bench: proves the wiring.
//!
//! I2C1 on PB8 (SCL, D15) and PB9 (SDA, D14) at 100 kHz:
//! - IIS2DLPC: WHO_AM_I (0x0F) should read 0x44, at 0x18 (SA0 low).
//! - SHT40: serial number (0x89), both CRCs checked, at 0x44/0x45/0x46,
//!   then one temperature and humidity reading (0xFD).

#![no_std]
#![no_main]

use defmt::{error, info, warn};
use embassy_executor::Spawner;
use embassy_stm32::i2c::{self, I2c};
use embassy_stm32::mode::Blocking;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

const WHO_AM_I: u8 = 0x0F;

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_stm32::init(Default::default());
    let mut i2c = I2c::new_blocking(p.I2C1, p.PB8, p.PB9, i2c::Config::default());

    info!("bench probe: I2C1 on PB8/PB9");

    accelerometer(&mut i2c);
    let sht = sht40_serial(&mut i2c).await;
    if let Some(addr) = sht {
        sht40_measure(&mut i2c, addr).await;
    }

    info!("done");
    loop {
        Timer::after_secs(1).await;
    }
}

fn accelerometer(i2c: &mut I2c<'_, Blocking, i2c::Master>) {
    for addr in [0x18u8, 0x19] {
        let mut id = [0u8];
        match i2c.blocking_write_read(addr, &[WHO_AM_I], &mut id) {
            Ok(()) if id[0] == 0x44 => {
                info!("IIS2DLPC at {=u8:#04x}: WHO_AM_I = {=u8:#04x} OK", addr, id[0]);
                if addr == 0x19 {
                    warn!("address is 0x19: SA0 (pin 22) is not at GND");
                }
                return;
            }
            Ok(()) => warn!("{=u8:#04x} answered WHO_AM_I = {=u8:#04x}, expected 0x44", addr, id[0]),
            Err(e) => info!("IIS2DLPC not at {=u8:#04x}: {}", addr, e),
        }
    }
    error!("IIS2DLPC: no answer. Check pull-ups, CS (19) high, SDA/SCL not swapped");
}

async fn sht40_serial(i2c: &mut I2c<'_, Blocking, i2c::Master>) -> Option<u8> {
    for addr in [0x44u8, 0x45, 0x46] {
        if let Err(e) = i2c.blocking_write(addr, &[0x89]) {
            info!("SHT40 not at {=u8:#04x}: {}", addr, e);
            continue;
        }
        Timer::after_millis(2).await;
        let mut buf = [0u8; 6];
        if let Err(e) = i2c.blocking_read(addr, &mut buf) {
            warn!("SHT40 at {=u8:#04x} took the command but the read failed: {}", addr, e);
            continue;
        }
        let ok = crc8(&buf[0..2]) == buf[2] && crc8(&buf[3..5]) == buf[5];
        let serial = u32::from_be_bytes([buf[0], buf[1], buf[3], buf[4]]);
        if ok {
            info!("SHT40 at {=u8:#04x}: serial {=u32:#010x}, CRCs OK", addr, serial);
            return Some(addr);
        }
        error!("SHT40 at {=u8:#04x}: CRC mismatch, raw {=[u8]:#04x}", addr, buf);
    }
    error!("SHT40: no answer at 0x44, 0x45, or 0x46. Check its VCC, GND, SDA, SCL labels");
    None
}

async fn sht40_measure(i2c: &mut I2c<'_, Blocking, i2c::Master>, addr: u8) {
    if i2c.blocking_write(addr, &[0xFD]).is_err() {
        error!("SHT40 measurement command failed");
        return;
    }
    Timer::after_millis(10).await; // datasheet: 8.3 ms max, high repeatability
    let mut buf = [0u8; 6];
    if i2c.blocking_read(addr, &mut buf).is_err()
        || crc8(&buf[0..2]) != buf[2]
        || crc8(&buf[3..5]) != buf[5]
    {
        error!("SHT40 measurement read failed or CRC mismatch");
        return;
    }
    let t_raw = u16::from_be_bytes([buf[0], buf[1]]) as f32;
    let rh_raw = u16::from_be_bytes([buf[3], buf[4]]) as f32;
    let t = -45.0 + 175.0 * t_raw / 65535.0;
    let rh = (-6.0 + 125.0 * rh_raw / 65535.0).clamp(0.0, 100.0);
    info!("SHT40: {=f32} °C, {=f32} %RH", t, rh);
}

/// CRC-8, polynomial 0x31, init 0xFF (SHT4x datasheet).
fn crc8(data: &[u8]) -> u8 {
    let mut crc = 0xFFu8;
    for &b in data {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 { (crc << 1) ^ 0x31 } else { crc << 1 };
        }
    }
    crc
}
