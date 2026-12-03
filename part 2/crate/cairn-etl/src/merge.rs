//! D03: customers entered twice. The ETL finds the pairs; people decide
//! which record is the real one (P04), in `decisions/merges.csv`. The
//! load refuses a pair the file does not decide, and a line in the file
//! that is not a pair it found.
//!
//! A pair is two customers with the same phone, email, billing address
//! and ZIP: the second was typed in from the first's details under a
//! slightly different name. The loser's rows move to the survivor, each
//! one logged, its Notes are added to the survivor's unless they hash
//! the same, and the loser is not loaded.

use crate::fix::Fixed;
use crate::row::Refused;
use crate::v1::{Customer, V1};
use std::collections::HashMap;
use std::path::Path;

/// Two records for one customer, lower ID first.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord,
)]
pub struct Pair(pub i32, pub i32);

fn key(c: &Customer) -> Option<(&str, &str, &str, &str)> {
    Some((
        c.phone.as_deref()?,
        c.email.as_deref()?,
        c.bill.address.as_deref()?,
        c.bill.zip.as_deref()?,
    ))
}

/// Every pair in `v1`, by ID. Three or more records with one key would
/// be listed as each pair with the first.
pub fn pairs(v1: &V1) -> Vec<Pair> {
    let mut first: HashMap<_, i32> = HashMap::new();
    let mut out = Vec::new();
    let mut by_id: Vec<&Customer> = v1.customers.iter().collect();
    by_id.sort_by_key(|c| c.id);
    for c in by_id {
        let Some(k) = key(c) else { continue };
        match first.get(&k) {
            Some(&a) => out.push(Pair(a, c.id)),
            None => {
                first.insert(k, c.id);
            }
        }
    }
    out
}

/// Orders per customer, for the rule and the report.
pub fn order_counts(v1: &V1) -> HashMap<i32, usize> {
    let mut n = HashMap::new();
    for o in &v1.orders {
        *n.entry(o.customer_id).or_default() += 1;
    }
    n
}

/// The proposed survivor: the record with more orders, and on a tie the
/// one that has been a customer longer (Decision 6).
pub fn propose(v1: &V1, p: Pair) -> (i32, i32) {
    let n = order_counts(v1);
    let since = |id| {
        v1.customers
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.customer_since)
    };
    let (a, b) = (p.0, p.1);
    let (na, nb) = (n.get(&a).unwrap_or(&0), n.get(&b).unwrap_or(&0));
    let a_wins = na > nb
        || (na == nb
            && since(a).zip(since(b)).is_none_or(|(x, y)| x <= y));
    if a_wins {
        (a, b)
    } else {
        (b, a)
    }
}

/// `decisions/merges.csv`: which record of each pair survives.
pub struct Merges(Vec<(i32, i32)>);

impl Merges {
    /// `keep,drop,...` lines with a header. Columns after the first two
    /// are for the people reading it, and are ignored.
    pub fn parse(csv: &str) -> Result<Merges, String> {
        let mut reader = csv::Reader::from_reader(csv.as_bytes());
        let mut out = Vec::new();
        for rec in reader.records() {
            let rec = rec.map_err(|e| e.to_string())?;
            let id = |i: usize| {
                rec.get(i)
                    .and_then(|v| v.trim().parse::<i32>().ok())
                    .ok_or_else(|| {
                        format!("not a customer ID: {rec:?}")
                    })
            };
            out.push((id(0)?, id(1)?));
        }
        Ok(Merges(out))
    }

    pub fn load(path: &Path) -> Result<Merges, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Merges::parse(&text)
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}

fn hash(text: &str) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes()).into()
}

fn refuse(id: i32, value: String, why: &str) -> Refused {
    Refused {
        table: "Customers".to_owned(),
        id: Some(id),
        column: "CustomerID".to_owned(),
        value,
        why: why.to_owned(),
    }
}

/// Merge every decided pair. A pair found and not decided, or decided
/// and not found, is refused.
pub fn apply(v1: &mut V1, merges: &Merges) -> Vec<Fixed> {
    let found = pairs(v1);
    let mut decided: HashMap<i32, i32> = HashMap::new();
    for &(keep, drop) in &merges.0 {
        let p = Pair(keep.min(drop), keep.max(drop));
        if found.contains(&p) {
            decided.insert(drop, keep);
        } else {
            v1.refused.push(refuse(
                drop,
                format!("{keep},{drop}"),
                "merges.csv names a pair that is not a duplicate",
            ));
        }
    }
    for p in &found {
        if !decided.contains_key(&p.0) && !decided.contains_key(&p.1)
        {
            v1.refused.push(refuse(
                p.1,
                format!("{},{}", p.0, p.1),
                "a duplicate merges.csv does not decide",
            ));
        }
    }

    let mut fixed = Vec::new();
    let mut moved = |table: &str, id: i32, from: &mut i32| {
        if let Some(&keep) = decided.get(from) {
            fixed.push(Fixed {
                rule: "D03",
                table: table.to_owned(),
                id: Some(id),
                column: "CustomerID".to_owned(),
                was: from.to_string(),
                now: keep.to_string(),
            });
            *from = keep;
        }
    };
    for x in &mut v1.contacts {
        moved("Contacts", x.id, &mut x.customer_id);
    }
    for x in &mut v1.quotes {
        moved("Quotes", x.id, &mut x.customer_id);
    }
    for x in &mut v1.orders {
        moved("Orders", x.id, &mut x.customer_id);
    }
    for x in &mut v1.activities {
        moved("Activities", x.id, &mut x.customer_id);
    }
    for x in &mut v1.rmas {
        moved("RMAs", x.id, &mut x.customer_id);
    }
    for x in &mut v1.messages {
        if let Some(c) = x.customer_id.as_mut() {
            moved("PhoneMessages", x.id, c);
        }
    }
    // The loser's Notes are kept, on the survivor: Granite Bottling's
    // two records hold one discount typed two ways. Notes whose hash
    // matches the survivor's say nothing new, and are not repeated.
    let notes: Vec<(i32, [u8; 32], String)> = v1
        .customers
        .iter()
        .filter_map(|c| {
            let keep = decided.get(&c.id)?;
            let note = c.notes.as_ref()?;
            Some((
                *keep,
                hash(note),
                format!("From {} ({}): {note}", c.id, c.company_name),
            ))
        })
        .collect();
    for (keep, loser, note) in notes {
        if let Some(c) =
            v1.customers.iter_mut().find(|c| c.id == keep)
        {
            if c.notes.as_deref().map(hash) == Some(loser) {
                continue;
            }
            let was = c.notes.clone().unwrap_or_default();
            let now = match &c.notes {
                Some(n) => format!("{n}\n{note}"),
                None => note,
            };
            fixed.push(Fixed {
                rule: "D03",
                table: "Customers".to_owned(),
                id: Some(keep),
                column: "Notes".to_owned(),
                was,
                now: now.clone(),
            });
            c.notes = Some(now);
        }
    }
    v1.customers.retain(|c| match decided.get(&c.id) {
        Some(&keep) => {
            fixed.push(Fixed {
                rule: "D03",
                table: "Customers".to_owned(),
                id: Some(c.id),
                column: "CompanyName".to_owned(),
                was: c.company_name.clone(),
                now: format!("merged into {keep}"),
            });
            false
        }
        None => true,
    });
    fixed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mdb::Table;

    const HEAD: &str = "CustomerID,CompanyName,Industry,Phone,Email,\
Website,BillAddress,BillCity,BillState,BillZip,BillCountry,ShipAddress,\
ShipCity,ShipState,ShipZip,ShipCountry,AssignedRepID,PaymentTerms,\
TaxExempt,CustomerStatus,CustomerSince,Notes\n";

    fn two() -> V1 {
        let row = |id, name: &str, since: &str| {
            format!(
                "{id},{name},,555-1,a@x.example,,1 Main,,,95000,,,,,,,\
,,0,Active,{since},\n"
            )
        };
        let csv = format!(
            "{HEAD}{}{}{}",
            row(587, "Sierra Manufacturing", "2023-06-15 00:00:00"),
            row(997, "\"Sierra Manufacturing, LLC\"", "2025-12-30 00:00:00"),
            "5,Other,,555-2,b@x.example,,2 Main,,,95000,,,,,,,,,0,Active,,\n"
        );
        let mut v1 = V1::default();
        v1.add(&Table::from_csv("Customers", &csv).unwrap())
            .unwrap();
        assert!(v1.refused.is_empty(), "{:?}", v1.refused);
        v1
    }

    #[test]
    fn finds_the_pair_and_a_tie_goes_to_the_older_record() {
        let v1 = two();
        assert_eq!(pairs(&v1), vec![Pair(587, 997)]);
        assert_eq!(propose(&v1, Pair(587, 997)), (587, 997));
    }

    #[test]
    fn an_undecided_pair_is_refused() {
        let mut v1 = two();
        apply(&mut v1, &Merges::parse("keep,drop\n").unwrap());
        assert_eq!(v1.refused.len(), 1);
        assert_eq!(v1.customers.len(), 3);
    }

    #[test]
    fn notes_are_merged_unless_they_hash_the_same() {
        let mut v1 = two();
        v1.customers[0].notes = Some("[DIST-15]".into());
        v1.customers[1].notes = Some("dist 15%".into());
        apply(
            &mut v1,
            &Merges::parse("keep,drop\n587,997\n").unwrap(),
        );
        assert_eq!(
            v1.customers[0].notes.as_deref(),
            Some("[DIST-15]\nFrom 997 (Sierra Manufacturing, LLC): dist 15%")
        );

        let mut v1 = two();
        v1.customers[0].notes = Some("net 60 ok".into());
        v1.customers[1].notes = Some("net 60 ok".into());
        let fixed = apply(
            &mut v1,
            &Merges::parse("keep,drop\n587,997\n").unwrap(),
        );
        assert_eq!(
            v1.customers[0].notes.as_deref(),
            Some("net 60 ok")
        );
        assert!(fixed.iter().all(|f| f.column != "Notes"));
    }

    #[test]
    fn a_decided_pair_drops_the_loser() {
        let mut v1 = two();
        let fixed = apply(
            &mut v1,
            &Merges::parse("keep,drop\n587,997\n").unwrap(),
        );
        assert!(v1.refused.is_empty());
        assert_eq!(v1.customers.len(), 2);
        assert_eq!(fixed[0].now, "merged into 587");
    }
}
