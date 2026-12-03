//! The reconciliation (Chapter 15): every order the manufacturer
//! holds, against every call either system logged. V2's calls carry
//! a correlation ID, so its orders match by ID. V1's carry none, so
//! they match by sales order and the number V1 was given.
//!
//! A sales order is listed when the manufacturer holds an order that
//! no system logged, holds more than one, or was sent by both
//! systems, or when a system logged a number the manufacturer does
//! not hold.
//! No system sends live until the list is empty, or every line on it
//! is explained.

use super::compare::wrap;
use crate::manufacturer::Held;
use serde::Serialize;
use sqlx::PgPool;
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

/// Which system made a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum System {
    V1,
    V2,
}

/// One call a system logged, in `manufacturer_orders`.
#[derive(Debug, Clone)]
pub struct Logged {
    pub system: System,
    /// The sales order: the PO the manufacturer was sent.
    pub order: String,
    /// V2's correlation ID. V1 sent none.
    pub correlation_id: Option<Uuid>,
    /// The number the call was given, if it heard one.
    pub mfr_order_id: Option<String>,
}

/// One sales order that does not reconcile.
#[derive(Debug, Serialize)]
pub struct Line {
    pub order: String,
    /// What the manufacturer holds for it.
    pub held: Vec<String>,
    /// What each system logged: `V1 MFR-200003`.
    pub logged: Vec<String>,
    /// What it holds that no system logged.
    pub unlogged: Vec<String>,
    /// Why it is listed.
    pub why: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Reconciliation {
    pub company: String,
    pub manufacturer: String,
    pub held: usize,
    pub v1_calls: usize,
    pub v2_calls: usize,
    /// Sales orders the manufacturer holds anything for.
    pub orders: usize,
    pub reconciled: usize,
    /// How many lines are of each shape: "held 2, logged 1".
    pub shapes: Vec<(String, usize)>,
    pub unlogged: usize,
    pub lines: Vec<Line>,
}

/// Every call either system logged, with its sales order.
pub async fn logged(pool: &PgPool) -> sqlx::Result<Vec<Logged>> {
    let rows = sqlx::query!(
        r#"SELECT o.order_number AS "order!", m.v1_request_id,
                  m.correlation_id, m.manufacturer_ref
             FROM manufacturer_orders m
             JOIN orders o ON o.id = m.order_id
            ORDER BY m.id"#
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Logged {
            system: match r.v1_request_id {
                Some(_) => System::V1,
                None => System::V2,
            },
            order: r.order,
            correlation_id: r.correlation_id,
            mfr_order_id: r.manufacturer_ref,
        })
        .collect())
}

/// The manufacturer's orders against the calls.
pub fn reconcile(
    company: &str,
    manufacturer: &str,
    held: &[Held],
    logged: &[Logged],
) -> Reconciliation {
    #[derive(Default)]
    struct Order<'a> {
        held: Vec<&'a Held>,
        calls: Vec<&'a Logged>,
    }
    let mut by_order: BTreeMap<&str, Order> = BTreeMap::new();
    for h in held {
        let po = h.dealer_po.as_deref().unwrap_or("(no PO)");
        by_order.entry(po).or_default().held.push(h);
    }
    for l in logged {
        by_order.entry(&l.order).or_default().calls.push(l);
    }
    let v2_ids: HashSet<Uuid> =
        logged.iter().filter_map(|l| l.correlation_id).collect();

    let mut lines = Vec::new();
    let mut orders = 0;
    for (po, o) in &by_order {
        if o.held.is_empty()
            && o.calls.iter().all(|c| c.mfr_order_id.is_none())
        {
            continue; // sent, and nothing placed: a 500, say
        }
        orders += 1;
        let numbers: HashSet<&str> = o
            .calls
            .iter()
            .filter_map(|c| c.mfr_order_id.as_deref())
            .collect();
        // V2's by correlation ID; V1's by the number it was given.
        let is_logged = |h: &Held| match h.correlation_id {
            Some(id) => v2_ids.contains(&id),
            None => numbers.contains(h.mfr_order_id.as_str()),
        };
        let unlogged: Vec<String> = o
            .held
            .iter()
            .filter(|h| !is_logged(h))
            .map(|h| h.mfr_order_id.clone())
            .collect();
        let not_held: Vec<&str> = numbers
            .iter()
            .filter(|n| !o.held.iter().any(|h| h.mfr_order_id == **n))
            .copied()
            .collect();
        let both = o.calls.iter().any(|c| c.system == System::V1)
            && o.calls.iter().any(|c| c.system == System::V2);

        let mut why = Vec::new();
        if o.held.len() > 1 {
            why.push(format!("{} orders for one sale", o.held.len()));
        }
        if !unlogged.is_empty() {
            why.push(format!(
                "nobody logged {}",
                unlogged.join(", ")
            ));
        }
        if both {
            why.push("sent by V1 and by V2".into());
        }
        if !not_held.is_empty() {
            why.push(format!(
                "logged, not held: {}",
                not_held.join(", ")
            ));
        }
        if why.is_empty() {
            continue;
        }
        let mut logged: Vec<String> = o
            .calls
            .iter()
            .filter_map(|c| {
                let n = c.mfr_order_id.as_deref()?;
                Some(format!("{:?} {n}", c.system))
            })
            .collect();
        logged.dedup();
        lines.push(Line {
            order: po.to_string(),
            held: o
                .held
                .iter()
                .map(|h| h.mfr_order_id.clone())
                .collect(),
            logged,
            unlogged,
            why,
        });
    }

    let mut shapes: BTreeMap<String, usize> = BTreeMap::new();
    for l in &lines {
        let shape = format!(
            "held {}, logged {}",
            l.held.len(),
            l.held.len() - l.unlogged.len()
        );
        *shapes.entry(shape).or_default() += 1;
    }
    let mut shapes: Vec<(String, usize)> =
        shapes.into_iter().collect();
    shapes.sort_by_key(|s| std::cmp::Reverse(s.1));
    let count =
        |s: System| logged.iter().filter(|l| l.system == s).count();
    Reconciliation {
        company: company.into(),
        manufacturer: manufacturer.into(),
        held: held.len(),
        v1_calls: count(System::V1),
        v2_calls: count(System::V2),
        orders,
        reconciled: orders - lines.len(),
        shapes,
        unlogged: lines.iter().map(|l| l.unlogged.len()).sum(),
        lines,
    }
}

impl Reconciliation {
    /// Nothing to explain.
    pub fn ok(&self) -> bool {
        self.lines.is_empty()
    }

    /// The console report: every line at most 70 columns.
    pub fn text(&self) -> String {
        let mut out = vec![
            "Reconciliation: the manufacturer against V1 and V2"
                .into(),
        ];
        out.extend(wrap(
            &format!(
                "manufacturer {}, {} orders",
                self.manufacturer, self.held
            ),
            70,
            4,
        ));
        out.push(format!(
            "calls logged: V1 {}, V2 {}",
            self.v1_calls, self.v2_calls
        ));
        out.push(format!(
            "sales orders placed {}; reconcile {}; do not {}",
            self.orders,
            self.reconciled,
            self.lines.len()
        ));
        for (shape, n) in &self.shapes {
            out.push(format!("  {n:>5}  {shape}"));
        }
        if !self.lines.is_empty() {
            out.push(format!(
                "manufacturer orders no system logged: {}",
                self.unlogged
            ));
        }
        for l in &self.lines {
            out.push(String::new());
            out.extend(wrap(
                &format!("{}  held {}", l.order, l.held.join(", ")),
                70,
                4,
            ));
            let logged = if l.logged.is_empty() {
                "nothing logged".to_string()
            } else {
                format!("logged {}", l.logged.join(", "))
            };
            for text in [logged, l.why.join("; ")] {
                out.extend(
                    wrap(&text, 66, 0)
                        .into_iter()
                        .map(|s| format!("    {s}")),
                );
            }
        }
        out.push(String::new());
        out.push(match self.lines.len() {
            0 => {
                "Every order the manufacturer holds was logged once."
                    .into()
            }
            1 => "1 sales order to explain.".into(),
            n => format!("{n} sales orders to explain."),
        });
        out.join("\n") + "\n"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(n: &str, po: &str, id: Option<Uuid>) -> Held {
        Held {
            mfr_order_id: n.into(),
            received_at: String::new(),
            correlation_id: id,
            dealer_po: Some(po.into()),
            customer: None,
            lines: Vec::new(),
        }
    }

    fn call(
        s: System,
        po: &str,
        id: Option<Uuid>,
        n: &str,
    ) -> Logged {
        Logged {
            system: s,
            order: po.into(),
            correlation_id: id,
            mfr_order_id: (!n.is_empty()).then(|| n.into()),
        }
    }

    #[test]
    fn one_order_logged_once_reconciles() {
        let id = Uuid::new_v4();
        let r = reconcile(
            "Cairn",
            "mock",
            &[
                held("MFR-1", "SO-1", None),
                held("MFR-2", "SO-2", Some(id)),
            ],
            &[
                call(System::V1, "SO-1", None, "MFR-1"),
                call(System::V2, "SO-2", Some(id), ""),
            ],
        );
        assert!(r.ok(), "{}", r.text());
        assert_eq!((r.orders, r.reconciled), (2, 2));
    }

    #[test]
    fn a_silent_resend_is_two_orders_and_one_log_line() {
        let r = reconcile(
            "Cairn",
            "mock",
            &[
                held("MFR-2", "SO-1", None),
                held("MFR-3", "SO-1", None),
            ],
            &[call(System::V1, "SO-1", None, "MFR-3")],
        );
        let l = &r.lines[0];
        assert_eq!(l.unlogged, ["MFR-2"]);
        assert_eq!(
            l.why,
            ["2 orders for one sale", "nobody logged MFR-2"]
        );
    }

    #[test]
    fn both_systems_sending_one_sale_is_listed() {
        let id = Uuid::new_v4();
        let r = reconcile(
            "Cairn",
            "mock",
            &[
                held("MFR-1", "SO-1", None),
                held("MFR-2", "SO-1", Some(id)),
            ],
            &[
                call(System::V1, "SO-1", None, "MFR-1"),
                call(System::V2, "SO-1", Some(id), "MFR-2"),
            ],
        );
        assert!(r.lines[0]
            .why
            .contains(&"sent by V1 and by V2".into()));
        assert!(r.lines[0].unlogged.is_empty());
    }

    #[test]
    fn the_text_fits_the_page() {
        let r = reconcile(
            "Cairn",
            "http://127.0.0.1:8766/orders",
            &[
                held("MFR-2", "SO-1", None),
                held("MFR-3", "SO-1", None),
            ],
            &[call(System::V1, "SO-1", None, "")],
        );
        for line in r.text().lines() {
            assert!(line.len() <= 70, "{line}");
        }
    }
}
