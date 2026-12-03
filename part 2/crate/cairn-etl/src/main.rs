//! cargo run -p cairn-etl -- read [path/to/file.accdb]
//! cargo run -p cairn-etl -- load [path/to/file.accdb]
//! cargo run -p cairn-etl -- check [path/to/file.accdb]
//! cargo run -p cairn-etl -- defects [path/to/file.accdb]
//! cargo run -p cairn-etl -- shadow on|off|status
//! cargo run -p cairn-etl -- duplicates [path/to/file.accdb]
//! cargo run -p cairn-etl -- ledger-from-history <ledger.json> [file]
//!
//! `read` parses every V1 table into typed rows and lists every value
//! V2's types refuse, grouped. It exits 1 if any row was refused.
//!
//! `load` applies the fixes in `decisions/`, reads again, and if nothing
//! is refused writes it all into `CAIRN_V1_DATABASE_URL` (the import
//! database, as its owner) in one transaction.
//!
//! `load` runs the check before it commits, and rolls back on any
//! mismatch. `check` runs it alone against the database as it stands.
//!
//! `shadow on` takes every write away from `cairn_app` in the import
//! database, `off` gives them back (the cutover), and `status` says
//! which it is. Each checks the grants afterwards.
//!
//! `defects` makes the same pass as `load`, writes nothing, and prints
//! the report against Chapter 7's rule inventory. `duplicates` prints
//! the D03 pairs as a proposed `merges.csv`, for people to decide.
//!
//! `ledger-from-history` writes the manufacturer's side of V1's calls
//! as `mock-manufacturer`'s ledger file, by the mock's rules
//! (Decision 4), for `reconcile` to read back through the mock.

use cairn_etl::load::{self, Outcome, Source};
use cairn_etl::row::Refused;
use cairn_etl::Decisions;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

const DECISIONS: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/decisions");

const DEFAULT_FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../CairnSystems_History.accdb"
);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("read") => read(args.get(1)),
        Some("load") => load(args.get(1)),
        Some("defects") => defects(args.get(1)),
        Some("check") => check(args.get(1)),
        Some("shadow") => shadow(args.get(1).map(String::as_str)),
        Some("duplicates") => duplicates(args.get(1)),
        Some("ledger-from-history") => match args.get(1) {
            Some(out) => ledger(out, args.get(2)),
            None => Err("usage: cairn-etl ledger-from-history \
                         <ledger.json> [file.accdb]"
                .into()),
        },
        _ => {
            eprintln!(
                "usage: cairn-etl read|load|check|defects|duplicates \
                 [file.accdb]\n\
                 \x20      cairn-etl shadow on|off|status\n\
                 \x20      cairn-etl ledger-from-history <out.json> \
                 [file.accdb]"
            );
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("cairn-etl: {e}");
            ExitCode::FAILURE
        }
    }
}

fn read(
    file: Option<&String>,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let file = file
        .map_or_else(|| PathBuf::from(DEFAULT_FILE), PathBuf::from);
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    println!("Reading {name} with {}", cairn_etl::mdb::version()?);
    let start = Instant::now();
    let v1 = cairn_etl::read(&file)?;
    let took = start.elapsed();

    let mut refused: BTreeMap<&str, usize> = BTreeMap::new();
    for r in &v1.refused {
        *refused.entry(r.table.as_str()).or_default() += 1;
    }
    let (mut read, mut out) = (0, 0);
    for (table, n) in v1.counts() {
        let no = refused.get(table).copied().unwrap_or(0);
        read += n;
        out += no;
        match no {
            0 => println!("  {table:<19} {:>7} rows", thousands(n)),
            _ => println!(
                "  {table:<19} {:>7} rows, {no} refused",
                thousands(n)
            ),
        }
    }
    println!(
        "{} rows read, {out} refused, in {:.1} s",
        thousands(read),
        took.as_secs_f64()
    );
    if out == 0 {
        return Ok(ExitCode::SUCCESS);
    }
    println!();
    print_refused(&v1.refused);
    Ok(ExitCode::FAILURE)
}

fn path(file: Option<&String>) -> PathBuf {
    file.map_or_else(|| PathBuf::from(DEFAULT_FILE), PathBuf::from)
}

fn defects(
    file: Option<&String>,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let decisions = Decisions::load(&PathBuf::from(DECISIONS))?;
    let (v1, fixed) =
        cairn_etl::read_fixed(&path(file), Some(&decisions))?;
    print!("{}", cairn_etl::defects::report(&v1, &fixed));
    if v1.refused.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    println!("\n{} values refused:", v1.refused.len());
    print_refused(&v1.refused);
    Ok(ExitCode::FAILURE)
}

/// The pairs as `merges.csv` lines, by Decision 6's rule.
fn duplicates(
    file: Option<&String>,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    use cairn_etl::merge;
    let v1 = cairn_etl::read(&path(file))?;
    let orders = merge::order_counts(&v1);
    let name = |id: i32| {
        v1.customers
            .iter()
            .find(|c| c.id == id)
            .map_or(String::new(), |c| c.company_name.clone())
    };
    let mut out = csv::Writer::from_writer(std::io::stdout());
    out.write_record([
        "keep",
        "drop",
        "keep_name",
        "drop_name",
        "keep_orders",
        "drop_orders",
    ])?;
    for p in merge::pairs(&v1) {
        let (keep, drop) = merge::propose(&v1, p);
        let n =
            |id| orders.get(&id).copied().unwrap_or(0).to_string();
        out.write_record([
            keep.to_string(),
            drop.to_string(),
            name(keep),
            name(drop),
            n(keep),
            n(drop),
        ])?;
    }
    out.flush()?;
    Ok(ExitCode::SUCCESS)
}

fn print_refused(refused: &[Refused]) {
    for ((table, column, value, why), ids) in grouped(refused) {
        let first: Vec<String> =
            ids.iter().take(3).map(i32::to_string).collect();
        println!(
            "{table}.{column} = {value:?}\n    {why}\n    {} rows, first {}",
            ids.len(),
            first.join(", ")
        );
    }
}

fn load(
    file: Option<&String>,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let url = std::env::var("CAIRN_V1_DATABASE_URL")
        .map_err(|_| "CAIRN_V1_DATABASE_URL is not set")?;
    let file = file
        .map_or_else(|| PathBuf::from(DEFAULT_FILE), PathBuf::from);
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let decisions = Decisions::load(&PathBuf::from(DECISIONS))?;
    let source = Source {
        file: name.to_string(),
        sha256: cairn_etl::sha256(&file)?,
        mdbtools: cairn_etl::mdb::version()?,
    };
    println!("Loading {name} ({})", &source.sha256[..16]);

    let start = Instant::now();
    let (v1, fixed) = cairn_etl::read_fixed(&file, Some(&decisions))?;
    let read_took = start.elapsed();
    let mut by_rule: BTreeMap<&str, usize> = BTreeMap::new();
    for f in &fixed {
        *by_rule.entry(f.rule).or_default() += 1;
    }
    for (rule, n) in &by_rule {
        println!("  fixed {rule}: {n} values");
    }
    if !v1.refused.is_empty() {
        println!(
            "{} values refused; nothing loaded.",
            v1.refused.len()
        );
        print_refused(&v1.refused);
        return Ok(ExitCode::FAILURE);
    }
    println!("  read in {:.1} s", read_took.as_secs_f64());

    let counts = cairn_etl::mdb::counts(&file)?;
    let rt = tokio::runtime::Runtime::new()?;
    let outcome =
        rt.block_on(load::load(&url, &v1, &fixed, &source, &counts));
    let (loaded, report, committed) = match outcome {
        Ok(Outcome::Committed(l, r)) => (l, r, true),
        Ok(Outcome::RolledBack(l, r)) => (l, r, false),
        Err(e) => {
            println!("Postgres refused the load; nothing loaded.");
            print_db_error(&e);
            return Ok(ExitCode::FAILURE);
        }
    };
    let mut total = 0;
    for l in &loaded {
        total += l.rows;
        println!(
            "  {:<19} {:>7} rows  {:>5.2} s",
            l.table,
            thousands(l.rows),
            l.took.as_secs_f64()
        );
    }
    print!("{}", report.text);
    let took = start.elapsed().as_secs_f64();
    if committed {
        println!(
            "{} rows loaded and checked in one transaction, {took:.1} s",
            thousands(total)
        );
        return Ok(ExitCode::SUCCESS);
    }
    print_mismatches(&report.mismatches);
    println!("Rolled back; nothing loaded.");
    Ok(ExitCode::FAILURE)
}

fn print_mismatches(mismatches: &[String]) {
    println!("{} mismatches:", mismatches.len());
    for m in mismatches {
        println!("  {m}");
    }
}

/// The manufacturer's ledger, from V1's log of its calls.
fn ledger(
    out: &str,
    file: Option<&String>,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let file = path(file);
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let v1 = cairn_etl::read(&file)?;
    let l = cairn_etl::ledger::from_history(&v1.calls)?;
    println!(
        "{name} ({}), ManufacturerOrders:",
        &cairn_etl::sha256(&file)?[..16]
    );
    println!("  {:>5} calls", l.calls);
    println!(
        "  {:>5} answered 201, each number where the rules put it",
        l.logged
    );
    println!(
        "  {:>5} no answer: an order V1 never got a number for",
        l.unlogged
    );
    println!("  {:>5} answered 500: no order", l.refused);
    println!(
        "  {:>5} manufacturer orders, MFR-{} to MFR-{}",
        l.entries.len(),
        l.first,
        l.last
    );
    std::fs::write(out, serde_json::to_string_pretty(&l.entries)?)?;
    println!("Wrote {out}");
    Ok(ExitCode::SUCCESS)
}

fn shadow(
    what: Option<&str>,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    use cairn_etl::shadow;
    use sqlx::Connection;
    let on = match what {
        Some("on") => Some(true),
        Some("off") => Some(false),
        Some("status") => None,
        _ => {
            return Err("usage: cairn-etl shadow on|off|status".into())
        }
    };
    let url = std::env::var("CAIRN_V1_DATABASE_URL")
        .map_err(|_| "CAIRN_V1_DATABASE_URL is not set")?;
    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(async {
        let mut db = sqlx::PgConnection::connect(&url).await?;
        let name: String =
            sqlx::query_scalar("SELECT current_database()")
                .fetch_one(&mut db)
                .await?;
        println!("{name}:");
        if let Some(on) = on {
            wrapped(&format!("{};", shadow::statement(on)));
            shadow::set(&mut db, on).await?;
        }
        let writes = shadow::writable(&mut db).await?;
        let reads = shadow::readable(&mut db).await?;
        println!(
            "cairn_app reads {reads} tables and writes {}.",
            match writes.len() {
                0 => "none".to_owned(),
                n if n == cairn_etl::load::TABLES.len() =>
                    "all of them".into(),
                _ => writes.join(", "),
            }
        );
        if writes.is_empty() {
            println!("Shadow mode is on: V2 is read-only.");
            println!("Access is the system of record.");
        } else {
            println!(
                "Shadow mode is off: V2 is the system of record."
            );
        }
        Ok::<_, Box<dyn std::error::Error>>(ExitCode::SUCCESS)
    })
}

/// The check alone, against whatever `CAIRN_V1_DATABASE_URL` holds now.
fn check(
    file: Option<&String>,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    use sqlx::Connection;
    let url = std::env::var("CAIRN_V1_DATABASE_URL")
        .map_err(|_| "CAIRN_V1_DATABASE_URL is not set")?;
    let file = path(file);
    let decisions = Decisions::load(&PathBuf::from(DECISIONS))?;
    let (v1, fixed) = cairn_etl::read_fixed(&file, Some(&decisions))?;
    let counts = cairn_etl::mdb::counts(&file)?;
    let rt = tokio::runtime::Runtime::new()?;
    let report = rt.block_on(async {
        let mut db = sqlx::PgConnection::connect(&url).await?;
        let db_name: String =
            sqlx::query_scalar("SELECT current_database()")
                .fetch_one(&mut db)
                .await?;
        println!("Checking database {db_name}");
        cairn_etl::check::check(&mut db, &counts, &v1, &fixed).await
    })?;
    print!("{}", report.text);
    if report.ok() {
        println!("Every check passed.");
        return Ok(ExitCode::SUCCESS);
    }
    print_mismatches(&report.mismatches);
    Ok(ExitCode::FAILURE)
}

/// Postgres's own words: the message, its detail and the COPY line.
fn print_db_error(e: &sqlx::Error) {
    let Some(db) = e.as_database_error() else {
        println!("  {e}");
        return;
    };
    wrapped(db.message());
    if let Some(pg) =
        db.try_downcast_ref::<sqlx::postgres::PgDatabaseError>()
    {
        if let Some(d) = pg.detail() {
            wrapped(d);
        }
        if let Some(w) = pg.r#where() {
            wrapped(w);
        }
    }
}

/// Postgres's words unchanged, broken between words to fit 70 columns.
fn wrapped(text: &str) {
    let mut line = String::from(" ");
    for word in text.split(' ') {
        if line.len() + 1 + word.len() > 70 {
            println!("{line}");
            line = String::from("   ");
        }
        line.push(' ');
        line.push_str(word);
    }
    println!("{line}");
}

type Key<'a> = (&'a str, &'a str, &'a str, &'a str);

/// Refusals with the same table, column, value and reason, together.
fn grouped(refused: &[Refused]) -> BTreeMap<Key<'_>, Vec<i32>> {
    let mut groups: BTreeMap<Key, Vec<i32>> = BTreeMap::new();
    for r in refused {
        let key = (
            r.table.as_str(),
            r.column.as_str(),
            r.value.as_str(),
            r.why.as_str(),
        );
        groups.entry(key).or_default().push(r.id.unwrap_or(0));
    }
    groups
}

fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
