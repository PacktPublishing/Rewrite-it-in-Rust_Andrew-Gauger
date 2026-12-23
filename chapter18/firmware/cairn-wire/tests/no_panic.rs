//! Built with `--features no-panic` in release, for the host: if any
//! panic path is left in `Frame::decode` or `Frame::from_bytes`, this
//! test does not link. Run for the firmware target, it would link
//! anyway (see the feature's note in Cargo.toml).

use cairn_wire::{Error, Frame, FRAME_LEN};
use std::hint::black_box;

#[test]
fn decode_links_without_a_panic_path() {
    let b = [0u8; FRAME_LEN];
    assert_eq!(Frame::decode(black_box(&b)), Err(Error::Magic(0)));
}

#[test]
fn from_bytes_refuses_a_short_frame() {
    let b = [0xCAu8; 31];
    assert_eq!(Frame::from_bytes(black_box(&b)), Err(Error::Len(31)));
}
