//! V1's C, as the kernel calls it. Written by hand here; Chapter 17
//! generates these with bindgen.

/// `ota.c`'s state: where the next chunk goes, how much has come.
#[repr(C)]
pub struct OtaState {
    pub write_addr: u32,
    pub received: u32,
    pub active: u32,
}

extern "C" {
    pub fn app_init();
    pub fn sensor_poll();
    pub fn radio_poll();
    pub fn power_poll();

    pub fn USART2_IRQHandler();
    pub fn UART4_IRQHandler();
    pub fn EXTI9_5_IRQHandler();

    pub static rx_buf: [u8; 64];
    pub static ota_state: OtaState;
}
