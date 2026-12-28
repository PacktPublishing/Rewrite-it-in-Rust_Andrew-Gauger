//! Builds V1's modules with V1's own Makefile and links them. Then
//! has bindgen read the declarations the kernel uses from V1's own
//! source files, and fails the build if `src/bindings.rs` no longer
//! says the same thing.
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What the kernel uses, and the V1 file that defines it. Read from
/// the `.c` files, not the headers: `ota_state_t` and `rx_buf` are
/// in no header, and the startup file names the interrupt handlers.
const USES: &[(&str, &[&str])] = &[
    (
        "radio.c",
        &["radio_poll", "USART2_IRQHandler", "rx_buf", "reading_t"],
    ),
    (
        "power.c",
        &[
            "power_init",
            "power_poll",
            "power_battery_20mv",
            "power_battery_low",
        ],
    ),
    ("ota.c", &["ota_state"]),
    ("frame.c", &["DEVICE_ID"]),
];

/// V1's modules that Rust now provides. Each one's object is deleted
/// from a copy of V1's archive, and the kernel links the copy: V1's
/// Makefile, and the archive it builds, never change.
const PORTED: &[&str] = &[
    "sample", "nmea", "sht40", "iis2dlpc", "frame", "ringlog", "app",
];

const HEADER: &str = "\
// V1's C, as bindgen reads it from V1's own source files. Written
// by build.rs: do not edit. After V1 changes, build with
// CAIRN_V1_BINDGEN=bless and commit the diff.
";

fn main() {
    let here =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let v1 = here.join("../../v1");
    link_v1(&v1);
    check_bindings(&here, &v1);
}

/// `make lib`: V1's modules, without main, startup, or the board.
/// With the timeline feature, built with their `tl_event` hook in.
/// REPORT_MS=600000 in the environment reads every 10 minutes;
/// ACCEL_MS sets the accelerometer poll (20 ms by default), and
/// ACCEL_WAKE=1 replaces the poll with the wake-up interrupt.
fn link_v1(v1: &Path) {
    let timeline = env::var_os("CARGO_FEATURE_TIMELINE").is_some();
    let mut make = Command::new("make");
    make.arg("-C").arg(v1).arg("lib");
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
    let made = make.status().expect("make");
    assert!(made.success(), "V1's `make lib` failed");

    // `-bundle` links the archive itself, not a copy inside this
    // crate's rlib, so memory.x can name its members by file:
    // `*libcairn_v1.a:radio.o`. The copy keeps the name.
    let lib = without_ported(&v1.join("build").join(dir));
    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-lib=static:-bundle=cairn_v1");
    for path in ["src", "boards", "Makefile"] {
        let p = v1.join(path);
        println!("cargo:rerun-if-changed={}", p.display());
    }

    // newlib-nano, for the atof, strsep and strcpy V1 calls, and
    // nosys for the system calls newlib names, as V1 links them.
    let libc =
        toolchain().join("arm-none-eabi/lib/thumb/v7e-m+fp/hard");
    println!("cargo:rustc-link-search=native={}", libc.display());
    println!("cargo:rustc-link-lib=static:-bundle=c_nano");
    println!("cargo:rustc-link-lib=static:-bundle=nosys");
}

/// Copies `libcairn_v1.a` into OUT_DIR and deletes the PORTED
/// modules' objects from the copy. Returns the copy's folder.
fn without_ported(built: &Path) -> PathBuf {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let copy = out.join("libcairn_v1.a");
    fs::copy(built.join("libcairn_v1.a"), &copy).expect("copy");
    if !PORTED.is_empty() {
        let ar_path = toolchain().join("bin/arm-none-eabi-ar");
        let mut ar = Command::new(ar_path);
        ar.arg("d").arg(&copy);
        for module in PORTED {
            ar.arg(format!("{module}.o"));
        }
        let deleted = ar.status().expect("arm-none-eabi-ar");
        assert!(deleted.success(), "ar d on the copy failed");
    }
    out
}

/// The Arm GNU toolchain V1's Makefile uses.
fn toolchain() -> PathBuf {
    let home = PathBuf::from(env::var_os("HOME").unwrap());
    env::var_os("ARM_GNU_TOOLCHAIN")
        .map(PathBuf::from)
        .unwrap_or(home.join(".local/arm-gnu-toolchain"))
}

/// The flags `make clang-check` parses V1 with, from V1's Makefile.
fn cflags(here: &Path, v1: &Path) -> Vec<String> {
    let out = Command::new("make")
        .arg("-s")
        .arg("-C")
        .arg(v1)
        .args(["-f", "Makefile", "-f"])
        .arg(here.join("print-cflags.mk"))
        .arg("print-cflags")
        .output()
        .expect("make print-cflags");
    assert!(out.status.success(), "make print-cflags failed");
    let mut flags = vec!["--target=arm-none-eabi".to_string()];
    for flag in String::from_utf8(out.stdout).unwrap().split_whitespace()
    {
        // V1's include paths are relative to V1's folder.
        match flag.strip_prefix("-I") {
            Some(dir) => flags.push(format!("-I{}", v1.join(dir).display())),
            None => flags.push(flag.to_string()),
        }
    }
    flags
}

fn check_bindings(here: &Path, v1: &Path) {
    let flags = cflags(here, v1);
    let mut fresh = String::from(HEADER);
    for (file, items) in USES {
        let src = v1.join("src").join(file);
        let mut builder = bindgen::Builder::default()
            .header(src.to_str().unwrap())
            .clang_args(&flags)
            .use_core()
            .disable_header_comment()
            .formatter(bindgen::Formatter::Prettyplease)
            .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()));
        for item in *items {
            builder = builder.allowlist_item(item);
        }
        let bindings = builder
            .generate()
            .unwrap_or_else(|e| panic!("bindgen on {file}: {e}"));
        fresh += &format!("\n// {file}\n{bindings}");
    }

    let path = here.join("src/bindings.rs");
    println!("cargo:rerun-if-changed={}", path.display());
    println!("cargo:rerun-if-env-changed=CAIRN_V1_BINDGEN");
    let committed = fs::read_to_string(&path).unwrap_or_default();
    if fresh == committed {
        return;
    }
    if env::var("CAIRN_V1_BINDGEN").as_deref() == Ok("bless") {
        fs::write(&path, &fresh).unwrap();
        println!("cargo:warning=wrote src/bindings.rs from V1");
        return;
    }
    let line = fresh
        .lines()
        .zip(committed.lines())
        .position(|(a, b)| a != b)
        .unwrap_or(fresh.lines().count().min(committed.lines().count()))
        + 1;
    panic!(
        "src/bindings.rs no longer matches V1's C, from line {line}. \
         Build with CAIRN_V1_BINDGEN=bless, read the diff, and \
         commit it with the C change."
    );
}
