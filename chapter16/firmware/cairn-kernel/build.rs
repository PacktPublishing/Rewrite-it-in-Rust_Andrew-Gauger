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

    // V1's modules, without main, startup, or the board.
    let v1 = here.join("../../v1");
    let made = Command::new("make")
        .arg("-C")
        .arg(&v1)
        .arg("lib")
        .status()
        .expect("make");
    assert!(made.success(), "V1's `make lib` failed");
    let lib = v1.join("build/l476rg");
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
