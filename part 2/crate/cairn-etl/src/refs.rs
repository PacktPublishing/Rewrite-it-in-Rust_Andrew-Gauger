//! Every link between V1's tables, checked before Postgres sees a row.
//! V1 had no foreign keys on most of them (Chapter 6), so a link to a
//! row that is gone is common. Two kinds have a decided handling:
//!
//! - D04: a quote line whose quote was deleted is set aside, not loaded.
//! - D05: a return whose order does not exist keeps no order, and the
//!   routing sends it to Unknown Order.
//!
//! Any other broken link is refused, with its row, and nothing loads.

use crate::fix::Fixed;
use crate::row::Refused;
use crate::v1::V1;
use std::collections::HashSet;

fn ids<T>(rows: &[T], id: impl Fn(&T) -> i32) -> HashSet<i32> {
    rows.iter().map(id).collect()
}

struct Check<'a> {
    refused: &'a mut Vec<Refused>,
}

impl Check<'_> {
    /// Refuse the row if `to` is set and not in `set`.
    fn link(
        &mut self,
        table: &str,
        id: i32,
        column: &str,
        to: Option<i32>,
        set: &HashSet<i32>,
        target: &str,
    ) {
        if let Some(to) = to.filter(|t| !set.contains(t)) {
            self.refused.push(Refused {
                table: table.to_owned(),
                id: Some(id),
                column: column.to_owned(),
                value: to.to_string(),
                why: format!("no such {target}"),
            });
        }
    }
}

fn set_aside(table: &str, id: i32, column: &str, was: i32) -> Fixed {
    Fixed {
        rule: "D04",
        table: table.to_owned(),
        id: Some(id),
        column: column.to_owned(),
        was: was.to_string(),
        now: "not loaded".to_owned(),
    }
}

/// Apply D04 and D05 to `v1`, and refuse every other broken link.
pub fn check(v1: &mut V1) -> Vec<Fixed> {
    let reps = ids(&v1.reps, |r| r.id);
    let customers = ids(&v1.customers, |c| c.id);
    let contacts = ids(&v1.contacts, |c| c.id);
    let products = ids(&v1.products, |p| p.id);
    let quotes = ids(&v1.quotes, |q| q.id);
    let orders = ids(&v1.orders, |o| o.id);
    let mut fixed = Vec::new();

    // D04
    v1.quote_lines.retain(|l| {
        let keep = quotes.contains(&l.quote_id);
        if !keep {
            fixed.push(set_aside(
                "QuoteLines",
                l.id,
                "QuoteID",
                l.quote_id,
            ));
        }
        keep
    });
    // D05
    for r in &mut v1.rmas {
        if let Some(o) = r.order_id.filter(|o| !orders.contains(o)) {
            fixed.push(Fixed {
                rule: "D05",
                table: "RMAs".to_owned(),
                id: Some(r.id),
                column: "OrderID".to_owned(),
                was: o.to_string(),
                now: String::new(),
            });
            r.order_id = None;
        }
    }

    let mut c = Check {
        refused: &mut v1.refused,
    };
    for x in &v1.customers {
        c.link(
            "Customers",
            x.id,
            "AssignedRepID",
            x.assigned_rep_id,
            &reps,
            "rep",
        );
    }
    for x in &v1.contacts {
        c.link(
            "Contacts",
            x.id,
            "CustomerID",
            Some(x.customer_id),
            &customers,
            "customer",
        );
    }
    for x in &v1.quotes {
        c.link(
            "Quotes",
            x.id,
            "CustomerID",
            Some(x.customer_id),
            &customers,
            "customer",
        );
        c.link(
            "Quotes",
            x.id,
            "ContactID",
            x.contact_id,
            &contacts,
            "contact",
        );
        c.link("Quotes", x.id, "RepID", Some(x.rep_id), &reps, "rep");
    }
    for x in &v1.quote_lines {
        c.link(
            "QuoteLines",
            x.id,
            "ProductID",
            Some(x.product_id),
            &products,
            "product",
        );
    }
    for x in &v1.orders {
        c.link(
            "Orders",
            x.id,
            "CustomerID",
            Some(x.customer_id),
            &customers,
            "customer",
        );
        c.link(
            "Orders",
            x.id,
            "ContactID",
            x.contact_id,
            &contacts,
            "contact",
        );
        c.link("Orders", x.id, "RepID", Some(x.rep_id), &reps, "rep");
        c.link(
            "Orders", x.id, "QuoteID", x.quote_id, &quotes, "quote",
        );
    }
    for x in &v1.order_lines {
        c.link(
            "OrderLines",
            x.id,
            "OrderID",
            Some(x.order_id),
            &orders,
            "order",
        );
        c.link(
            "OrderLines",
            x.id,
            "ProductID",
            Some(x.product_id),
            &products,
            "product",
        );
    }
    for x in &v1.payments {
        c.link(
            "Payments",
            x.id,
            "OrderID",
            Some(x.order_id),
            &orders,
            "order",
        );
        c.link(
            "Payments",
            x.id,
            "ReceivedByRepID",
            x.received_by_rep_id,
            &reps,
            "rep",
        );
    }
    for x in &v1.activities {
        c.link(
            "Activities",
            x.id,
            "CustomerID",
            Some(x.customer_id),
            &customers,
            "customer",
        );
        c.link(
            "Activities",
            x.id,
            "ContactID",
            x.contact_id,
            &contacts,
            "contact",
        );
        c.link("Activities", x.id, "RepID", x.rep_id, &reps, "rep");
    }
    for x in &v1.messages {
        c.link(
            "PhoneMessages",
            x.id,
            "ForRepID",
            x.for_rep_id,
            &reps,
            "rep",
        );
        c.link(
            "PhoneMessages",
            x.id,
            "TakenByRepID",
            x.taken_by_rep_id,
            &reps,
            "rep",
        );
        c.link(
            "PhoneMessages",
            x.id,
            "CustomerID",
            x.customer_id,
            &customers,
            "customer",
        );
    }
    for x in &v1.rmas {
        c.link(
            "RMAs",
            x.id,
            "CustomerID",
            Some(x.customer_id),
            &customers,
            "customer",
        );
        c.link(
            "RMAs",
            x.id,
            "ProductID",
            x.product_id,
            &products,
            "product",
        );
        c.link(
            "RMAs",
            x.id,
            "OpenedByRepID",
            x.opened_by_rep_id,
            &reps,
            "rep",
        );
    }
    for x in &v1.calls {
        c.link(
            "ManufacturerOrders",
            x.id,
            "OrderID",
            Some(x.order_id),
            &orders,
            "order",
        );
    }
    fixed
}
