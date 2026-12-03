//! The fixes the load makes to V1's exported text before it is typed.
//! Each one is a rule from Chapter 7's inventory, each changed value is
//! logged with its row, and the log goes into the import's audit rows.
//! `read` runs without them, so it still shows V1 as it is.

use crate::mdb::Table;
use std::collections::HashMap;
use std::fmt;
use std::path::Path;

/// One value the load changed, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Fixed {
    pub rule: &'static str,
    pub table: String,
    pub id: Option<i32>,
    pub column: String,
    pub was: String,
    pub now: String,
}

impl fmt::Display for Fixed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let id = self.id.map_or("?".into(), |i| i.to_string());
        write!(
            f,
            "{} {} {id}, {}: {:?} to {:?}",
            self.rule, self.table, self.column, self.was, self.now
        )
    }
}

/// The status columns, by table. D01 and D02 look only at these.
const STATUS: &[(&str, &str)] = &[
    ("Customers", "CustomerStatus"),
    ("Quotes", "QuoteStatus"),
    ("Orders", "OrderStatus"),
    ("PhoneMessages", "MessageStatus"),
    ("RMAs", "RMAStatus"),
];

/// D02: what each retired status becomes, as the sales team decided it.
/// Keyed by (table, value).
pub struct Retired(HashMap<(String, String), String>);

impl Retired {
    /// `table,from,to` lines with a header, as in
    /// `decisions/retired-statuses.csv`.
    pub fn parse(csv: &str) -> Result<Retired, String> {
        let mut reader = csv::Reader::from_reader(csv.as_bytes());
        let mut map = HashMap::new();
        for rec in reader.records() {
            let rec = rec.map_err(|e| e.to_string())?;
            let (Some(t), Some(from), Some(to)) =
                (rec.get(0), rec.get(1), rec.get(2))
            else {
                return Err(format!("short line: {rec:?}"));
            };
            map.insert(
                (t.to_owned(), from.to_owned()),
                to.to_owned(),
            );
        }
        Ok(Retired(map))
    }

    pub fn load(path: &Path) -> Result<Retired, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Retired::parse(&text)
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Apply D01 and D02 to one exported table, in place.
pub fn apply(table: &mut Table, retired: &Retired) -> Vec<Fixed> {
    let Some(&(_, column)) =
        STATUS.iter().find(|(t, _)| *t == table.name)
    else {
        return Vec::new();
    };
    let Ok(i) = table.column(column) else {
        return Vec::new();
    };
    let mut fixed = Vec::new();
    for rec in &mut table.rows {
        let Some(was) = rec.get(i) else { continue };
        let now = match fix(&table.name, was, retired) {
            Some((rule, now)) => {
                fixed.push(Fixed {
                    rule,
                    table: table.name.clone(),
                    id: rec.get(0).and_then(|v| v.parse().ok()),
                    column: column.to_owned(),
                    was: was.to_owned(),
                    now: now.clone(),
                });
                now
            }
            None => continue,
        };
        let mut fields: Vec<&str> = rec.iter().collect();
        fields[i] = &now;
        *rec = csv::StringRecord::from(fields);
    }
    fixed
}

fn fix(
    table: &str,
    v: &str,
    retired: &Retired,
) -> Option<(&'static str, String)> {
    // D01: V1's form defaults were `="'Draft'"`, so the quote marks
    // were saved with the word.
    if let Some(inner) =
        v.strip_prefix('\'').and_then(|s| s.strip_suffix('\''))
    {
        return Some(("D01", inner.to_owned()));
    }
    let key = (table.to_owned(), v.to_owned());
    retired.0.get(&key).map(|to| ("D02", to.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quotes(csv: &str) -> Table {
        Table::from_csv("Quotes", csv).unwrap()
    }

    #[test]
    fn d01_strips_the_quote_marks_and_logs_the_row() {
        let mut t =
            quotes("QuoteID,QuoteStatus\n18590,'Draft'\n7,Sent\n");
        let fixed = apply(&mut t, &Retired(HashMap::new()));
        assert_eq!(t.rows[0].get(1), Some("Draft"));
        assert_eq!(t.rows[1].get(1), Some("Sent"));
        assert_eq!(fixed.len(), 1);
        assert_eq!(
            (fixed[0].rule, fixed[0].id),
            ("D01", Some(18590))
        );
        assert_eq!(fixed[0].was, "'Draft'");
    }

    #[test]
    fn d02_maps_only_what_the_file_lists() {
        let retired =
            Retired::parse("table,from,to\nQuotes,On Hold,Expired\n")
                .unwrap();
        let mut t = quotes("QuoteID,QuoteStatus\n3640,On Hold\n");
        let fixed = apply(&mut t, &retired);
        assert_eq!(t.rows[0].get(1), Some("Expired"));
        assert_eq!(fixed[0].rule, "D02");

        let mut t = Table::from_csv(
            "Orders",
            "OrderID,OrderStatus\n1154,Back Order\n",
        )
        .unwrap();
        assert!(apply(&mut t, &retired).is_empty());
        assert_eq!(t.rows[0].get(1), Some("Back Order"));
    }
}
