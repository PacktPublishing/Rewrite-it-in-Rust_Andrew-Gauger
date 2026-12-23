//! The same buffer behind a RefCell, which checks borrows at run
//! time, but only within one thread of execution.
#![no_std]
#![no_main]

use core::cell::RefCell;

use embassy_executor::Spawner;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};

static RX_BUF: RefCell<[u8; 64]> = RefCell::new([0; 64]);

#[embassy_executor::task]
async fn receive() {
    let mut i = 0;
    loop {
        RX_BUF.borrow_mut()[i % 64] = b'D';
        i += 1;
        Timer::after_millis(1).await;
    }
}

#[embassy_executor::task]
async fn handle() {
    loop {
        let first = RX_BUF.borrow()[0];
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
