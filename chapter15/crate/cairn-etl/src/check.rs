//! Validation before trust. After the rows are in, and before the load
//! commits, three sources have to agree:
//!
//! - Access's own row count for every table (`mdb-count`) against
//!   Postgres's, less exactly what the decisions set aside.
//! - V1's yearly orders and net sales, computed from the rows read out
//!   of Access, against the same figures computed from the rows read
//!   back out of Postgres. Both go through `cairn-core`'s `line_total`,
//!   V1's own rule (R01), so they must match to the cent.
//! - Both against the table V1 has always published (`part 2/README.md`),
//!   which is rounded to $0.1M.
//!
//! Any mismatch is listed, and the load rolls back.

use crate::fix::Fixed;
use crate::load::v1_table;
use crate::v1::V1;
use cairn_core::ids::ProductId;
use cairn_core::{line_total, Date, DocLine, OrderStatus};
use rust_decimal::Decimal;
use sqlx::postgres::PgConnection;
use sqlx::AssertSqlSafe;
use std::collections::BTreeMap;
use std::fmt::Write;

/// V1's yearly table as `part 2/README.md` prints it: orders not
/// cancelled, and net sales in millions to one decimal place.
pub const PUBLISHED: &[(i32, usize, &str)] = &[
    (2016, 926, "18.0"),
    (2017, 990, "19.5"),
    (2018, 996, "20.9"),
    (2019, 1082, "22.6"),
    (2020, 1091, "24.2"),
    (2021, 1297, "25.7"),
    (2022, 1342, "27.6"),
    (2023, 1388, "30.0"),
    (2024, 1445, "32.2"),
    (2025, 1505, "35.0"),
    (2026, 1210, "28.0"),
];

/// Orders not cancelled, and their net sales, per year.
pub type Years = BTreeMap<i32, (usize, Decimal)>;

pub struct Report {
    pub text: String,
    pub mismatches: Vec<String>,
}

impl Report {
    pub fn ok(&self) -> bool {
        self.mismatches.is_empty()
    }
}

fn line(
    quantity: i32,
    unit_price: Decimal,
    discount: Decimal,
) -> Decimal {
    line_total(&DocLine {
        product: ProductId(0),
        description: None,
        quantity,
        unit_price,
        // V1's discount is a Double: the nearest one to the decimal.
        discount: discount.to_string().parse().unwrap_or(f64::NAN),
    })
}

/// The yearly table from the rows read out of Access.
pub fn years_v1(v1: &V1) -> Years {
    let mut dated: BTreeMap<i32, Date> = BTreeMap::new();
    let mut years = Years::new();
    for o in &v1.orders {
        if o.status != OrderStatus::Cancelled {
            dated.insert(o.id, o.order_date);
            years.entry(o.order_date.year()).or_default().0 += 1;
        }
    }
    for l in &v1.order_lines {
        if let Some(d) = dated.get(&l.order_id) {
            years.entry(d.year()).or_default().1 +=
                line(l.quantity, l.unit_price, l.discount_pct);
        }
    }
    years
}

/// The same table from the rows in Postgres.
pub async fn years_db(db: &mut PgConnection) -> sqlx::Result<Years> {
    let mut years = Years::new();
    let orders: Vec<(i32, i64)> = sqlx::query_as(
        "SELECT extract(year FROM order_date)::int, count(*)
           FROM orders WHERE order_status <> 'Cancelled' GROUP BY 1",
    )
    .fetch_all(&mut *db)
    .await?;
    for (y, n) in orders {
        years.entry(y).or_default().0 = n as usize;
    }
    let lines: Vec<(i32, i32, Decimal, Decimal)> = sqlx::query_as(
        "SELECT extract(year FROM o.order_date)::int, l.quantity,
                l.unit_price, l.discount_pct
           FROM order_lines l JOIN orders o ON o.id = l.order_id
          WHERE o.order_status <> 'Cancelled'",
    )
    .fetch_all(&mut *db)
    .await?;
    for (y, q, p, d) in lines {
        years.entry(y).or_default().1 += line(q, p, d);
    }
    Ok(years)
}

/// Rows each V1 table should have lost on the way in, by the decisions.
fn set_aside(fixed: &[Fixed], table: &str) -> (usize, &'static str) {
    if table == "Users" {
        return (usize::MAX, "not loaded (D06)");
    }
    let n = fixed
        .iter()
        .filter(|f| f.table == table)
        .filter(|f| {
            f.now == "not loaded" || f.now.starts_with("merged into")
        })
        .count();
    match table {
        "Customers" => (n, "merged (D03)"),
        "QuoteLines" => (n, "not loaded (D04)"),
        _ => (n, ""),
    }
}

fn v2_table(v1: &str) -> Option<&'static str> {
    crate::load::TABLES
        .iter()
        .copied()
        .find(|t| v1_table(t) == v1)
}

/// `13531` as `13,531`.
fn n(x: usize) -> String {
    grouped(&x.to_string())
}

fn grouped(whole: &str) -> String {
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn money(d: Decimal) -> String {
    let s = format!("{:.2}", d.round_dp(2));
    let (whole, cents) = s.split_once('.').unwrap_or((&s, "00"));
    format!("${}.{cents}", grouped(whole))
}

/// `$18.0M`, rounded half up as the README's figures were.
fn millions(d: Decimal) -> String {
    let m = (d / Decimal::from(1_000_000)).round_dp_with_strategy(
        1,
        rust_decimal::RoundingStrategy::MidpointAwayFromZero,
    );
    format!("{m:.1}")
}

/// Check the rows in `db` against `access_counts` (V1's table, rows) and
/// the typed rows the load wrote.
pub async fn check(
    db: &mut PgConnection,
    access_counts: &[(String, usize)],
    v1: &V1,
    fixed: &[Fixed],
) -> sqlx::Result<Report> {
    let mut text = String::new();
    let mut bad = Vec::new();

    let _ = writeln!(text, "Rows: V1 by mdb-count, V2 by count(*)");
    let _ = writeln!(text, "  {:<19}{:>8}{:>8}", "table", "V1", "V2");
    let mut access_counts = access_counts.to_vec();
    access_counts.sort();
    for (table, want) in &access_counts {
        let want = *want;
        let (gone, why) = set_aside(fixed, table);
        let got = match v2_table(table) {
            Some(t) => {
                let sql = format!("SELECT count(*) FROM {t}");
                let n: i64 = sqlx::query_scalar(AssertSqlSafe(sql))
                    .fetch_one(&mut *db)
                    .await?;
                n as usize
            }
            None => 0,
        };
        let expect = if gone == usize::MAX { 0 } else { want - gone };
        let ok = if got == expect { "ok" } else { "no" };
        let _ = writeln!(
            text,
            "  {table:<19}{:>8}{:>8}  {ok}  {why}",
            n(want),
            n(got)
        );
        if got != expect {
            bad.push(format!(
                "{table}: {} in V1, {} in V2, {} expected",
                n(want),
                n(got),
                n(expect)
            ));
        }
    }

    let from_v1 = years_v1(v1);
    let from_db = years_db(db).await?;
    let _ = writeln!(
        text,
        "Orders not cancelled, and net sales, by year"
    );
    let _ = writeln!(
        text,
        "  year  orders  net sales from V1  in V2     published"
    );
    for &(year, orders, m) in PUBLISHED {
        let a = from_v1.get(&year).copied().unwrap_or_default();
        let b = from_db.get(&year).copied().unwrap_or_default();
        let same = a == b;
        let published = a.0 == orders && millions(a.1) == m;
        let _ = writeln!(
            text,
            "  {year}{:>8}{:>19}  {:<8}{:>5}  ${m}M  {}",
            n(a.0),
            money(a.1),
            if same { "same" } else { "differs" },
            n(orders),
            if published { "ok" } else { "no" }
        );
        if !same {
            bad.push(format!(
                "{year}: V1 {} orders, {}; V2 {}, {}",
                n(a.0),
                money(a.1),
                n(b.0),
                money(b.1)
            ));
        }
        if !published {
            bad.push(format!(
                "{year}: {} orders, ${}M; published {}, ${m}M",
                n(a.0),
                millions(a.1),
                n(orders)
            ));
        }
    }
    for y in from_v1.keys().chain(from_db.keys()) {
        if !PUBLISHED.iter().any(|p| p.0 == *y) {
            bad.push(format!(
                "{y}: orders in a year V1 never published"
            ));
        }
    }
    bad.dedup();
    Ok(Report {
        text,
        mismatches: bad,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mdb::Table;

    #[test]
    fn a_cancelled_order_counts_for_nothing() {
        let mut v1 = V1::default();
        let orders = "OrderID,OrderNumber,CustomerID,ContactID,RepID,\
QuoteID,CustomerPO,OrderDate,RequiredDate,ShipDate,OrderStatus,TaxRate,\
ShippingCost,ShipVia,TrackingNumber,Notes\n\
1,SO-2025-0001,1,,1,,,2025-03-01 00:00:00,,,Closed,0,0,,,\n\
2,SO-2025-0002,1,,1,,,2025-03-02 00:00:00,,,Cancelled,0,0,,,\n";
        let lines = "OrderLineID,OrderID,ProductID,LineDescription,\
Quantity,UnitPrice,DiscountPct,SerialNumbers\n\
1,1,1,,3,10.0000,0.05,\n2,2,1,,100,10.0000,0,\n";
        v1.add(&Table::from_csv("Orders", orders).unwrap()).unwrap();
        v1.add(&Table::from_csv("OrderLines", lines).unwrap())
            .unwrap();
        let years = years_v1(&v1);
        assert_eq!(years[&2025], (1, "28.50".parse().unwrap()));
    }

    #[test]
    fn published_millions_round_half_up() {
        assert_eq!(millions("17999458.31".parse().unwrap()), "18.0");
        assert_eq!(millions("20950000.00".parse().unwrap()), "21.0");
        assert_eq!(
            money("1234567.5".parse().unwrap()),
            "$1,234,567.50"
        );
    }
}
