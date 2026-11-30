//! The report: one entry per defect in Chapter 7's rule inventory, with
//! what the load counted and what it did. Printed by `cairn-etl defects`
//! from the same pass the load makes, so the two cannot disagree.

use crate::fix::Fixed;
use crate::v1::V1;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// P01: the pricing arrangements typed at the start of customer Notes,
/// every spelling found in the History file, longest first so `[GOV] PO
/// required` is not read as `[GOV]`. No V2 column holds them yet, so the
/// load leaves them in Notes and reports them.
pub const PRICING_CODES: &[&str] = &[
    "net 60 ok - per Priya",
    "key - 10% standing",
    "[GOV] PO required",
    "gov pricing",
    "[NET60 OK]",
    "[DIST-15]",
    "dist 15%",
    "KEY ACCT",
    "[KEY-10]",
    "DIST15",
    "[GOV]",
    "[KEY]",
    "PL-B",
    "GOV",
];

/// Customers per pricing code, most first.
pub fn pricing_codes(v1: &V1) -> Vec<(&'static str, usize)> {
    let mut n: BTreeMap<&str, usize> = BTreeMap::new();
    for c in &v1.customers {
        let Some(notes) = &c.notes else { continue };
        if let Some(code) =
            PRICING_CODES.iter().find(|p| notes.starts_with(**p))
        {
            *n.entry(code).or_default() += 1;
        }
    }
    let mut out: Vec<_> = n.into_iter().collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    out
}

fn count(
    fixed: &[Fixed],
    rule: &str,
) -> BTreeMap<(String, String), usize> {
    let mut n = BTreeMap::new();
    for f in fixed.iter().filter(|f| f.rule == rule) {
        *n.entry((f.table.clone(), f.was.clone())).or_default() += 1;
    }
    n
}

/// `text` broken between words into lines of at most 66 characters,
/// each indented four spaces.
fn wrap(out: &mut String, text: &str) {
    let mut line = String::new();
    for word in text.split(' ') {
        if !line.is_empty() && line.len() + 1 + word.len() > 62 {
            let _ = writeln!(out, "    {line}");
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        let _ = writeln!(out, "    {line}");
    }
}

fn head(out: &mut String, id: &str, what: &str, n: usize, did: &str) {
    let _ = writeln!(out, "{id} {what:<44}{n:>6}  {did}");
}

/// The whole report, every line within 70 columns.
pub fn report(v1: &V1, fixed: &[Fixed]) -> String {
    let mut out = String::new();

    let d01 = count(fixed, "D01");
    head(
        &mut out,
        "D01",
        "statuses saved with their quote marks",
        d01.values().sum(),
        "stripped",
    );
    let list: Vec<String> = d01
        .iter()
        .map(|((t, v), n)| format!("{t} {v} {n}"))
        .collect();
    wrap(&mut out, &list.join(", "));

    let d02 = count(fixed, "D02");
    head(
        &mut out,
        "D02",
        "retired statuses",
        d02.values().sum(),
        "mapped",
    );
    let list: Vec<String> = d02
        .iter()
        .map(|((t, v), n)| {
            let to = fixed
                .iter()
                .find(|f| f.rule == "D02" && &f.was == v)
                .map_or("", |f| f.now.as_str());
            format!("{t} {v} {n} to {to}")
        })
        .collect();
    wrap(
        &mut out,
        &format!("{} (retired-statuses.csv)", list.join(", ")),
    );

    let merged: Vec<&Fixed> = fixed
        .iter()
        .filter(|f| f.rule == "D03" && f.column == "CompanyName")
        .collect();
    let moved = fixed
        .iter()
        .filter(|f| f.rule == "D03" && f.column == "CustomerID")
        .count();
    let notes = fixed
        .iter()
        .filter(|f| f.rule == "D03" && f.column == "Notes")
        .count();
    head(
        &mut out,
        "D03",
        "customers entered twice",
        merged.len(),
        "merged",
    );
    wrap(
        &mut out,
        &format!(
            "{moved} rows moved to the record kept, {notes} Notes \
             kept on it (merges.csv)"
        ),
    );

    let d04: Vec<&Fixed> =
        fixed.iter().filter(|f| f.rule == "D04").collect();
    let quotes: BTreeSet<&str> =
        d04.iter().map(|f| f.was.as_str()).collect();
    head(
        &mut out,
        "D04",
        "quote lines of deleted quotes",
        d04.len(),
        "not loaded",
    );
    wrap(
        &mut out,
        &format!(
            "from {} quotes, {} to {}",
            quotes.len(),
            quotes
                .iter()
                .min_by_key(|q| q.parse::<i32>().ok())
                .unwrap_or(&""),
            quotes
                .iter()
                .max_by_key(|q| q.parse::<i32>().ok())
                .unwrap_or(&"")
        ),
    );

    let cleared = fixed.iter().filter(|f| f.rule == "D05").count();
    let none =
        v1.rmas.iter().filter(|r| r.order_id.is_none()).count();
    head(
        &mut out,
        "D05",
        "returns with no order on file",
        none,
        "Unknown Order",
    );
    wrap(
        &mut out,
        &format!(
            "{cleared} point at orders that do not exist, {} have none",
            none - cleared
        ),
    );

    let rep_active = |id: i32| {
        v1.reps.iter().find(|r| r.id == id).map(|r| r.active)
    };
    let departed: Vec<&str> = v1
        .users
        .iter()
        .filter(|u| {
            u.active && u.rep_id.and_then(rep_active) == Some(false)
        })
        .map(|u| u.name.as_str())
        .collect();
    let shared: Vec<&str> = v1
        .users
        .iter()
        .filter(|u| u.active && u.rep_id.is_none())
        .map(|u| u.name.as_str())
        .collect();
    let linked = fixed.iter().filter(|f| f.rule == "ENTRA").count();
    head(
        &mut out,
        "D06",
        "V1 sign-ins",
        v1.users.len(),
        "none loaded",
    );
    wrap(
        &mut out,
        &format!(
            "still active for reps who left: {}; belonging to no rep: \
             {}. {linked} active reps linked (reps-entra.csv)",
            departed.join(", "),
            shared.join(", ")
        ),
    );

    let codes = pricing_codes(v1);
    head(
        &mut out,
        "P01",
        "customers with a pricing code in Notes",
        codes.iter().map(|c| c.1).sum(),
        "reported",
    );
    let list: Vec<String> =
        codes.iter().map(|(c, n)| format!("{c} {n}")).collect();
    wrap(
        &mut out,
        &format!("{} spellings: {}", codes.len(), list.join(", ")),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_longer_code_is_not_read_as_its_prefix() {
        let first = |notes: &str| {
            PRICING_CODES.iter().find(|p| notes.starts_with(**p))
        };
        assert_eq!(
            first("[GOV] PO required"),
            Some(&"[GOV] PO required")
        );
        assert_eq!(first("[GOV] call first"), Some(&"[GOV]"));
        assert_eq!(first("GOV pricing"), Some(&"GOV"));
        assert_eq!(first("Cold-chain compliance"), None);
    }
}
