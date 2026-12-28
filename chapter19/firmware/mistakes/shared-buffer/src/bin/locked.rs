//! The fix: the buffer behind a mutex, with a capacity it enforces.
//! Each access is a critical section, so neither task sees the other
//! halfway through, and the 65th byte is refused, not written.
#![no_std]
#![no_main]

use core::cell::RefCell;

use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::blocking_mutex::Mutex;
use embassy_time::Timer;
use heapless::Vec;
use {defmt_rtt as _, panic_probe as _};

static RX_BUF: Mutex<CriticalSectionRawMutex, RefCell<Vec<u8, 64>>> =
    Mutex::new(RefCell::new(Vec::new()));

#[embassy_executor::task]
async fn receive() {
    let msg = [b'D'; 73]; // Chapter 16's message
    for (n, &byte) in msg.iter().enumerate() {
        let pushed = RX_BUF.lock(|b| b.borrow_mut().push(byte));
        if pushed.is_err() {
            let n = n + 1;
            defmt::warn!("byte {=usize} refused: rx_buf is full", n);
            return;
        }
    }
}

#[embassy_executor::task]
async fn handle() {
    Timer::after_millis(10).await;
    let len = RX_BUF.lock(|b| b.borrow().len());
    defmt::info!("rx_buf holds {=usize} of 64 bytes", len);
}

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let _p = embassy_stm32::init(Default::default());
    spawner.spawn(receive().unwrap());
    spawner.spawn(handle().unwrap());
}
