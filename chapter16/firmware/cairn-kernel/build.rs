//! Links V1's modules into the kernel. V1's own Makefile builds them
//! (`make lib`); Chapter 17 takes this apart.
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let here =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());

    // memory.x, for cortex-m-rt's link.x to INCLUDE.
    fs::copy(here.join("memory.x"), out.join("memory.x")).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    println!("cargo:rerun-if-changed=memory.x");

    // V1's modules, without main, startup, or the board. With the
    // timeline feature, built with their `tl_event` hook in.
    // REPORT_MS=600000 in the environment reads every 10 minutes;
    // ACCEL_MS sets the accelerometer poll (20 ms by default), and
    // ACCEL_WAKE=1 replaces the poll with the wake-up interrupt.
    let v1 = here.join("../../v1");
    let timeline = env::var_os("CARGO_FEATURE_TIMELINE").is_some();
    let mut make = Command::new("make");
    make.arg("-C").arg(&v1).arg("lib");
    let mut dir = String::from("l476rg");
    if timeline {
        make.arg("TIMELINE=1");
        dir += "-timeline";
    }
    let vars = [
        ("REPORT_MS", "report"),
        ("ACCEL_MS", "accel"),
        ("ACCEL_WAKE", "wake"),
    ];
    for (var, tag) in vars {
        println!("cargo:rerun-if-env-changed={var}");
        if let Ok(ms) = env::var(var) {
            make.arg(format!("{var}={ms}"));
            dir += &format!("-{tag}{ms}");
        }
    }
    // The kernel's sensor task wakes on INT1 instead of polling.
    println!("cargo:rustc-check-cfg=cfg(accel_wake)");
    if env::var_os("ACCEL_WAKE").is_some() {
        println!("cargo:rustc-cfg=accel_wake");
    }
    let made = make.status().expect("make");
    assert!(made.success(), "V1's `make lib` failed");
    let lib = v1.join("build").join(dir);
    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-lib=static=cairn_v1");
    println!("cargo:rerun-if-changed={}", v1.join("src").display());

    // newlib-nano, for the atof, strsep and strcpy V1 calls, and
    // nosys for the system calls newlib names, as V1 links them.
    let home = PathBuf::from(env::var_os("HOME").unwrap());
    let gcc = env::var_os("ARM_GNU_TOOLCHAIN")
        .map(PathBuf::from)
        .unwrap_or(home.join(".local/arm-gnu-toolchain"));
    let libc = gcc.join("arm-none-eabi/lib/thumb/v7e-m+fp/hard");
    println!("cargo:rustc-link-search=native={}", libc.display());
    println!("cargo:rustc-link-lib=static=c_nano");
    println!("cargo:rustc-link-lib=static=nosys");
}
