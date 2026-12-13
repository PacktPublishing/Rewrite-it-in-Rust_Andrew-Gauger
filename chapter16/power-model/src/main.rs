use power_model::{
    average, integrate, last_time, parse_currents, parse_timeline,
    starting_at,
};
use std::{env, fs, process};

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    if a.len() < 3 {
        eprintln!("usage: power-model CURRENTS.csv TIMELINE.txt");
        eprintln!(
            "       CYCLE_SECONDS [--from MS] [--extra NAME=UA]..."
        );
        process::exit(2);
    }
    let read = |p: &str| {
        fs::read_to_string(p).unwrap_or_else(|e| {
            eprintln!("{p}: {e}");
            process::exit(1)
        })
    };
    let cur = parse_currents(&read(&a[0])).unwrap_or_else(die);
    let text = read(&a[1]);
    let mut tl = parse_timeline(&text);
    let cycle: f64 = a[2].parse().unwrap_or_else(|_| die("cycle"));
    let mut extra = 0.0;
    let mut from = None;
    let mut i = 3;
    while i + 1 < a.len() {
        match a[i].as_str() {
            "--extra" => {
                let ua: Option<f64> = a[i + 1]
                    .split('=')
                    .nth(1)
                    .and_then(|v| v.parse().ok());
                extra += ua.unwrap_or_else(|| die("--extra NAME=UA"));
            }
            "--from" => {
                let ms: f64 = a[i + 1]
                    .parse()
                    .unwrap_or_else(|_| die("--from MS"));
                from = Some(ms);
            }
            o => die(format!("unknown option {o}")),
        }
        i += 2;
    }
    if let Some(ms) = from {
        tl = starting_at(&tl, ms);
    }
    let r = integrate(&tl, cycle).unwrap_or_else(die);
    let rep = average(&cur, &r, extra).unwrap_or_else(die);

    println!("power-model: MODELED, not measured");
    match from {
        Some(ms) => println!(
            "timeline {}, window {cycle} s from t={ms}",
            a[1]
        ),
        None => println!("timeline {}, window {cycle} s", a[1]),
    }
    println!();
    println!(
        "{:<12}{:>10}{:>8}  {}",
        "state", "time s", "share", "uA"
    );
    for (name, s) in &r.secs {
        let row = &cur.state[name];
        let flag = match row.status.as_str() {
            "sourced" => "",
            "calculated" => " (calculated)",
            _ => " (UNCONFIRMED)",
        };
        println!(
            "{name:<12}{s:>10.3}{:>7.2}%  {}{flag}",
            100.0 * s / cycle,
            row.value
        );
    }
    for (name, n) in &r.counts {
        println!("event {name}: {n}");
    }
    println!();
    println!(
        "MCU average (what JP6 would read): {:.2} uA",
        rep.mcu_ua
    );
    println!(
        "Board average, production board:   {:.2} uA",
        rep.board_ua
    );
    let start = from.or(tl.first().map(|x| x.0)).unwrap_or(0.0);
    let short =
        start + cycle * 1000.0 - last_time(&text).unwrap_or(0.0);
    if short > 1000.0 {
        println!(
            "Warning: the capture ends {:.0} s before the window;",
            short / 1000.0
        );
        println!("its last state is assumed for the rest.");
    }
    if extra != 0.0 {
        println!("(includes {extra} uA from --extra)");
    }
    let unconfirmed =
        r.secs.keys().any(|k| cur.state[k].status == "unconfirmed");
    if unconfirmed {
        println!(
            "Warning: a state above uses an unconfirmed current."
        );
    }
}

fn die<E: std::fmt::Display, T>(e: E) -> T {
    eprintln!("power-model: {e}");
    process::exit(1)
}
