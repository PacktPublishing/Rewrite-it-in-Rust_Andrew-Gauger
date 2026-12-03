//! Writing the typed rows into V2's Postgres: every table in one
//! transaction, IDs kept, through the migrated schema with all its
//! constraints. Either the whole history loads or none of it does.
//!
//! Each table goes in with `COPY`. The rows were typed on the way out of
//! Access; Postgres checks them again on the way in, and a row either
//! side refuses stops the load with its table and line.

use crate::check::{self, Report};
use crate::fix::Fixed;
use crate::v1::V1;
use cairn_core::rma::Reason;
use serde_json::json;
use sqlx::postgres::PgConnection;
use sqlx::{AssertSqlSafe, Connection, Executor};
use std::fmt::Display;
use std::time::{Duration, Instant};

/// V1 stored times with no zone, as the office clock read them. The
/// import reads them in Cairn's own zone.
pub const V1_TIME_ZONE: &str = "America/Los_Angeles";

/// Every table the load writes, in the order foreign keys need.
pub const TABLES: &[&str] = &[
    "company_info",
    "sales_reps",
    "customers",
    "contacts",
    "products",
    "quotes",
    "quote_lines",
    "orders",
    "order_lines",
    "payments",
    "activities",
    "phone_messages",
    "rmas",
    "manufacturer_orders",
];

/// What came from where: written into each table's audit row.
pub struct Source {
    pub file: String,
    pub sha256: String,
    pub mdbtools: String,
}

pub struct Loaded {
    pub table: &'static str,
    pub rows: usize,
    pub took: Duration,
}

type Cells = Vec<Option<String>>;

fn v(x: impl Display) -> Option<String> {
    Some(x.to_string())
}

fn o<T: Display>(x: &Option<T>) -> Option<String> {
    x.as_ref().map(ToString::to_string)
}

/// One row as COPY's CSV: a missing value is an empty unquoted field
/// (NULL), and every present one is quoted, so an empty string stays
/// an empty string.
fn line(buf: &mut String, cells: &Cells) {
    for (i, c) in cells.iter().enumerate() {
        if i > 0 {
            buf.push(',');
        }
        if let Some(s) = c {
            buf.push('"');
            buf.push_str(&s.replace('"', "\"\""));
            buf.push('"');
        }
    }
    buf.push('\n');
}

async fn copy(
    db: &mut PgConnection,
    table: &'static str,
    columns: &[&str],
    rows: impl Iterator<Item = Cells>,
) -> Result<Loaded, sqlx::Error> {
    let start = Instant::now();
    let mut buf = String::new();
    let mut n = 0;
    for cells in rows {
        line(&mut buf, &cells);
        n += 1;
    }
    let sql = format!(
        "COPY {table} ({}) FROM STDIN (FORMAT csv)",
        columns.join(", ")
    );
    let mut copy = db.copy_in_raw(&sql).await?;
    copy.send(buf.into_bytes()).await?;
    copy.finish().await?;
    Ok(Loaded {
        table,
        rows: n,
        took: start.elapsed(),
    })
}

/// A statement built from this file's own names, never from V1's data.
async fn run(db: &mut PgConnection, sql: String) -> sqlx::Result<()> {
    sqlx::raw_sql(AssertSqlSafe(sql)).execute(db).await?;
    Ok(())
}

fn reason(r: Reason) -> &'static str {
    match r {
        Reason::DeadOnArrival => "Dead on Arrival",
        Reason::FailedInWarranty => "Failed in Warranty",
        Reason::DamagedInShipping => "Damaged in Shipping",
        Reason::WrongItemShipped => "Wrong Item Shipped",
        Reason::IntermittentFault => "Intermittent Fault",
        Reason::CustomerDamage => "Customer Damage",
    }
}

/// Load `v1` into the database at `url`, replacing whatever an earlier
/// night's load left there. `fixed` is every value the fixes changed.
/// What a load came to. A load whose check fails is rolled back.
pub enum Outcome {
    Committed(Vec<Loaded>, Report),
    RolledBack(Vec<Loaded>, Report),
}

pub async fn load(
    url: &str,
    v1: &V1,
    fixed: &[Fixed],
    source: &Source,
    access_counts: &[(String, usize)],
) -> Result<Outcome, sqlx::Error> {
    let mut db = PgConnection::connect(url).await?;
    let mut tx = db.begin().await?;
    run(&mut tx, format!("SET LOCAL TimeZone = '{V1_TIME_ZONE}'"))
        .await?;
    // Shadow mode means nobody writes to V2 until cutover, so the
    // previous night's copy holds nothing worth keeping. Sessions go
    // with it: a rep signs in again.
    run(
        &mut tx,
        format!(
            "TRUNCATE {}, users, audit_log, document_counters \
             RESTART IDENTITY",
            TABLES.join(", ")
        ),
    )
    .await?;
    // One audit row per table, below, instead of 264,000.
    for t in TABLES {
        run(
            &mut tx,
            format!("ALTER TABLE {t} DISABLE TRIGGER audit"),
        )
        .await?;
    }

    let rep_of_user: std::collections::HashMap<i32, i32> = v1
        .users
        .iter()
        .filter_map(|u| u.rep_id.map(|r| (u.id, r)))
        .collect();

    let mut done = Vec::new();
    done.push(
        copy(
            &mut tx,
            "company_info",
            &[
                "id",
                "company_name",
                "address1",
                "address2",
                "city",
                "state",
                "zip",
                "country",
                "phone",
                "email",
                "website",
                "default_tax_rate",
                "quote_terms",
                "receipt_footer",
                "manufacturer_api_url",
            ],
            v1.company.iter().map(|c| {
                vec![
                    v(c.id),
                    v(&c.company_name),
                    o(&c.address1),
                    o(&c.address2),
                    o(&c.city),
                    o(&c.state),
                    o(&c.zip),
                    o(&c.country),
                    o(&c.phone),
                    o(&c.email),
                    o(&c.website),
                    v(c.default_tax_rate),
                    o(&c.quote_terms),
                    o(&c.receipt_footer),
                    o(&c.manufacturer_api_url),
                ]
            }),
        )
        .await?,
    );
    done.push(
        copy(
            &mut tx,
            "sales_reps",
            &[
                "id",
                "first_name",
                "last_name",
                "title",
                "email",
                "phone",
                "extension",
                "commission_rate",
                "hire_date",
                "active",
                "entra_upn",
            ],
            v1.reps.iter().map(|r| {
                vec![
                    v(r.id),
                    v(&r.first_name),
                    v(&r.last_name),
                    o(&r.title),
                    o(&r.email),
                    o(&r.phone),
                    o(&r.extension),
                    v(r.commission_rate),
                    o(&r.hire_date),
                    v(r.active),
                    o(&r.entra_upn),
                ]
            }),
        )
        .await?,
    );
    done.push(
        copy(
            &mut tx,
            "customers",
            &[
                "id",
                "company_name",
                "industry",
                "phone",
                "email",
                "website",
                "bill_address",
                "bill_city",
                "bill_state",
                "bill_zip",
                "bill_country",
                "ship_address",
                "ship_city",
                "ship_state",
                "ship_zip",
                "ship_country",
                "assigned_rep_id",
                "payment_terms",
                "tax_exempt",
                "customer_status",
                "customer_since",
                "notes",
            ],
            v1.customers.iter().map(|c| {
                vec![
                    v(c.id),
                    v(&c.company_name),
                    o(&c.industry),
                    o(&c.phone),
                    o(&c.email),
                    o(&c.website),
                    o(&c.bill.address),
                    o(&c.bill.city),
                    o(&c.bill.state),
                    o(&c.bill.zip),
                    o(&c.bill.country),
                    o(&c.ship.address),
                    o(&c.ship.city),
                    o(&c.ship.state),
                    o(&c.ship.zip),
                    o(&c.ship.country),
                    o(&c.assigned_rep_id),
                    o(&c.payment_terms),
                    v(c.tax_exempt),
                    v(c.status),
                    o(&c.customer_since),
                    o(&c.notes),
                ]
            }),
        )
        .await?,
    );
    done.push(
        copy(
            &mut tx,
            "contacts",
            &[
                "id",
                "customer_id",
                "first_name",
                "last_name",
                "title",
                "email",
                "phone",
                "mobile",
                "is_primary",
                "notes",
            ],
            v1.contacts.iter().map(|c| {
                vec![
                    v(c.id),
                    v(c.customer_id),
                    o(&c.first_name),
                    o(&c.last_name),
                    o(&c.title),
                    o(&c.email),
                    o(&c.phone),
                    o(&c.mobile),
                    v(c.is_primary),
                    o(&c.notes),
                ]
            }),
        )
        .await?,
    );
    done.push(
        copy(
            &mut tx,
            "products",
            &[
                "id",
                "sku",
                "product_name",
                "category",
                "description",
                "unit_price",
                "unit_cost",
                "firmware_version",
                "lead_time_days",
                "active",
            ],
            v1.products.iter().map(|p| {
                vec![
                    v(p.id),
                    v(&p.sku),
                    v(&p.product_name),
                    o(&p.category),
                    o(&p.description),
                    v(p.unit_price),
                    o(&p.unit_cost),
                    o(&p.firmware_version),
                    o(&p.lead_time_days),
                    v(p.active),
                ]
            }),
        )
        .await?,
    );
    done.push(
        copy(
            &mut tx,
            "quotes",
            &[
                "id",
                "quote_number",
                "customer_id",
                "contact_id",
                "rep_id",
                "quote_date",
                "valid_until",
                "quote_status",
                "tax_rate",
                "shipping_cost",
                "terms",
                "notes",
            ],
            v1.quotes.iter().map(|q| {
                vec![
                    v(q.id),
                    v(&q.number),
                    v(q.customer_id),
                    o(&q.contact_id),
                    v(q.rep_id),
                    v(q.quote_date),
                    o(&q.valid_until),
                    v(q.status),
                    v(q.tax_rate),
                    v(q.shipping_cost),
                    o(&q.terms),
                    o(&q.notes),
                ]
            }),
        )
        .await?,
    );
    done.push(
        copy(
            &mut tx,
            "quote_lines",
            &[
                "id",
                "quote_id",
                "product_id",
                "line_description",
                "quantity",
                "unit_price",
                "discount_pct",
            ],
            v1.quote_lines.iter().map(|l| {
                vec![
                    v(l.id),
                    v(l.quote_id),
                    v(l.product_id),
                    o(&l.description),
                    v(l.quantity),
                    v(l.unit_price),
                    v(l.discount_pct),
                ]
            }),
        )
        .await?,
    );
    done.push(
        copy(
            &mut tx,
            "orders",
            &[
                "id",
                "order_number",
                "customer_id",
                "contact_id",
                "rep_id",
                "quote_id",
                "customer_po",
                "order_date",
                "required_date",
                "ship_date",
                "order_status",
                "tax_rate",
                "shipping_cost",
                "ship_via",
                "tracking_number",
                "notes",
            ],
            v1.orders.iter().map(|r| {
                vec![
                    v(r.id),
                    v(&r.number),
                    v(r.customer_id),
                    o(&r.contact_id),
                    v(r.rep_id),
                    o(&r.quote_id),
                    o(&r.customer_po),
                    v(r.order_date),
                    o(&r.required_date),
                    o(&r.ship_date),
                    v(r.status),
                    v(r.tax_rate),
                    v(r.shipping_cost),
                    o(&r.ship_via),
                    o(&r.tracking_number),
                    o(&r.notes),
                ]
            }),
        )
        .await?,
    );
    done.push(
        copy(
            &mut tx,
            "order_lines",
            &[
                "id",
                "order_id",
                "product_id",
                "line_description",
                "quantity",
                "unit_price",
                "discount_pct",
                "serial_numbers",
            ],
            v1.order_lines.iter().map(|l| {
                vec![
                    v(l.id),
                    v(l.order_id),
                    v(l.product_id),
                    o(&l.description),
                    v(l.quantity),
                    v(l.unit_price),
                    v(l.discount_pct),
                    o(&l.serial_numbers),
                ]
            }),
        )
        .await?,
    );
    done.push(
        copy(
            &mut tx,
            "payments",
            &[
                "id",
                "order_id",
                "payment_date",
                "amount",
                "payment_method",
                "payment_ref",
                "received_by_rep_id",
                "notes",
            ],
            v1.payments.iter().map(|p| {
                vec![
                    v(p.id),
                    v(p.order_id),
                    v(p.payment_date),
                    v(p.amount),
                    o(&p.method),
                    o(&p.reference),
                    o(&p.received_by_rep_id),
                    o(&p.notes),
                ]
            }),
        )
        .await?,
    );
    done.push(
        copy(
            &mut tx,
            "activities",
            &[
                "id",
                "customer_id",
                "contact_id",
                "rep_id",
                "activity_date",
                "activity_type",
                "subject",
                "details",
                "follow_up_date",
                "completed",
            ],
            v1.activities.iter().map(|a| {
                vec![
                    v(a.id),
                    v(a.customer_id),
                    o(&a.contact_id),
                    o(&a.rep_id),
                    v(&a.activity_date),
                    o(&a.activity_type),
                    o(&a.subject),
                    o(&a.details),
                    o(&a.follow_up_date),
                    v(a.completed),
                ]
            }),
        )
        .await?,
    );
    done.push(
        copy(
            &mut tx,
            "phone_messages",
            &[
                "id",
                "received_at",
                "for_rep_id",
                "taken_by_rep_id",
                "customer_id",
                "caller_name",
                "caller_company",
                "caller_phone",
                "message",
                "urgent",
                "please_call_back",
                "will_call_again",
                "message_status",
                "returned_at",
                "return_notes",
            ],
            v1.messages.iter().map(|m| {
                vec![
                    v(m.id),
                    v(&m.received_at),
                    o(&m.for_rep_id),
                    o(&m.taken_by_rep_id),
                    o(&m.customer_id),
                    o(&m.caller_name),
                    o(&m.caller_company),
                    o(&m.caller_phone),
                    o(&m.message),
                    v(m.urgent),
                    v(m.please_call_back),
                    v(m.will_call_again),
                    v(&m.status),
                    o(&m.returned_at),
                    o(&m.return_notes),
                ]
            }),
        )
        .await?,
    );
    done.push(
        copy(
            &mut tx,
            "rmas",
            &[
                "id",
                "rma_number",
                "customer_id",
                "order_id",
                "product_id",
                "serial_number",
                "opened_date",
                "opened_by_rep_id",
                "reason",
                "extended_warranty",
                "description",
                "rma_status",
                "disposition",
                "manufacturer_ref",
                "closed_date",
            ],
            v1.rmas.iter().map(|r| {
                vec![
                    v(r.id),
                    v(&r.number),
                    v(r.customer_id),
                    o(&r.order_id),
                    o(&r.product_id),
                    o(&r.serial_number),
                    v(r.opened_date),
                    o(&r.opened_by_rep_id),
                    v(reason(r.reason)),
                    v(r.extended_warranty),
                    o(&r.description),
                    v(&r.status),
                    o(&r.disposition),
                    o(&r.manufacturer_ref),
                    o(&r.closed_date),
                ]
            }),
        )
        .await?,
    );
    done.push(
        copy(
            &mut tx,
            "manufacturer_orders",
            &[
                "id",
                "order_id",
                "v1_request_id",
                "attempt",
                "sent_at",
                "sent_by_rep_id",
                "request_body",
                "http_status",
                "response_body",
                "error_text",
                "manufacturer_ref",
            ],
            v1.calls.iter().map(|c| {
                let rep = c
                    .sent_by_user_id
                    .and_then(|u| rep_of_user.get(&u).copied());
                vec![
                    v(c.id),
                    v(c.order_id),
                    v(c.id),
                    v(c.attempt),
                    o(&c.sent_at),
                    o(&rep),
                    o(&c.request_body),
                    o(&c.http_status),
                    o(&c.response_body),
                    o(&c.error_text),
                    o(&c.manufacturer_ref),
                ]
            }),
        )
        .await?,
    );

    // The next ID after V1's highest, and the next document number
    // after each year's highest, so V2's first order does not collide.
    for t in TABLES {
        run(
            &mut tx,
            format!(
                "SELECT setval(pg_get_serial_sequence('{t}', 'id'), \
                 GREATEST((SELECT max(id) FROM {t}), 1))"
            ),
        )
        .await?;
    }
    tx.execute(
        "INSERT INTO document_counters (prefix, year, last_number)
         SELECT split_part(n, '-', 1), split_part(n, '-', 2)::int,
                max(split_part(n, '-', 3)::int)
           FROM (SELECT order_number FROM orders
                 UNION ALL SELECT quote_number FROM quotes
                 UNION ALL SELECT rma_number FROM rmas) AS d (n)
          GROUP BY 1, 2",
    )
    .await?;

    for l in &done {
        let v1_name = v1_table(l.table);
        let changed: Vec<_> = fixed
            .iter()
            .filter(|f| f.table == v1_name)
            .map(|f| {
                json!({ "rule": f.rule, "id": f.id,
                        "column": f.column, "was": f.was,
                        "now": f.now })
            })
            .collect();
        let row = json!({
            "source": source.file,
            "sha256": source.sha256,
            "read_with": source.mdbtools,
            "v1_table": v1_name,
            "rows": l.rows,
            "fixed": changed,
        });
        sqlx::query(
            "INSERT INTO audit_log
                 (table_name, row_id, action, db_role, new_row)
             VALUES ($1, NULL, 'IMPORT', session_user, $2::jsonb)",
        )
        .bind(l.table)
        .bind(row.to_string())
        .execute(&mut *tx)
        .await?;
    }

    for t in TABLES {
        run(&mut tx, format!("ALTER TABLE {t} ENABLE TRIGGER audit"))
            .await?;
    }
    // The check reads the rows back inside the same transaction: a
    // load that does not match never becomes the database.
    let report =
        check::check(&mut tx, access_counts, v1, fixed).await?;
    if !report.ok() {
        tx.rollback().await?;
        return Ok(Outcome::RolledBack(done, report));
    }
    tx.commit().await?;
    Ok(Outcome::Committed(done, report))
}

/// V2's table name to V1's.
pub fn v1_table(v2: &str) -> &'static str {
    match v2 {
        "company_info" => "CompanyInfo",
        "sales_reps" => "SalesReps",
        "customers" => "Customers",
        "contacts" => "Contacts",
        "products" => "Products",
        "quotes" => "Quotes",
        "quote_lines" => "QuoteLines",
        "orders" => "Orders",
        "order_lines" => "OrderLines",
        "payments" => "Payments",
        "activities" => "Activities",
        "phone_messages" => "PhoneMessages",
        "rmas" => "RMAs",
        "manufacturer_orders" => "ManufacturerOrders",
        _ => "?",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_lines_keep_null_apart_from_empty() {
        let mut buf = String::new();
        line(
            &mut buf,
            &vec![v(7), None, Some(String::new()), v("say \"hi\"")],
        );
        assert_eq!(buf, "\"7\",,\"\",\"say \"\"hi\"\"\"\n");
    }
}
