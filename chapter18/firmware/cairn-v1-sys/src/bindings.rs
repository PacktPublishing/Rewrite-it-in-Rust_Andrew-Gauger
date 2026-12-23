// V1's C, as bindgen reads it from V1's own source files. Written
// by build.rs: do not edit. After V1 changes, build with
// CAIRN_V1_BINDGEN=bless and commit the diff.

// app.c
unsafe extern "C" {
    pub fn app_init();
}
unsafe extern "C" {
    pub fn sensor_poll();
}

// radio.c
unsafe extern "C" {
    pub fn radio_poll();
}
unsafe extern "C" {
    pub static mut rx_buf: [u8; 64usize];
}
unsafe extern "C" {
    pub fn USART2_IRQHandler();
}

// power.c
unsafe extern "C" {
    pub fn power_poll();
}

// nmea.c
unsafe extern "C" {
    pub fn UART4_IRQHandler();
}

// sample.c
unsafe extern "C" {
    pub fn EXTI9_5_IRQHandler();
}

// ota.c
#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct ota_state_t {
    pub write_addr: u32,
    pub received: u32,
    pub active: u32,
}
#[allow(clippy::unnecessary_operation, clippy::identity_op)]
const _: () = {
    ["Size of ota_state_t"][::core::mem::size_of::<ota_state_t>() - 12usize];
    ["Alignment of ota_state_t"][::core::mem::align_of::<ota_state_t>() - 4usize];
    [
        "Offset of field: ota_state_t::write_addr",
    ][::core::mem::offset_of!(ota_state_t, write_addr) - 0usize];
    [
        "Offset of field: ota_state_t::received",
    ][::core::mem::offset_of!(ota_state_t, received) - 4usize];
    [
        "Offset of field: ota_state_t::active",
    ][::core::mem::offset_of!(ota_state_t, active) - 8usize];
};
unsafe extern "C" {
    pub static mut ota_state: ota_state_t;
}

// frame.c
pub const DEVICE_ID: u32 = 12849665;
