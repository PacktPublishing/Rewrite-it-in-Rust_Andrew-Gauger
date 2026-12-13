//! Charges a firmware timeline at datasheet currents.
//!
//! Output is modeled. It is not a measurement.

use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Row {
    pub value: f64, // uA for state and always, uA*s for event
    pub status: String,
    pub source: String,
}

#[derive(Debug, Default)]
pub struct Currents {
    pub state: BTreeMap<String, Row>,
    pub always: BTreeMap<String, Row>,
    pub event: BTreeMap<String, Row>,
}

pub fn parse_currents(text: &str) -> Result<Currents, String> {
    let mut out = Currents::default();
    for (n, line) in text.lines().enumerate().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.splitn(6, ',').collect();
        if f.len() != 6 {
            return Err(format!("currents line {}: 6 fields", n + 1));
        }
        let value: f64 = f[2]
            .parse()
            .map_err(|_| format!("currents line {}: value", n + 1))?;
        let row = Row {
            value,
            status: f[4].to_string(),
            source: f[5].trim().to_string(),
        };
        let map = match f[0] {
            "state" => &mut out.state,
            "always" => &mut out.always,
            "event" => &mut out.event,
            k => return Err(format!("line {}: kind {k}", n + 1)),
        };
        map.insert(f[1].to_string(), row);
    }
    Ok(out)
}

#[derive(Debug, PartialEq)]
pub enum Item {
    State(String),
    Event(String),
}

/// Reads `t=<ms>` plus `state=<name>` or `event=<name>` from any
/// line. Other text on the line, such as a defmt prefix, is ignored.
/// The milliseconds may have a fraction (`t=1000.125`), for wakes
/// shorter than a millisecond. Lines are sorted by time, since a
/// firmware may log a second's states after the events inside it.
/// A timeline is one boot: the clock never restarts within it.
pub fn parse_timeline(text: &str) -> Vec<(f64, Item)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let (mut t, mut item) = (None, None);
        for tok in line.split_whitespace() {
            if let Some(v) = tok.strip_prefix("t=") {
                t = v.parse::<f64>().ok().filter(|t| t.is_finite());
            } else if let Some(v) = tok.strip_prefix("state=") {
                item = Some(Item::State(v.to_string()));
            } else if let Some(v) = tok.strip_prefix("event=") {
                item = Some(Item::Event(v.to_string()));
            }
        }
        if let (Some(t), Some(item)) = (t, item) {
            out.push((t, item));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0)); // stable
    out
}

/// The timeline from `from_ms` on, starting in whatever state it was
/// in at that moment. A cycle can then start between two reports.
pub fn starting_at(
    tl: &[(f64, Item)],
    from_ms: f64,
) -> Vec<(f64, Item)> {
    let before = tl
        .iter()
        .filter(|(t, i)| *t <= from_ms && matches!(i, Item::State(_)))
        .last();
    let mut out = Vec::new();
    if let Some((_, Item::State(s))) = before {
        out.push((from_ms, Item::State(s.clone())));
    }
    for (t, i) in tl.iter().filter(|(t, _)| *t > from_ms) {
        let i = match i {
            Item::State(s) => Item::State(s.clone()),
            Item::Event(e) => Item::Event(e.clone()),
        };
        out.push((*t, i));
    }
    out
}

/// The last `t=` on any line, state or not: how far the capture
/// reaches.
pub fn last_time(text: &str) -> Option<f64> {
    text.split_whitespace()
        .filter_map(|tok| tok.strip_prefix("t="))
        .filter_map(|v| v.parse::<f64>().ok())
        .reduce(f64::max)
}

#[derive(Debug)]
pub struct Totals {
    pub secs: BTreeMap<String, f64>,
    pub counts: BTreeMap<String, u32>,
    pub window_s: f64,
}

pub fn integrate(
    tl: &[(f64, Item)],
    window_s: f64,
) -> Result<Totals, String> {
    let first = tl.first().ok_or("timeline is empty")?.0;
    let end_ms = first + window_s * 1000.0;
    let mut secs: BTreeMap<String, f64> = BTreeMap::new();
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    let mut cur: Option<(String, f64)> = None;
    let mut last = first;
    for (t, item) in tl {
        if *t < last {
            return Err(format!("time runs backward at t={t}"));
        }
        last = *t;
        let t = t.min(end_ms);
        match item {
            Item::State(s) => {
                if let Some((name, since)) = cur.take() {
                    *secs.entry(name).or_default() +=
                        (t - since) / 1000.0;
                }
                cur = Some((s.clone(), t));
            }
            Item::Event(e) if t < end_ms => {
                *counts.entry(e.clone()).or_default() += 1;
            }
            Item::Event(_) => {}
        }
    }
    if let Some((name, since)) = cur {
        *secs.entry(name).or_default() += (end_ms - since) / 1000.0;
    }
    Ok(Totals {
        secs,
        counts,
        window_s,
    })
}

pub struct Report {
    pub mcu_ua: f64,
    pub board_ua: f64,
}

pub fn average(
    c: &Currents,
    r: &Totals,
    extra_ua: f64,
) -> Result<Report, String> {
    let mut mcu = 0.0;
    for (name, s) in &r.secs {
        let row = c
            .state
            .get(name)
            .ok_or(format!("no current for state {name}"))?;
        mcu += row.value * s;
    }
    let mut board = mcu;
    for row in c.always.values() {
        board += row.value * r.window_s;
    }
    for (name, n) in &r.counts {
        let row = c
            .event
            .get(name)
            .ok_or(format!("no charge for event {name}"))?;
        board += row.value * *n as f64;
    }
    board += extra_ua * r.window_s;
    Ok(Report {
        mcu_ua: mcu / r.window_s,
        board_ua: board / r.window_s,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Currents {
        parse_currents(include_str!("../currents.csv")).unwrap()
    }

    #[test]
    fn stop2_alone_matches_the_datasheet() {
        let tl = parse_timeline("t=0 state=stop2_rtc\n");
        let r = integrate(&tl, 600.0).unwrap();
        let a = average(&table(), &r, 0.0).unwrap();
        assert!((a.mcu_ua - 1.67).abs() < 1e-9);
    }

    #[test]
    fn a_wake_adds_its_charge() {
        let text = "t=0 state=stop2_rtc\n\
                    t=1000 state=run80\n\
                    t=1010 state=stop2_rtc\n";
        let r = integrate(&parse_timeline(text), 600.0).unwrap();
        let a = average(&table(), &r, 0.0).unwrap();
        let want = (1.67 * 599.99 + 9900.0 * 0.010) / 600.0;
        assert!((a.mcu_ua - want).abs() < 1e-9);
    }

    #[test]
    fn one_report_in_600_s_is_614_4_ua() {
        let tl =
            parse_timeline("t=0 state=stop2_rtc\nt=5 event=report\n");
        let r = integrate(&tl, 600.0).unwrap();
        let a = average(&table(), &r, 0.0).unwrap();
        let always: f64 =
            table().always.values().map(|r| r.value).sum();
        let want = 1.67 + always + 614.4;
        assert!((a.board_ua - want).abs() < 1e-9);
    }

    #[test]
    fn a_defmt_prefix_is_ignored() {
        let tl =
            parse_timeline("[INFO ] t=12 state=run80 (main.rs:9)");
        assert_eq!(tl, vec![(12.0, Item::State("run80".into()))]);
    }

    #[test]
    fn a_fraction_of_a_millisecond_counts() {
        let text = "t=0 state=stop2_rtc\n\
                    t=1000.000 state=run80\n\
                    t=1000.250 state=stop2_rtc\n";
        let r = integrate(&parse_timeline(text), 600.0).unwrap();
        assert!((r.secs["run80"] - 0.000250).abs() < 1e-12);
    }

    #[test]
    fn an_event_logged_before_its_second_is_sorted_in() {
        let text = "t=10009.863 event=report\n\
                    t=10000.000 state=run80\n\
                    t=10087.344 state=stop2_rtc\n";
        let tl = parse_timeline(text);
        assert_eq!(tl[0], (10000.0, Item::State("run80".into())));
        let r = integrate(&tl, 600.0).unwrap();
        assert_eq!(r.counts["report"], 1);
    }

    #[test]
    fn a_window_can_start_between_two_lines() {
        let text = "t=0 state=stop2_rtc\n\
                    t=100 state=run80\n\
                    t=110 state=stop2_rtc\n\
                    t=700005 event=report\n";
        let tl = starting_at(&parse_timeline(text), 300000.0);
        assert_eq!(
            tl[0],
            (300000.0, Item::State("stop2_rtc".into()))
        );
        let r = integrate(&tl, 600.0).unwrap();
        assert_eq!(r.counts["report"], 1);
        assert!(!r.secs.contains_key("run80"));
    }

    #[test]
    fn the_capture_reaches_its_last_t() {
        let text = "t=3 state=run16\nt=1000 loops=83012\n";
        assert_eq!(last_time(text), Some(1000.0));
    }

    #[test]
    fn an_unknown_state_is_an_error() {
        let r = integrate(&parse_timeline("t=0 state=nap\n"), 60.0)
            .unwrap();
        assert!(average(&table(), &r, 0.0).is_err());
    }
}
