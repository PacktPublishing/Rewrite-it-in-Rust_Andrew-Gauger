//! The manufacturer's side of ten years (Decision 4). History holds
//! V1's log of its calls, not the manufacturer's orders, so the
//! ledger is written from the log by the mock's own rules:
//!
//! - an answer of 201 is an order, with the number V1 logged;
//! - a call with no answer is an order too: the mock's drop and slow
//!   modes create the order before the connection fails;
//! - any other answer (a 500) created nothing.
//!
//! The manufacturer numbers orders as they arrive, so the orders V1
//! never heard about take the numbers between the ones it logged.
//! The build checks that: every number V1 logged must be the one the
//! rules give its call, or there is no ledger.
//!
//! The file is the one `mock-manufacturer --ledger` reads and writes.

use crate::v1::ManufacturerCall;
use serde_json::{json, Value};

/// The ledger, and what it was built from.
pub struct Ledger {
    /// The mock's entries, oldest first.
    pub entries: Vec<Value>,
    pub calls: usize,
    /// Answered 201: orders V1 has the number of.
    pub logged: usize,
    /// No answer: orders V1 never got a number for.
    pub unlogged: usize,
    /// Any other answer: no order.
    pub refused: usize,
    pub first: u32,
    pub last: u32,
}

/// Builds the ledger from V1's calls. Refuses if the numbers V1
/// logged do not follow the rules.
pub fn from_history(
    calls: &[ManufacturerCall],
) -> Result<Ledger, String> {
    let mut calls: Vec<&ManufacturerCall> = calls.iter().collect();
    // MfrRequestID is the order V1 made the calls in.
    calls.sort_by_key(|c| c.id);
    let first = first_number(&calls)?;
    let mut next = first;
    let mut ledger = Ledger {
        entries: Vec::new(),
        calls: calls.len(),
        logged: 0,
        unlogged: 0,
        refused: 0,
        first,
        last: first,
    };
    for c in calls {
        match (c.http_status, c.manufacturer_ref.as_deref()) {
            (Some(201), Some(logged)) => {
                if number(logged) != Some(next) {
                    return Err(format!(
                        "request {}: V1 logged {logged}, the rules \
                         give MFR-{next}",
                        c.id
                    ));
                }
                ledger.logged += 1;
            }
            (None, None) => ledger.unlogged += 1,
            (Some(201), None) => {
                return Err(format!(
                    "request {}: a 201 with no number",
                    c.id
                ))
            }
            (_, _) => {
                ledger.refused += 1;
                continue;
            }
        }
        ledger.entries.push(entry(c, next)?);
        ledger.last = next;
        next += 1;
    }
    Ok(ledger)
}

/// The number of the first order: the first number V1 logged, less
/// the orders before it that it never heard about.
fn first_number(calls: &[&ManufacturerCall]) -> Result<u32, String> {
    let mut unheard = 0;
    for c in calls {
        match (c.http_status, c.manufacturer_ref.as_deref()) {
            (Some(201), Some(n)) => {
                return number(n)
                    .map(|n| n - unheard)
                    .ok_or(format!("request {}: number {n}", c.id))
            }
            (None, None) => unheard += 1,
            _ => {}
        }
    }
    Err("V1 never logged a manufacturer number".into())
}

fn number(mfr_order_id: &str) -> Option<u32> {
    mfr_order_id.strip_prefix("MFR-")?.parse().ok()
}

/// One order, as the mock writes it: what the manufacturer reads from
/// the request, and the request byte for byte.
fn entry(c: &ManufacturerCall, n: u32) -> Result<Value, String> {
    let raw = c
        .request_body
        .as_deref()
        .ok_or(format!("request {}: no body", c.id))?;
    let req: Value = serde_json::from_str(raw)
        .map_err(|e| format!("request {}: {e}", c.id))?;
    let received = c.sent_at.as_deref().map(|s| s.replace(' ', "T"));
    let lines: Vec<Value> = req["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|l| json!({"sku": l["sku"], "qty": l["qty"]}))
        .collect();
    Ok(json!({
        "mfrOrderId": format!("MFR-{n}"),
        "receivedAt": received,
        "correlationId": null,
        "dealerPo": req["po"],
        "customer": req["shipTo"]["name"],
        "lines": lines,
        "rawRequest": raw,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(
        id: i32,
        status: Option<i32>,
        n: Option<&str>,
    ) -> ManufacturerCall {
        ManufacturerCall {
            id,
            order_id: id,
            attempt: 1,
            sent_at: Some("2026-10-09 16:42:00".into()),
            sent_by_user_id: None,
            request_body: Some(
                format!(
                    r#"{{"po":"SO-{id}","shipTo":{{"name":"A"}},"#,
                ) + r#""lines":[]}"#,
            ),
            http_status: status,
            response_body: None,
            error_text: None,
            manufacturer_ref: n.map(String::from),
        }
    }

    #[test]
    fn an_unanswered_call_takes_the_number_between() {
        let calls = [
            call(1, None, None),
            call(2, Some(201), Some("MFR-101")),
            call(3, Some(500), None),
            call(4, None, None),
            call(5, Some(201), Some("MFR-103")),
        ];
        let l = from_history(&calls).unwrap();
        let ids: Vec<&str> = l
            .entries
            .iter()
            .map(|e| e["mfrOrderId"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["MFR-100", "MFR-101", "MFR-102", "MFR-103"]);
        assert_eq!((l.logged, l.unlogged, l.refused), (2, 2, 1));
        assert_eq!(l.entries[2]["dealerPo"], "SO-4");
    }

    #[test]
    fn a_number_out_of_place_is_refused() {
        let calls = [
            call(1, Some(201), Some("MFR-100")),
            call(2, Some(201), Some("MFR-102")),
        ];
        let e = from_history(&calls).err().unwrap();
        assert_eq!(
            e,
            "request 2: V1 logged MFR-102, the rules give MFR-101"
        );
    }
}
