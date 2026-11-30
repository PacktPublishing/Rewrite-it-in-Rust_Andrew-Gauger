//! A load whose check fails leaves the database as the last good load
//! left it. Needs `cairn_v1` loaded by `sh dev-v1.sh`:
//!
//!   cargo test -p cairn-etl -- --ignored

use cairn_etl::load::{self, Outcome, Source};
use cairn_etl::Decisions;
use sqlx::Connection;
use std::path::PathBuf;

const URL: &str =
    "postgres://cairn_owner:cairn_owner_dev@127.0.0.1:5433/cairn_v1";

fn here(p: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(p)
}

async fn counts(db: &mut sqlx::PgConnection) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM orders),
                (SELECT count(*) FROM audit_log)",
    )
    .fetch_one(db)
    .await
    .unwrap()
}

#[tokio::test]
#[ignore = "needs cairn_v1, loaded by dev-v1.sh"]
async fn a_load_that_fails_its_check_is_rolled_back() {
    let file = here("../../CairnSystems_History.accdb");
    let decisions = Decisions::load(&here("decisions")).unwrap();
    let (v1, fixed) =
        cairn_etl::read_fixed(&file, Some(&decisions)).unwrap();
    let mut access = cairn_etl::mdb::counts(&file).unwrap();
    // Access says one more order than the load writes.
    for (t, n) in &mut access {
        if t == "Orders" {
            *n += 1;
        }
    }
    let mut db = sqlx::PgConnection::connect(URL).await.unwrap();
    let before = counts(&mut db).await;
    assert_eq!(
        before.0, 13_531,
        "load cairn_v1 with dev-v1.sh first"
    );

    let source = Source {
        file: "test".into(),
        sha256: "test".into(),
        mdbtools: "test".into(),
    };
    let outcome = load::load(URL, &v1, &fixed, &source, &access)
        .await
        .unwrap();
    let Outcome::RolledBack(_, report) = outcome else {
        panic!("the load committed")
    };
    assert_eq!(
        report.mismatches,
        ["Orders: 13,532 in V1, 13,531 in V2, 13,532 expected"]
    );
    assert_eq!(counts(&mut db).await, before);
}
