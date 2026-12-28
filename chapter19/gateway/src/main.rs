use cairn_gateway::*;
use serialport::SerialPort;
use std::io::{Read, Write};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{env, fs, process};

type Port = Box<dyn SerialPort>;

const USAGE: &str = "usage:
  cairn-gateway frames PORT [SECONDS]
  cairn-gateway capture PORT FILE [SECONDS]
  cairn-gateway ota PORT IMAGE.bin [--chaos d1] [--no-end]
      [--wait-frame]
  cairn-gateway end PORT
  cairn-gateway nmea-gen FILE [HOURS] [--chaos]
  cairn-gateway nmea PORT LOG [--from SECONDS]";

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

/// Flag 0x08: the SHT40 gave no reading, and its two fields are
/// zeros, not 0.00 °C and 0 %.
const NO_TEMP_RH: u8 = 0x08;

fn print_frame(f: &Frame) {
    let (temp, rh) = if f.flags & NO_TEMP_RH != 0 {
        ("--".to_string(), "--".to_string())
    } else {
        (
            format!("{:.2}", f.temp_cc as f64 / 100.0),
            format!("{:.2}", f.rh_cp as f64 / 100.0),
        )
    };
    println!(
        "frame seq={} t={}s temp={temp}C rh={rh}% shock={}mg \
         flags={:#04x} batt={}mV fix_age={} sats={}",
        f.seq,
        f.timestamp,
        f.shock_mg,
        f.flags,
        f.batt_mv,
        f.fix_age,
        f.sats
    );
}

fn print_report(r: &Report) {
    let at = match r.kind {
        KIND_PANIC => format!("panic at {}:{}", r.file, r.line),
        KIND_HARDFAULT => format!("HardFault at pc={:#010x}", r.pc),
        k => format!("kind {k}"),
    };
    println!(
        "report device={:#010x} {at} ({} in a row)",
        r.device_id, r.resets
    );
}

fn frames(path: &str, secs: f64) {
    let mut p = open(path);
    let mut buf = Vec::new();
    read_until(&mut p, &mut buf, secs, |_| false);
    println!("bytes: {}", buf.len());
    let found = find_messages(&buf);
    let mut readings = 0;
    for m in &found {
        match m {
            Message::Reading(f) => {
                print_frame(f);
                readings += 1;
            }
            Message::Report(r) => print_report(r),
        }
    }
    println!("valid frames: {readings}");
    if readings < found.len() {
        println!("panic reports: {}", found.len() - readings);
    }
}

/// Appends every valid frame to `file`, one line each, flushed as it
/// arrives. Runs for `secs`, or until killed. A port that goes away
/// (USB reset, cable) is reopened every 5 s, and the gap is logged.
fn capture(path: &str, file: &str, secs: Option<f64>) {
    let mut out = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .unwrap_or_else(|e| die(format!("{file}: {e}")));
    let end = secs.map(|s| Instant::now() + Duration::from_secs_f64(s));
    let done = || end.is_some_and(|e| Instant::now() >= e);
    let now = || {
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
    };
    let (mut count, mut chunk) = (0u64, [0u8; 256]);
    eprintln!("capture: {path} -> {file}");
    while !done() {
        let mut p = match serialport::new(path, 115_200)
            .timeout(Duration::from_millis(200))
            .open()
        {
            Ok(p) => p,
            Err(e) => {
                eprintln!("capture: {} {path}: {e}; retry in 5 s", now());
                std::thread::sleep(Duration::from_secs(5));
                continue;
            }
        };
        let mut buf = Vec::new();
        while !done() {
            match p.read(&mut chunk) {
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(e) => {
                    eprintln!("capture: {} {path}: {e}", now());
                    break;
                }
            }
            for f in take_frames(&mut buf) {
                let line = capture_line(now(), &f);
                writeln!(out, "{line}").unwrap_or_else(|e| die(e));
                out.flush().unwrap_or_else(|e| die(e));
                count += 1;
                if let Some(d) = decode_frame(&f) {
                    print!("{count}: ");
                    print_frame(&d);
                }
            }
        }
    }
    eprintln!("capture: {count} frames to {file}");
}

/// Writes a generated NMEA log, `hours` long, one burst a second.
fn nmea_gen(file: &str, hours: u64, chaos: bool) {
    let mut log = nmea::Log::new(chaos);
    let out = fs::File::create(file).unwrap_or_else(|e| die(e));
    let mut out = std::io::BufWriter::new(out);
    writeln!(out, "{}", log.header(hours)).unwrap_or_else(|e| die(e));
    let mut lines = 0u64;
    for t in 0..hours * 3600 {
        for l in log.second(t) {
            writeln!(out, "{l}").unwrap_or_else(|e| die(e));
            lines += 1;
        }
    }
    out.flush().unwrap_or_else(|e| die(e));
    eprintln!("nmea-gen: {lines} sentences, {hours} h, to {file}");
}

/// Replays a log out of the GPS stand-in at 9600 baud, each burst at
/// its own second from the start, CR LF after each sentence. Bursts
/// are timed from one start instant, so the replay does not drift. A
/// gap in the log (a silent receiver) is a gap on the wire.
fn nmea_replay(path: &str, file: &str, from: u64) {
    let text = fs::read_to_string(file).unwrap_or_else(|e| die(e));
    let bursts: Vec<_> = nmea::bursts(&text)
        .into_iter()
        .filter(|(t, _)| *t >= from)
        .collect();
    let mut p = serialport::new(path, 9_600)
        .timeout(Duration::from_millis(50))
        .open()
        .unwrap_or_else(|e| die(format!("{path}: {e}")));
    eprintln!("nmea: {} bursts from {file} to {path}", bursts.len());
    let start = Instant::now();
    for (i, (t, lines)) in bursts.iter().enumerate() {
        let due = start + Duration::from_secs(t - from);
        if let Some(wait) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
        for l in lines {
            p.write_all(l.as_bytes()).unwrap_or_else(|e| die(e));
            p.write_all(b"\r\n").unwrap_or_else(|e| die(e));
        }
        p.flush().unwrap_or_else(|e| die(e));
        if i % 600 == 0 {
            eprintln!("nmea: t={t}s {}", lines[0]);
        }
    }
    eprintln!("nmea: done");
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
        Some("capture") if a.len() >= 3 => {
            let secs = a.get(3).and_then(|s| s.parse().ok());
            capture(&a[1], &a[2], secs);
        }
        Some("ota") if a.len() >= 3 => {
            let d1 = a.windows(2).any(|w| w == ["--chaos", "d1"]);
            let finish = !a.iter().any(|s| s == "--no-end");
            let wait = a.iter().any(|s| s == "--wait-frame");
            ota(&a[1], &a[2], d1, finish, wait);
        }
        Some("end") if a.len() == 2 => end_and_wait(&mut open(&a[1])),
        Some("nmea-gen") if a.len() >= 2 => {
            let chaos = a.iter().any(|s| s == "--chaos");
            let hours = a.get(2).and_then(|s| s.parse().ok());
            nmea_gen(&a[1], hours.unwrap_or(24), chaos);
        }
        Some("nmea") if a.len() >= 3 => {
            let from = a
                .windows(2)
                .find(|w| w[0] == "--from")
                .and_then(|w| w[1].parse().ok());
            nmea_replay(&a[1], &a[2], from.unwrap_or(0));
        }
        _ => die(USAGE),
    }
}
