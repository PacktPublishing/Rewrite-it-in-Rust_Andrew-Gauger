// V1's C, as bindgen reads it from V1's own source files. Written
// by build.rs: do not edit. After V1 changes, build with
// CAIRN_V1_BINDGEN=bless and commit the diff.

// radio.c
unsafe extern "C" {
    pub fn radio_poll();
}
#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct reading_t {
    pub timestamp: u32,
    pub temp_cc: i16,
    pub rh_cp: u16,
    pub peak_mg: u16,
    pub flags: u8,
    pub batt_20mv: u8,
    pub lat_e7: i32,
    pub lon_e7: i32,
    pub fix_age_min: u8,
    pub sats: u8,
}
#[allow(clippy::unnecessary_operation, clippy::identity_op)]
const _: () = {
    ["Size of reading_t"][::core::mem::size_of::<reading_t>() - 24usize];
    ["Alignment of reading_t"][::core::mem::align_of::<reading_t>() - 4usize];
    [
        "Offset of field: reading_t::timestamp",
    ][::core::mem::offset_of!(reading_t, timestamp) - 0usize];
    [
        "Offset of field: reading_t::temp_cc",
    ][::core::mem::offset_of!(reading_t, temp_cc) - 4usize];
    [
        "Offset of field: reading_t::rh_cp",
    ][::core::mem::offset_of!(reading_t, rh_cp) - 6usize];
    [
        "Offset of field: reading_t::peak_mg",
    ][::core::mem::offset_of!(reading_t, peak_mg) - 8usize];
    [
        "Offset of field: reading_t::flags",
    ][::core::mem::offset_of!(reading_t, flags) - 10usize];
    [
        "Offset of field: reading_t::batt_20mv",
    ][::core::mem::offset_of!(reading_t, batt_20mv) - 11usize];
    [
        "Offset of field: reading_t::lat_e7",
    ][::core::mem::offset_of!(reading_t, lat_e7) - 12usize];
    [
        "Offset of field: reading_t::lon_e7",
    ][::core::mem::offset_of!(reading_t, lon_e7) - 16usize];
    [
        "Offset of field: reading_t::fix_age_min",
    ][::core::mem::offset_of!(reading_t, fix_age_min) - 20usize];
    [
        "Offset of field: reading_t::sats",
    ][::core::mem::offset_of!(reading_t, sats) - 21usize];
};
unsafe extern "C" {
    pub static mut rx_buf: [u8; 64usize];
}
unsafe extern "C" {
    pub fn USART2_IRQHandler();
}

// power.c
unsafe extern "C" {
    pub fn power_init();
}
unsafe extern "C" {
    pub fn power_poll();
}
unsafe extern "C" {
    pub fn power_battery_20mv() -> u8;
}
unsafe extern "C" {
    pub fn power_battery_low() -> ::core::ffi::c_int;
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
