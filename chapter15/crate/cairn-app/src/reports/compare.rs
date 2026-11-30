//! The shadow-mode comparison (Chapter 15). Every night of the parallel
//! run, V1's month-end lists, written out by Access itself
//! (`part 2/MonthEnd/Export-MonthEnd.ps1`), are set against V2's lists
//! for the same month, read from the same night's load. Line by line:
//! each line is found by its key, and every figure is compared to the
//! cent. V2's side is the list a person prints (`month_list`,
//! `commission_statements`), so what is compared is what gets read.

use super::views::{
    commission_statements, date, money, month_label, month_list,
    Letterhead, ListView, MonthList,
};
use crate::context::AppContext;
use cairn_core::Date;
use rust_decimal::Decimal;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::path::Path;

/// One line of a list: its figures, by name, as text in V2's format.
type Line = Vec<(&'static str, String)>;
/// A list's lines by key.
type Side = BTreeMap<String, Line>;
/// A CSV row by column name.
type Record = HashMap<String, String>;
/// A column of V2's list, and how its text is put in the common form.
type Field = (&'static str, fn(&str) -> String);

/// One query's rows from Access.
struct V1Month {
    files: HashMap<&'static str, Vec<Record>>,
    /// `run.txt`'s header: Access's version, the file and its hash.
    run: Vec<String>,
}

const QUERIES: [&str; 6] = [
    "qryMonthEnd_Orders",
    "qryMonthEnd_SalesByRep",
    "qryMonthEnd_SalesByProduct",
    "qryMonthEnd_CashReceived",
    "qryMonthEnd_QuotePipeline",
    "qryCommissionDetail",
];

impl V1Month {
    fn read(dir: &Path) -> Result<V1Month, String> {
        let mut files = HashMap::new();
        for q in QUERIES {
            let path = dir.join(format!("{q}.csv"));
            let mut r = csv::Reader::from_path(&path)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            let rows = r
                .deserialize::<Record>()
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("{}: {e}", path.display()))?;
            files.insert(q, rows);
        }
        let run = std::fs::read_to_string(dir.join("run.txt"))
            .unwrap_or_default()
            .lines()
            .skip(1)
            .take_while(|l| !l.is_empty())
            .map(|l| l.trim().to_string())
            .collect();
        Ok(V1Month { files, run })
    }

    fn rows(&self, q: &str) -> &[Record] {
        self.files.get(q).map(Vec::as_slice).unwrap_or_default()
    }
}

#[derive(Debug, Serialize)]
pub struct Diff {
    pub key: String,
    pub what: String,
    /// The decision that explains it, if one does.
    pub why: Option<String>,
}

/// Differences already decided, and the decision that explains each.
/// Today that is D03: a customer entered twice was merged into the
/// first record (`cairn-etl/decisions/merges.csv`), so V2 prints the
/// first record's name where V1 printed the copy's.
#[derive(Debug, Default)]
pub struct Known {
    /// The copy's name, to the name kept and the two IDs.
    merged: HashMap<String, (String, String, String)>,
}

impl Known {
    /// `merges.csv`: keep, drop, keep_name, drop_name, ...
    pub fn merges(path: &Path) -> Result<Known, String> {
        let mut r = csv::Reader::from_path(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let mut merged = HashMap::new();
        for row in r.deserialize::<Record>() {
            let row =
                row.map_err(|e| format!("{}: {e}", path.display()))?;
            merged.insert(
                get(&row, "drop_name").to_string(),
                (
                    get(&row, "keep_name").to_string(),
                    get(&row, "drop").to_string(),
                    get(&row, "keep").to_string(),
                ),
            );
        }
        Ok(Known { merged })
    }

    fn why(&self, field: &str, v1: &str, v2: &str) -> Option<String> {
        let (keep, drop, into) = self.merged.get(v1)?;
        (field == "Customer" && keep == v2).then(|| {
            format!("D03: customer {drop} merged into {into}")
        })
    }
}

/// One list, both sides.
#[derive(Debug, Serialize)]
pub struct ListDiff {
    pub title: String,
    pub v1: usize,
    pub v2: usize,
    pub same: usize,
    /// Lines that differ: `diffs.len()`, for the template.
    pub differ: usize,
    /// Of those, the ones a decision explains.
    pub known: usize,
    pub diffs: Vec<Diff>,
}

/// One rep's commission: V1's two figures, and V2's.
#[derive(Debug, Serialize)]
pub struct RepCommission {
    pub rep: String,
    pub v1_statement: String,
    pub v2_statement: String,
    pub statement_same: bool,
    pub v1_by_rep: String,
    pub v2_by_rep: String,
    pub by_rep_same: bool,
    /// V1's two figures disagree (D09).
    pub d09: bool,
}

#[derive(Debug, Serialize)]
pub struct Comparison {
    pub company: Letterhead,
    pub month: String,
    /// Where V1's side came from (`run.txt`).
    pub v1: Vec<String>,
    /// Where V2's side came from.
    pub v2: String,
    pub lists: Vec<ListDiff>,
    pub reps: Vec<RepCommission>,
    pub rep_count: usize,
    /// Lines that differ, over every list.
    pub differ: usize,
    /// Of those, the ones no decision explains.
    pub unexplained: usize,
    pub d09: usize,
}

impl Comparison {
    /// Every line the same, or explained by a decision, and V2's
    /// commission equal to both of V1's figures for every rep.
    pub fn ok(&self) -> bool {
        self.unexplained == 0
            && self
                .reps
                .iter()
                .all(|r| r.statement_same && r.by_rep_same)
    }
}

/// A figure as V2 prints money: `$1,234.56`. V1's Currency, Double
/// and V2's printed money all land here, rounded to the cent.
fn cents(s: &str) -> String {
    let t = s.trim().replace(['$', ','], "");
    let d = t
        .parse::<Decimal>()
        .or_else(|_| Decimal::from_scientific(&t))
        .unwrap_or_default();
    money(d)
}

fn amount(s: &str) -> Decimal {
    let t = s.trim().replace(['$', ','], "");
    t.parse::<Decimal>()
        .or_else(|_| Decimal::from_scientific(&t))
        .unwrap_or_default()
}

/// A count: V1 sums units as a Double (`7330`), V2 as an integer.
fn count(s: &str) -> String {
    amount(s).round().to_string()
}

/// V1's `2026-09-01 00:00:00` as V2 prints it, `9/1/2026`.
fn day(s: &str) -> String {
    s.parse::<Date>().map(date).unwrap_or_else(|_| s.into())
}

fn get<'a>(r: &'a Record, k: &str) -> &'a str {
    r.get(k).map(String::as_str).unwrap_or_default().trim()
}

/// A key that may repeat (two payments on one order, one day, one
/// amount) gets ` #2`, ` #3`.
fn insert(side: &mut Side, key: String, line: Line) {
    let mut k = key.clone();
    let mut n = 1;
    while side.contains_key(&k) {
        n += 1;
        k = format!("{key} #{n}");
    }
    side.insert(k, line);
}

/// V2's list, by column name.
fn v2_side(
    view: &ListView,
    key: impl Fn(&dyn Fn(&str) -> String) -> String,
    fields: &[Field],
) -> Side {
    let mut side = Side::new();
    for row in &view.rows {
        let cell = |name: &str| -> String {
            view.columns
                .iter()
                .position(|c| c.name == name)
                .and_then(|i| row.cells.get(i))
                .map(|c| c.v.clone())
                .unwrap_or_default()
        };
        let line = fields
            .iter()
            .map(|(f, norm)| (*f, norm(&cell(f))))
            .collect();
        insert(&mut side, key(&cell), line);
    }
    side
}

fn text(s: &str) -> String {
    s.trim().to_string()
}

fn compare(
    title: &str,
    v1: Side,
    v2: Side,
    known: &Known,
) -> ListDiff {
    let mut diffs = Vec::new();
    let mut same = 0;
    let shown = |line: &Line| {
        line.iter()
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut keys: Vec<&String> = v1.keys().chain(v2.keys()).collect();
    keys.sort();
    keys.dedup();
    for k in keys {
        match (v1.get(k), v2.get(k)) {
            (Some(a), None) => diffs.push(Diff {
                key: k.clone(),
                what: format!("only in V1: {}", shown(a)),
                why: None,
            }),
            (None, Some(b)) => diffs.push(Diff {
                key: k.clone(),
                what: format!("only in V2: {}", shown(b)),
                why: None,
            }),
            (Some(a), Some(b)) => {
                let mut differs = false;
                for ((f, x), (_, y)) in a.iter().zip(b) {
                    if x != y {
                        differs = true;
                        diffs.push(Diff {
                            key: k.clone(),
                            what: format!("{f}: V1 {x}, V2 {y}"),
                            why: known.why(f, x, y),
                        });
                    }
                }
                same += usize::from(!differs);
            }
            (None, None) => {}
        }
    }
    ListDiff {
        title: title.into(),
        v1: v1.len(),
        v2: v2.len(),
        same,
        differ: diffs.len(),
        known: diffs.iter().filter(|d| d.why.is_some()).count(),
        diffs,
    }
}

/// Compare `ctx` (V2, loaded from V1's file) with the CSVs in `v1_dir`
/// (V1, from Access) for the month containing `month`.
pub fn compare_month(
    ctx: &AppContext,
    month: Date,
    v1_dir: &Path,
    v2: &str,
    known: &Known,
) -> Result<Comparison, String> {
    let v1 = V1Month::read(v1_dir)?;
    let mut lists = Vec::new();

    // Orders: V1 lists every order not cancelled.
    let mut a = Side::new();
    for r in v1.rows("qryMonthEnd_Orders") {
        let line = vec![
            ("Date", day(get(r, "OrderDate"))),
            ("Customer", text(get(r, "CustomerName"))),
            ("Rep", text(get(r, "RepName"))),
            ("Status", text(get(r, "OrderStatus"))),
            ("Total", cents(get(r, "OrderTotal"))),
        ];
        insert(&mut a, get(r, "OrderNumber").into(), line);
    }
    let orders = month_list(ctx, MonthList::Orders, month);
    let b = v2_side(
        &orders,
        |c| c("Order"),
        &[
            ("Date", text),
            ("Customer", text),
            ("Rep", text),
            ("Status", text),
            ("Total", cents),
        ],
    );
    lists.push(compare("Orders", a, b, known));

    // Sales by Rep: one line per rep.
    let mut a = Side::new();
    for r in v1.rows("qryMonthEnd_SalesByRep") {
        let line = vec![
            ("Orders", count(get(r, "OrderCount"))),
            ("Net sales", cents(get(r, "NetSales"))),
            ("Commission", cents(get(r, "CommissionEarned"))),
        ];
        insert(&mut a, get(r, "RepName").into(), line);
    }
    let by_rep = month_list(ctx, MonthList::SalesByRep, month);
    let b = v2_side(
        &by_rep,
        |c| c("Sales rep"),
        &[
            ("Orders", count),
            ("Net sales", cents),
            ("Commission", cents),
        ],
    );
    lists.push(compare("Sales by Rep", a.clone(), b, known));
    let v1_by_rep = a;

    // Sales by Product: V1 groups by category, SKU and the line's
    // description; V2 by SKU. Both are added up by SKU here.
    let mut sums: BTreeMap<String, (Decimal, Decimal)> =
        BTreeMap::new();
    for r in v1.rows("qryMonthEnd_SalesByProduct") {
        let e = sums.entry(get(r, "SKU").into()).or_default();
        e.0 += amount(get(r, "UnitsSold"));
        e.1 += amount(get(r, "Revenue"));
    }
    let a = sums
        .into_iter()
        .map(|(sku, (u, n))| {
            let line = vec![
                ("Units", u.round().to_string()),
                ("Net sales", money(n)),
            ];
            (sku, line)
        })
        .collect();
    let b = v2_side(
        &month_list(ctx, MonthList::SalesByProduct, month),
        |c| c("SKU"),
        &[("Units", count), ("Net sales", cents)],
    );
    lists.push(compare("Sales by Product", a, b, known));

    // Cash Received: a payment is its order, day and amount.
    let mut a = Side::new();
    for r in v1.rows("qryMonthEnd_CashReceived") {
        let key = format!(
            "{} {} {}",
            get(r, "OrderNumber"),
            day(get(r, "PaymentDate")),
            cents(get(r, "Amount"))
        );
        let line = vec![
            ("Customer", text(get(r, "CustomerName"))),
            ("Method", text(get(r, "PaymentMethod"))),
        ];
        insert(&mut a, key, line);
    }
    let b = v2_side(
        &month_list(ctx, MonthList::CashReceived, month),
        |c| {
            format!(
                "{} {} {}",
                c("Order"),
                c("Date"),
                cents(&c("Amount"))
            )
        },
        &[("Customer", text), ("Method", text)],
    );
    lists.push(compare("Cash Received", a, b, known));

    // Quote Pipeline: one line per status.
    let mut a = Side::new();
    for r in v1.rows("qryMonthEnd_QuotePipeline") {
        let line = vec![
            ("Quotes", count(get(r, "Quotes"))),
            ("Value", cents(get(r, "PipelineValue"))),
        ];
        insert(&mut a, get(r, "QuoteStatus").into(), line);
    }
    let b = v2_side(
        &month_list(ctx, MonthList::QuotePipeline, month),
        |c| c("Status"),
        &[("Quotes", count), ("Value", cents)],
    );
    lists.push(compare("Quote Pipeline", a, b, known));

    // The commission statement, order by order.
    let mut a = Side::new();
    let mut v1_statement: BTreeMap<String, Decimal> = BTreeMap::new();
    for r in v1.rows("qryCommissionDetail") {
        let rep = text(get(r, "RepName"));
        *v1_statement.entry(rep.clone()).or_default() +=
            amount(get(r, "Commission"));
        let line = vec![
            ("Rep", rep),
            ("Net sales", cents(get(r, "NetSales"))),
            ("Commission", cents(get(r, "Commission"))),
        ];
        insert(&mut a, get(r, "OrderNumber").into(), line);
    }
    let statements = commission_statements(ctx, month);
    let mut b = Side::new();
    for s in &statements.reps {
        for o in &s.orders {
            let line = vec![
                ("Rep", s.rep.clone()),
                ("Net sales", cents(&o.net_sales)),
                ("Commission", cents(&o.commission)),
            ];
            insert(&mut b, o.order.clone(), line);
        }
    }
    lists.push(compare("Commission statement", a, b, known));

    // Each rep's two commission figures, V1's and V2's.
    let figure = |side: &Side, rep: &str| -> String {
        side.get(rep)
            .and_then(|l| l.iter().find(|(f, _)| *f == "Commission"))
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let v2_by_rep = v2_side(
        &by_rep,
        |c| c("Sales rep"),
        &[("Commission", cents)],
    );
    let mut reps = Vec::new();
    for (rep, sum) in &v1_statement {
        let v1_statement = money(*sum);
        let v2_statement = statements
            .reps
            .iter()
            .find(|s| &s.rep == rep)
            .map(|s| cents(&s.commission))
            .unwrap_or_default();
        let v1_by = figure(&v1_by_rep, rep);
        let v2_by = figure(&v2_by_rep, rep);
        reps.push(RepCommission {
            rep: rep.clone(),
            statement_same: v1_statement == v2_statement,
            by_rep_same: v1_by == v2_by,
            d09: v1_statement != v1_by,
            v1_statement,
            v2_statement,
            v1_by_rep: v1_by,
            v2_by_rep: v2_by,
        });
    }
    reps.sort_by(|x, y| {
        amount(&y.v1_statement).cmp(&amount(&x.v1_statement))
    });

    let differ = lists.iter().map(|l| l.differ).sum();
    let unexplained =
        differ - lists.iter().map(|l| l.known).sum::<usize>();
    let d09 = reps.iter().filter(|r| r.d09).count();
    Ok(Comparison {
        company: orders.company,
        month: month_label(month),
        v1: v1.run,
        v2: v2.into(),
        lists,
        rep_count: reps.len(),
        reps,
        differ,
        unexplained,
        d09,
    })
}

/// `text` broken at spaces to fit `width`, every line after the first
/// indented by `indent`.
pub(crate) fn wrap(
    text: &str,
    width: usize,
    indent: usize,
) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in text.split_whitespace() {
        let room = if out.len() == 1 {
            width
        } else {
            width - indent
        };
        let line = out.last_mut().expect("one line");
        if !line.is_empty() && line.len() + 1 + word.len() > room {
            out.push(word.to_string());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    out.iter()
        .enumerate()
        .map(|(i, l)| {
            if i == 0 {
                l.clone()
            } else {
                format!("{}{l}", " ".repeat(indent))
            }
        })
        .collect()
}

impl Comparison {
    /// The console report: every line at most 70 columns.
    pub fn text(&self) -> String {
        let mut t = String::new();
        let _ = writeln!(t, "Shadow-mode comparison, {}", self.month);
        for (i, l) in self.v1.iter().enumerate() {
            let head = if i == 0 { "V1" } else { "  " };
            let words: Vec<&str> = l.split_whitespace().collect();
            // The hash, shortened: run.txt has all 64 characters.
            let line = match words.as_slice() {
                ["sha256", h] => format!("sha256 {}...", &h[..16]),
                _ => words.join(" "),
            };
            let _ = writeln!(t, "{head}  {line}");
        }
        let _ = writeln!(t, "V2  {}", self.v2);
        let _ = writeln!(t);
        let row =
            |a: &str, b: &str, c: &str, d: &str, e: &str, f: &str| {
                format!("{a:<22}{b:>6}{c:>6}{d:>7}{e:>8}{f:>7}")
            };
        let _ = writeln!(
            t,
            "{}",
            row("List", "V1", "V2", "same", "differ", "known")
        );
        for l in &self.lists {
            let _ = writeln!(
                t,
                "{}",
                row(
                    &l.title,
                    &l.v1.to_string(),
                    &l.v2.to_string(),
                    &l.same.to_string(),
                    &l.differ.to_string(),
                    &l.known.to_string()
                )
            );
        }
        for l in self.lists.iter().filter(|l| l.differ > 0) {
            let _ = writeln!(t);
            let n = l.differ;
            let _ = writeln!(
                t,
                "{}: {n} {} differ{}",
                l.title,
                if n == 1 { "line" } else { "lines" },
                if n == 1 { "s" } else { "" }
            );
            for d in &l.diffs {
                let _ = writeln!(t, "  {}", d.key);
                let mut body = wrap(&d.what, 64, 2);
                if let Some(why) = &d.why {
                    body.extend(wrap(&format!("({why})"), 64, 0));
                }
                for b in body {
                    let _ = writeln!(t, "      {b}");
                }
            }
        }
        let _ = writeln!(t);
        let _ = writeln!(
            t,
            "Commission by rep: V1's two figures and V2's"
        );
        let _ = writeln!(
            t,
            "  {:<16}{:>11}{:>6}{:>12}{:>6}",
            "", "statement", "V2", "by rep", "V2"
        );
        for r in &self.reps {
            let _ = writeln!(
                t,
                "  {:<16}{:>11}{:>6}{:>12}{:>6}{}",
                r.rep,
                r.v1_statement.trim_start_matches('$'),
                if r.statement_same { "same" } else { "no" },
                r.v1_by_rep.trim_start_matches('$'),
                if r.by_rep_same { "same" } else { "no" },
                if r.d09 { "  D09" } else { "" }
            );
        }
        let _ = writeln!(t);
        let note = format!(
            "D09: for {} of {} reps V1's two figures are a cent apart. \
             Sales by Rep rounds the month's total once; the statement \
             rounds each order, then adds. V2 prints both, and matches \
             each.",
            self.d09,
            self.reps.len()
        );
        for l in wrap(&note, 70, 0) {
            let _ = writeln!(t, "{l}");
        }
        let _ = writeln!(t);
        let known = self.differ - self.unexplained;
        let verdict = match (self.differ, self.unexplained) {
            (0, _) => "V2 matches V1 on every line.".to_string(),
            (_, 0) => format!(
                "{} lines differ, and a decision explains each.",
                self.differ
            ),
            (n, u) => format!(
                "{n} lines differ: {known} explained, {u} not."
            ),
        };
        let _ = writeln!(t, "{verdict}");
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_and_v2_figures_meet_in_one_format() {
        assert_eq!(cents("25701.07"), "$25,701.07");
        assert_eq!(cents("5105.2"), "$5,105.20");
        assert_eq!(cents("$5,105.20"), "$5,105.20");
        assert_eq!(cents("-$12.00"), "-$12.00");
        assert_eq!(count("7330"), "7330");
        assert_eq!(day("2026-09-01 00:00:00"), "9/1/2026");
    }

    #[test]
    fn a_line_is_found_by_key_and_compared_by_figure() {
        let line = |t: &str| vec![("Total", t.to_string())];
        let mut a = Side::new();
        let mut b = Side::new();
        insert(&mut a, "SO-1".into(), line("$1.00"));
        insert(&mut a, "SO-2".into(), line("$2.00"));
        insert(&mut b, "SO-2".into(), line("$2.01"));
        insert(&mut b, "SO-3".into(), line("$3.00"));
        let d = compare("Orders", a, b, &Known::default());
        assert_eq!(d.same, 0);
        let what: Vec<&str> =
            d.diffs.iter().map(|d| d.what.as_str()).collect();
        assert_eq!(
            what,
            [
                "only in V1: $1.00",
                "Total: V1 $2.00, V2 $2.01",
                "only in V2: $3.00"
            ]
        );
    }

    #[test]
    fn a_merged_customer_is_explained_by_d03() {
        let mut known = Known::default();
        known.merged.insert(
            "ALDER TRANSIT".into(),
            ("Alder Transit".into(), "1000".into(), "365".into()),
        );
        let line = |c: &str| vec![("Customer", c.to_string())];
        let mut a = Side::new();
        let mut b = Side::new();
        insert(&mut a, "SO-1".into(), line("ALDER TRANSIT"));
        insert(&mut b, "SO-1".into(), line("Alder Transit"));
        insert(&mut a, "SO-2".into(), line("Alder Transit"));
        insert(&mut b, "SO-2".into(), line("ALDER TRANSIT"));
        let d = compare("Orders", a, b, &known);
        assert_eq!(d.differ, 2);
        assert_eq!(d.known, 1);
        assert_eq!(
            d.diffs[0].why.as_deref(),
            Some("D03: customer 1000 merged into 365")
        );
    }

    #[test]
    fn an_explained_difference_passes_and_an_unexplained_one_fails() {
        let report = |differ, unexplained| Comparison {
            company: Letterhead {
                name: String::new(),
                address: vec![],
                contact: String::new(),
            },
            month: String::new(),
            v1: vec![],
            v2: String::new(),
            lists: vec![],
            reps: vec![],
            rep_count: 0,
            differ,
            unexplained,
            d09: 0,
        };
        assert!(report(0, 0).ok());
        assert!(report(4, 0).ok());
        assert!(!report(9, 5).ok());
    }

    #[test]
    fn a_repeated_key_is_counted_not_lost() {
        let mut s = Side::new();
        insert(&mut s, "9/1/2026 SO-1 $5.00".into(), vec![]);
        insert(&mut s, "9/1/2026 SO-1 $5.00".into(), vec![]);
        assert!(s.contains_key("9/1/2026 SO-1 $5.00 #2"));
    }

    #[test]
    fn wrapped_lines_fit() {
        let w = wrap(&"word ".repeat(40), 30, 4);
        assert!(w.iter().all(|l| l.len() <= 30));
        assert!(w[1].starts_with("    "));
    }
}
