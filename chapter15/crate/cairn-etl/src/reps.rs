//! Which rep signs in as whom. V1's `Users` table is not loaded (D06):
//! no password moves, and the shared and departed sign-ins go with it.
//! Each active rep is linked to a directory sign-in name instead, from
//! `decisions/reps-entra.csv`, so every one can sign in on day one.
//!
//! The file holds names only. The domain comes from `CAIRN_UPN_DOMAIN`
//! at the load, so a real tenant's name is never written to the
//! repository.

use crate::fix::Fixed;
use crate::row::Refused;
use crate::v1::V1;
use std::path::Path;

/// The domain when `CAIRN_UPN_DOMAIN` is not set: the Entra stub's own.
pub const DEFAULT_DOMAIN: &str = "cairnsystems.example";

pub struct Links(Vec<(i32, String)>);

impl Links {
    /// `rep_id,name` lines with a header. Later columns are ignored.
    pub fn parse(csv: &str) -> Result<Links, String> {
        let mut reader = csv::Reader::from_reader(csv.as_bytes());
        let mut out = Vec::new();
        for rec in reader.records() {
            let rec = rec.map_err(|e| e.to_string())?;
            let (Some(id), Some(name)) = (rec.get(0), rec.get(1))
            else {
                return Err(format!("short line: {rec:?}"));
            };
            let id = id
                .trim()
                .parse()
                .map_err(|_| format!("not a rep ID: {id:?}"))?;
            out.push((id, name.trim().to_owned()));
        }
        Ok(Links(out))
    }

    pub fn load(path: &Path) -> Result<Links, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Links::parse(&text)
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}

fn refuse(id: i32, value: &str, why: &str) -> Refused {
    Refused {
        table: "SalesReps".to_owned(),
        id: Some(id),
        column: "RepID".to_owned(),
        value: value.to_owned(),
        why: why.to_owned(),
    }
}

/// Set each linked rep's `entra_upn`. A link to a rep who has left, or
/// to no rep, is refused; so is an active rep with no link.
pub fn apply(v1: &mut V1, links: &Links, domain: &str) -> Vec<Fixed> {
    let mut fixed = Vec::new();
    for (id, name) in &links.0 {
        match v1.reps.iter_mut().find(|r| r.id == *id) {
            Some(r) if r.active => {
                let upn = format!("{name}@{domain}");
                fixed.push(Fixed {
                    rule: "ENTRA",
                    table: "SalesReps".to_owned(),
                    id: Some(r.id),
                    column: "entra_upn".to_owned(),
                    was: String::new(),
                    // The name only: the domain stays out of the log.
                    now: name.clone(),
                });
                r.entra_upn = Some(upn);
            }
            Some(_) => v1.refused.push(refuse(
                *id,
                name,
                "reps-entra.csv links a rep who has left",
            )),
            None => v1.refused.push(refuse(
                *id,
                name,
                "reps-entra.csv links a rep V1 does not have",
            )),
        }
    }
    let unlinked: Vec<i32> = v1
        .reps
        .iter()
        .filter(|r| r.active && r.entra_upn.is_none())
        .map(|r| r.id)
        .collect();
    for id in unlinked {
        v1.refused.push(refuse(
            id,
            "",
            "an active rep reps-entra.csv does not link",
        ));
    }
    fixed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mdb::Table;

    fn reps() -> V1 {
        let csv =
            "RepID,FirstName,LastName,Title,Email,Phone,Extension,\
CommissionRate,HireDate,Active\n\
3,Priya,Shah,,,,,0.04,,1\n6,Ben,Hartley,,,,,0.06,,0\n";
        let mut v1 = V1::default();
        v1.add(&Table::from_csv("SalesReps", csv).unwrap()).unwrap();
        v1
    }

    #[test]
    fn links_an_active_rep_on_the_given_domain() {
        let mut v1 = reps();
        let links = Links::parse("rep_id,name\n3,pshah\n").unwrap();
        apply(&mut v1, &links, "example.test");
        assert!(v1.refused.is_empty());
        assert_eq!(
            v1.reps[0].entra_upn.as_deref(),
            Some("pshah@example.test")
        );
    }

    #[test]
    fn refuses_a_rep_who_left_and_an_active_rep_left_out() {
        let mut v1 = reps();
        let links =
            Links::parse("rep_id,name\n6,bhartley\n").unwrap();
        apply(&mut v1, &links, "example.test");
        let why: Vec<&str> =
            v1.refused.iter().map(|r| r.why.as_str()).collect();
        assert_eq!(
            why,
            [
                "reps-entra.csv links a rep who has left",
                "an active rep reps-entra.csv does not link",
            ]
        );
    }
}
