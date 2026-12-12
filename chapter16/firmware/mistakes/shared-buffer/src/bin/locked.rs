//! The fix: the buffer behind a mutex. Each access is a critical
//! section, so neither task sees the other halfway through.
#![no_std]
#![no_main]

use core::cell::RefCell;

use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::blocking_mutex::Mutex;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

static RX_BUF: Mutex<CriticalSectionRawMutex, RefCell<[u8; 64]>> =
    Mutex::new(RefCell::new([0; 64]));

#[embassy_executor::task]
async fn receive() {
    let mut i = 0;
    loop {
        RX_BUF.lock(|b| b.borrow_mut()[i % 64] = b'D');
        i += 1;
        Timer::after_millis(1).await;
    }
}

#[embassy_executor::task]
async fn handle() {
    loop {
        let first = RX_BUF.lock(|b| b.borrow()[0]);
        defmt::info!("first byte {=u8}", first);
        Timer::after_millis(10).await;
    }
}

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let _p = embassy_stm32::init(Default::default());
    spawner.spawn(receive().unwrap());
    spawner.spawn(handle().unwrap());
}
