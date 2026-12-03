//! `cairn-etl`: Cairn's Access file into V2's Postgres. Written to run
//! every night of the parallel run, and retired at cutover. It is not a
//! dependency of the app.

pub mod check;
pub mod defects;
pub mod fix;
pub mod ledger;
pub mod load;
pub mod mdb;
pub mod merge;
pub mod refs;
pub mod reps;
pub mod row;
pub mod shadow;
pub mod v1;

use std::path::Path;

/// Read every table in `file` into typed rows, as V1 holds them.
pub fn read(
    file: &Path,
) -> Result<v1::V1, Box<dyn std::error::Error>> {
    Ok(read_fixed(file, None)?.0)
}

/// The decisions people made, from `decisions/`. The load reads every
/// one, and refuses to run without them.
pub struct Decisions {
    pub retired: fix::Retired,
    pub merges: merge::Merges,
    pub links: reps::Links,
    /// The directory's domain for sign-in names (`CAIRN_UPN_DOMAIN`).
    pub domain: String,
}

impl Decisions {
    pub fn load(dir: &Path) -> Result<Decisions, String> {
        Ok(Decisions {
            retired: fix::Retired::load(
                &dir.join("retired-statuses.csv"),
            )?,
            merges: merge::Merges::load(&dir.join("merges.csv"))?,
            links: reps::Links::load(&dir.join("reps-entra.csv"))?,
            domain: std::env::var("CAIRN_UPN_DOMAIN")
                .unwrap_or_else(|_| reps::DEFAULT_DOMAIN.to_owned()),
        })
    }
}

/// Read every table, applying the decisions when they are given, and
/// return every value they changed. In order: D01 and D02 on the text,
/// then D03's merges, the rep links, and D04, D05 and every other link
/// between tables.
pub fn read_fixed(
    file: &Path,
    decisions: Option<&Decisions>,
) -> Result<(v1::V1, Vec<fix::Fixed>), Box<dyn std::error::Error>> {
    let mut v1 = v1::V1::default();
    let mut fixed = Vec::new();
    for name in mdb::tables(file)? {
        let mut table = mdb::export(file, &name)?;
        if let Some(d) = decisions {
            fixed.extend(fix::apply(&mut table, &d.retired));
        }
        v1.add(&table)?;
    }
    if let Some(d) = decisions {
        fixed.extend(merge::apply(&mut v1, &d.merges));
        fixed.extend(reps::apply(&mut v1, &d.links, &d.domain));
        fixed.extend(refs::check(&mut v1));
    }
    Ok((v1, fixed))
}

/// The file's SHA-256, in hex, for the audit rows.
pub fn sha256(file: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(file)?;
    Ok(Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}
