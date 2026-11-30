//! Reading the Access file through mdbtools: one table at a time, as
//! CSV, every value as text.
//!
//! Two flags matter. `-D` and `-T` make every date ISO with a four-digit
//! year: without them mdbtools prints `08/25/26`, and the century is a
//! guess. CSV (not `mdb-json`) keeps money as text, `150.0000`, so it
//! parses straight into a `Decimal` instead of passing through a float.

use std::fmt;
use std::path::Path;
use std::process::Command;

/// One V1 table, as mdbtools exported it.
pub struct Table {
    pub name: String,
    headers: csv::StringRecord,
    pub rows: Vec<csv::StringRecord>,
}

/// Why a table could not be read at all.
#[derive(Debug)]
pub struct ExportError(pub String);

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ExportError {}

/// The mdbtools version, as `mdb-export --version` says it.
pub fn version() -> Result<String, ExportError> {
    let out = Command::new("mdb-export")
        .arg("--version")
        .output()
        .map_err(|e| ExportError(format!("mdb-export: {e}")))?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Every table in the file, in mdbtools' order.
pub fn tables(file: &Path) -> Result<Vec<String>, ExportError> {
    let out = run(Command::new("mdb-tables").arg("-1").arg(file))?;
    Ok(out.lines().map(str::to_owned).collect())
}

/// The table's row count, as Access itself counts it (`mdb-count`).
pub fn count(file: &Path, table: &str) -> Result<usize, ExportError> {
    let out = run(Command::new("mdb-count").arg(file).arg(table))?;
    out.trim().parse().map_err(|_| {
        ExportError(format!("mdb-count {table}: {out:?}"))
    })
}

/// Every table's row count, in mdbtools' order.
pub fn counts(
    file: &Path,
) -> Result<Vec<(String, usize)>, ExportError> {
    tables(file)?
        .into_iter()
        .map(|t| count(file, &t).map(|n| (t, n)))
        .collect()
}

pub fn export(
    file: &Path,
    table: &str,
) -> Result<Table, ExportError> {
    let csv = run(Command::new("mdb-export")
        .args(["-D", "%Y-%m-%d", "-T", "%Y-%m-%d %H:%M:%S"])
        .arg(file)
        .arg(table))?;
    Table::from_csv(table, &csv)
}

impl Table {
    /// A table from CSV text with a header row, as `mdb-export` writes
    /// it.
    pub fn from_csv(
        name: &str,
        csv: &str,
    ) -> Result<Table, ExportError> {
        let mut reader = csv::Reader::from_reader(csv.as_bytes());
        let headers = reader
            .headers()
            .map_err(|e| ExportError(format!("{name}: {e}")))?
            .clone();
        let rows = reader
            .records()
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| ExportError(format!("{name}: {e}")))?;
        Ok(Table {
            name: name.to_owned(),
            headers,
            rows,
        })
    }

    /// The column's position, or an error naming it.
    pub fn column(&self, name: &str) -> Result<usize, ExportError> {
        self.headers.iter().position(|h| h == name).ok_or_else(|| {
            ExportError(format!("{}: no column {name}", self.name))
        })
    }
}

fn run(cmd: &mut Command) -> Result<String, ExportError> {
    let program = cmd.get_program().to_string_lossy().into_owned();
    let out = cmd
        .output()
        .map_err(|e| ExportError(format!("{program}: {e}")))?;
    if !out.status.success() {
        return Err(ExportError(format!(
            "{program}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    String::from_utf8(out.stdout)
        .map_err(|e| ExportError(format!("{program}: {e}")))
}
