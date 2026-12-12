use power_model::{
    average, integrate, parse_currents, parse_timeline,
};
use std::{env, fs, process};

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    if a.len() < 3 {
        eprintln!("usage: power-model CURRENTS.csv TIMELINE.txt");
        eprintln!("       CYCLE_SECONDS [--extra NAME=UA]...");
        process::exit(2);
    }
    let read = |p: &str| {
        fs::read_to_string(p).unwrap_or_else(|e| {
            eprintln!("{p}: {e}");
            process::exit(1)
        })
    };
    let cur = parse_currents(&read(&a[0])).unwrap_or_else(die);
    let tl = parse_timeline(&read(&a[1]));
    let cycle: f64 = a[2].parse().unwrap_or_else(|_| die("cycle"));
    let mut extra = 0.0;
    let mut i = 3;
    while i + 1 < a.len() && a[i] == "--extra" {
        let ua: Option<f64> =
            a[i + 1].split('=').nth(1).and_then(|v| v.parse().ok());
        extra += ua.unwrap_or_else(|| die("--extra NAME=UA"));
        i += 2;
    }
    let r = integrate(&tl, cycle).unwrap_or_else(die);
    let rep = average(&cur, &r, extra).unwrap_or_else(die);

    println!("power-model: MODELED, not measured");
    println!("timeline {}, window {cycle} s", a[1]);
    println!();
    println!(
        "{:<12}{:>10}{:>8}  {}",
        "state", "time s", "share", "uA"
    );
    for (name, s) in &r.secs {
        let row = &cur.state[name];
        let flag = if row.status == "sourced" {
            ""
        } else {
            " (UNCONFIRMED)"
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
    if extra != 0.0 {
        println!("(includes {extra} uA from --extra)");
    }
    let unconfirmed = cur
        .state
        .values()
        .any(|r| r.status != "sourced")
        && r.secs.keys().any(|k| cur.state[k].status != "sourced");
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
