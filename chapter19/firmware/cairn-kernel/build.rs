//! The kernel's linker script. V1's modules come from cairn-v1-sys,
//! which builds them with V1's own Makefile (`make lib`).
use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let here =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());

    // memory.x, for cortex-m-rt's link.x to INCLUDE.
    fs::copy(here.join("memory.x"), out.join("memory.x")).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    println!("cargo:rerun-if-changed=memory.x");

    // The kernel's sensor task wakes on INT1 instead of polling.
    println!("cargo:rerun-if-env-changed=ACCEL_WAKE");
    println!("cargo:rerun-if-env-changed=CHECKIN_MS");
    println!("cargo:rustc-check-cfg=cfg(accel_wake)");
    if env::var_os("ACCEL_WAKE").is_some() {
        println!("cargo:rustc-cfg=accel_wake");
    }
}
