//! Shadow mode: V2 runs on last night's copy of V1 and may not write.
//! Access stays the system of record until cutover.
//!
//! It is a grant, not a setting the app is asked to respect. Every rep's
//! login role is a member of `cairn_app`, so taking `INSERT, UPDATE,
//! DELETE` away from `cairn_app` takes them from every rep at once, on
//! their next statement, with no new sign-in. The app reads the same
//! grant (`has_table_privilege`) to show "Shadow mode" and disable Save.
//! Cutover is `off`: the one `GRANT` that gives them back.
//!
//! The tables are the load's (`load::TABLES`), the migrations'
//! `EDITABLE` list. `SELECT` is never touched.

use crate::load::TABLES;
use sqlx::postgres::PgConnection;
use sqlx::AssertSqlSafe;

/// The statement for `on` (`true`) or `off`.
pub fn statement(on: bool) -> String {
    let tables = TABLES.join(", ");
    if on {
        format!("REVOKE INSERT, UPDATE, DELETE ON {tables} FROM cairn_app")
    } else {
        format!(
            "GRANT INSERT, UPDATE, DELETE ON {tables} TO cairn_app"
        )
    }
}

/// The tables `cairn_app` may write, by Postgres's own account.
pub async fn writable(
    db: &mut PgConnection,
) -> sqlx::Result<Vec<String>> {
    let mut out = Vec::new();
    for t in TABLES {
        let can: bool = sqlx::query_scalar(
            "SELECT has_table_privilege('cairn_app', $1, 'INSERT')
                 OR has_table_privilege('cairn_app', $1, 'UPDATE')
                 OR has_table_privilege('cairn_app', $1, 'DELETE')",
        )
        .bind(t)
        .fetch_one(&mut *db)
        .await?;
        if can {
            out.push((*t).to_owned());
        }
    }
    Ok(out)
}

/// The tables `cairn_app` may read.
pub async fn readable(db: &mut PgConnection) -> sqlx::Result<usize> {
    let mut n = 0;
    for t in TABLES {
        let can: bool = sqlx::query_scalar(
            "SELECT has_table_privilege('cairn_app', $1, 'SELECT')",
        )
        .bind(t)
        .fetch_one(&mut *db)
        .await?;
        n += usize::from(can);
    }
    Ok(n)
}

/// Turn shadow mode on or off, then check it took: `on` must leave no
/// table writable, `off` every one.
pub async fn set(
    db: &mut PgConnection,
    on: bool,
) -> Result<(), String> {
    sqlx::raw_sql(AssertSqlSafe(statement(on)))
        .execute(&mut *db)
        .await
        .map_err(|e| e.to_string())?;
    let left = writable(db).await.map_err(|e| e.to_string())?;
    match (on, left.len()) {
        (true, 0) => Ok(()),
        (false, n) if n == TABLES.len() => Ok(()),
        _ => Err(format!(
            "cairn_app can still write: {}",
            left.join(", ")
        )),
    }
}
