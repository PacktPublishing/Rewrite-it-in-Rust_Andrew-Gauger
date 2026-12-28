//! radio.c's buffer, ported as C wrote it: one task fills it, the
//! other reads it, and nothing stands between them.
#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

static mut RX_BUF: [u8; 64] = [0; 64];

#[embassy_executor::task]
async fn receive() {
    let mut i = 0;
    loop {
        RX_BUF[i % 64] = b'D';
        i += 1;
        Timer::after_millis(1).await;
    }
}

#[embassy_executor::task]
async fn handle() {
    loop {
        defmt::info!("first byte {=u8}", RX_BUF[0]);
        Timer::after_millis(10).await;
    }
}

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let _p = embassy_stm32::init(Default::default());
    spawner.spawn(receive().unwrap());
    spawner.spawn(handle().unwrap());
}
