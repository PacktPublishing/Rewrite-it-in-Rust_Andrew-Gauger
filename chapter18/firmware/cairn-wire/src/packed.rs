//! V1's `wire_frame_t`, as `frame.c` declares it: a packed C struct
//! the frame is copied out of with `memcpy`. Here to check
//! [`Frame`](crate::Frame) against, field by field. Not used to
//! encode: a field of a packed struct cannot be borrowed.

use core::mem::{offset_of, size_of};

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct Packed {
    pub magic: u8,
    pub version: u8,
    pub device_id: u32,
    pub sequence: u16,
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
    pub crc: u16,
}

// The layout MISSION's table gives, checked when this compiles.
const _: () = {
    assert!(size_of::<Packed>() == crate::FRAME_LEN);
    assert!(offset_of!(Packed, device_id) == 2);
    assert!(offset_of!(Packed, timestamp) == 8);
    assert!(offset_of!(Packed, lat_e7) == 20);
    assert!(offset_of!(Packed, crc) == 30);
};
