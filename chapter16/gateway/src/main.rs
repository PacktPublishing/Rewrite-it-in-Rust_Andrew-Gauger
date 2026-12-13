use cairn_gateway::*;
use serialport::SerialPort;
use std::io::{Read, Write};
use std::time::{Duration, Instant};
use std::{env, fs, process};

type Port = Box<dyn SerialPort>;

const USAGE: &str = "usage:
  cairn-gateway frames PORT [SECONDS]
  cairn-gateway ota PORT IMAGE.bin [--chaos d1] [--no-end]
      [--wait-frame]
  cairn-gateway end PORT";

fn die(msg: impl std::fmt::Display) -> ! {
    eprintln!("cairn-gateway: {msg}");
    process::exit(1)
}

fn open(path: &str) -> Port {
    serialport::new(path, 115_200)
        .timeout(Duration::from_millis(50))
        .open()
        .unwrap_or_else(|e| die(format!("{path}: {e}")))
}

/// Reads until `pred` holds for the buffer or the time is up.
fn read_until(
    p: &mut Port,
    buf: &mut Vec<u8>,
    secs: f64,
    pred: impl Fn(&[u8]) -> bool,
) -> bool {
    let end = Instant::now() + Duration::from_secs_f64(secs);
    let mut chunk = [0u8; 256];
    while Instant::now() < end {
        if let Ok(n) = p.read(&mut chunk) {
            buf.extend_from_slice(&chunk[..n]);
        }
        if pred(buf) {
            return true;
        }
    }
    false
}

fn has_ok(b: &[u8]) -> bool {
    b.windows(4).any(|w| w == b"OK\r\n")
}

fn print_frame(f: &Frame) {
    println!(
        "frame seq={} t={}s temp={:.2}C rh={:.2}% shock={}mg \
         flags={:#04x} batt={}mV fix_age={} sats={}",
        f.seq,
        f.timestamp,
        f.temp_cc as f64 / 100.0,
        f.rh_cp as f64 / 100.0,
        f.shock_mg,
        f.flags,
        f.batt_mv,
        f.fix_age,
        f.sats
    );
}

fn frames(path: &str, secs: f64) {
    let mut p = open(path);
    let mut buf = Vec::new();
    read_until(&mut p, &mut buf, secs, |_| false);
    println!("bytes: {}", buf.len());
    let found = find_frames(&buf);
    found.iter().for_each(print_frame);
    println!("valid frames: {}", found.len());
}

/// Sends one message and waits for the radio's "OK".
fn send(p: &mut Port, what: &str, msg: &[u8], wait_s: f64) {
    p.write_all(&ipd(msg)).unwrap_or_else(|e| die(e));
    let mut buf = Vec::new();
    if !read_until(p, &mut buf, wait_s, has_ok) {
        die(format!("no OK after {what}"));
    }
}

fn wait_for_frame(p: &mut Port, secs: f64) {
    let mut buf = Vec::new();
    let got =
        read_until(p, &mut buf, secs, |b| !find_frames(b).is_empty());
    match find_frames(&buf).first() {
        Some(f) if got => {
            print!("the device is back: ");
            print_frame(f);
        }
        _ => println!("no frame in {secs} s: the device is silent"),
    }
}

fn ota(path: &str, image: &str, d1: bool, finish: bool, wait: bool) {
    let image = fs::read(image).unwrap_or_else(|e| die(e));
    let mut p = open(path);
    if wait {
        // A device in Stop 2 hears USART2 only in the window after
        // it sends: begin right after a frame, as a modem's downlink
        // would.
        let mut buf = Vec::new();
        if !read_until(&mut p, &mut buf, 30.0, |b| {
            !find_frames(b).is_empty()
        }) {
            die("no frame in 30 s to answer");
        }
        println!("a frame: sending in its window");
    }
    let bogus = STAGING_BASE + 0x4000;
    let chunks = if d1 {
        println!("chaos d1: the first message is 73 bytes");
        println!("write_addr will point at {bogus:#010x}");
        d1_chunks(&image, bogus)
    } else {
        clean_chunks(&image)
    };
    println!(
        "image {} bytes, {} messages",
        image.len(),
        chunks.len()
    );
    send(&mut p, "begin", &begin(), 15.0);
    println!("begin: staging erased");
    for (i, c) in chunks.iter().enumerate() {
        send(&mut p, &format!("chunk {i}"), c, 5.0);
    }
    println!("all {} chunks acknowledged", chunks.len());
    if finish {
        end_and_wait(&mut p);
    } else {
        println!("not sent: end (run `end` to apply the image)");
    }
}

/// V1 never answers `E`: it copies the image and resets.
fn end_and_wait(p: &mut Port) {
    p.write_all(&ipd(&end())).unwrap_or_else(|e| die(e));
    p.flush().unwrap_or_else(|e| die(e));
    println!("end: sent, the device is copying and resetting");
    wait_for_frame(p, 40.0);
}

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("frames") if a.len() >= 2 => {
            let secs = a.get(2).and_then(|s| s.parse().ok());
            frames(&a[1], secs.unwrap_or(25.0));
        }
        Some("ota") if a.len() >= 3 => {
            let d1 = a.windows(2).any(|w| w == ["--chaos", "d1"]);
            let finish = !a.iter().any(|s| s == "--no-end");
            let wait = a.iter().any(|s| s == "--wait-frame");
            ota(&a[1], &a[2], d1, finish, wait);
        }
        Some("end") if a.len() == 2 => end_and_wait(&mut open(&a[1])),
        _ => die(USAGE),
    }
}
