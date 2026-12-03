//! Signing in by picking a person on the Entra stub's page, the way
//! Chapter 15's screenshots are taken. The app runs its own sign-in
//! path (`Request::SignIn`, the worker, a new pool), `cairn-auth` runs
//! its real `/session` (the role, `VALID UNTIL`, the `users` row), and
//! the stub stands in for Entra only. The person is picked by the name
//! on the page (`cairn-auth/entra-stub.users`).
//!
//! Against the dev databases, so ignored by default. The stub's sign-in
//! names take the domain the database's reps already carry. On `cairn`,
//! the placeholder rows, shadow mode is a guard that takes `INSERT,
//! UPDATE, DELETE` away from `cairn_app` for the length of a test. On
//! `cairn_v1`, V1's history loaded by `dev-v1.sh`, shadow mode is simply
//! on, as the parallel run leaves it. Run them one at a time:
//!
//!   cargo test -p cairn-app --test stub_sign_in -- --ignored --nocapture --test-threads 1
//!   UPDATE_SNAPSHOTS=1 cargo test ...   # to write the PNGs

mod common;

use cairn_app::app::CairnApp;
use cairn_app::context::{AppContext, Target};
use cairn_app::data::{Clock, Rows, Snapshot};
use cairn_app::manufacturer_orchestrator::{
    self, ManufacturerOrchestrator,
};
use cairn_app::orchestrator::Orchestrator;
use cairn_app::sign_in::{Login, Refused, SignIn};
use cairn_app::worker::{self, Workers, CAPACITY};
use cairn_auth::desktop;
use cairn_auth::session;
use cairn_auth::stub::{self, EntraStub};
use common::rep::{superuser, superuser_in, CleanupIn, Rep, PORT};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use sqlx::postgres::{PgConnectOptions, PgPool};
use std::sync::{Arc, Mutex};
use tokio::runtime::Runtime;
use tokio::sync::mpsc;

const DIRECTORY: &str =
    include_str!("../../cairn-auth/entra-stub.users");

/// The app's sign-in with the stub's page in place of the browser:
/// start the flow, pick `who` by name, wait for the code.
struct Pick {
    auth: String,
    base: PgConnectOptions,
    who: &'static str,
    /// The last login the app was given, for the test to use as well.
    login: Last,
}

/// The last login, shared with the test.
type Last = Arc<Mutex<Option<PgConnectOptions>>>;

impl SignIn for Pick {
    fn sign_in(&self) -> Login<'_> {
        Box::pin(async move {
            let refused =
                |e: desktop::SignInError| Refused(e.to_string());
            let flow = desktop::SignIn::start(&self.auth)
                .await
                .map_err(refused)?;
            let url = flow.url().to_owned();
            let credential = tokio::select! {
                c = flow.finish() => c.map_err(refused)?,
                Err(why) = stub::pick(&url, self.who) => {
                    return Err(Refused(why));
                }
            };
            let login = credential.connect_options(&self.base);
            *self.login.lock().unwrap() = Some(login.clone());
            Ok(login)
        })
    }
}

/// `cairn-auth` on database `db`, with the stub, its directory's names
/// on the domain that database's reps use.
fn stub_auth(rt: &Runtime, db: &str) -> String {
    rt.block_on(async {
        let db = PgPool::connect(&format!(
            "postgres://cairn_auth:cairn_auth_dev@127.0.0.1:{PORT}/{db}"
        ))
        .await
        .unwrap();
        let domain: String = sqlx::query_scalar(
            "SELECT split_part(entra_upn, '@', 2) FROM sales_reps
              WHERE entra_upn IS NOT NULL AND active LIMIT 1",
        )
        .fetch_one(&db)
        .await
        .expect("a rep linked to Entra: run dev-seed.sh");
        let users = stub::parse(DIRECTORY, &domain).unwrap();
        stub::serve(db, EntraStub::new(users), 3600.0).await.unwrap()
    })
}

/// The role a stub sign-in for `who` makes in `db`, removed afterwards.
fn cleanup(
    rt: &Runtime,
    db: &'static str,
    who: &str,
    rep_id: i32,
) -> CleanupIn {
    let users = rt.block_on(async {
        let db = PgPool::connect(&format!(
            "postgres://cairn_auth:cairn_auth_dev@127.0.0.1:{PORT}/{db}"
        ))
        .await
        .unwrap();
        let domain: String = sqlx::query_scalar(
            "SELECT split_part(entra_upn, '@', 2) FROM sales_reps
              WHERE entra_upn IS NOT NULL AND active LIMIT 1",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        stub::parse(DIRECTORY, &domain).unwrap()
    });
    let user = users.iter().find(|u| u.display_name == who).unwrap();
    CleanupIn(
        db,
        Rep {
            role: session::role_name(&user.oid),
            password: String::new(),
            oid: user.oid.to_string(),
            rep_id,
        },
    )
}

/// The app on database `db`, signed in through the stub as `who`,
/// reading every row.
fn app(
    rt: &Runtime,
    db: &str,
    who: &'static str,
) -> (Harness<'static, CairnApp>, Last) {
    app_with(rt, db, who, None)
}

/// The same, with the manufacturer at `mfr`.
fn app_with(
    rt: &Runtime,
    db: &str,
    who: &'static str,
    mfr: Option<&str>,
) -> (Harness<'static, CairnApp>, Last) {
    let last = Last::default();
    let pick = Pick {
        auth: stub_auth(rt, db),
        base: PgConnectOptions::new()
            .host("127.0.0.1")
            .port(PORT)
            .database(db),
        who,
        login: last.clone(),
    };
    let mut workers = Workers::new(pick);
    if let Some(url) = mfr {
        workers = workers.with_manufacturer(url);
    }
    let workers = Arc::new(workers);
    let (requests, from_ui) = mpsc::channel(CAPACITY);
    let (to_ui, responses) = mpsc::channel(CAPACITY);
    let records = workers.clone();
    rt.spawn(worker::run(
        from_ui,
        to_ui,
        4,
        || {},
        move |r| worker::handle(records.clone(), r),
    ));
    let mut app = CairnApp::new(AppContext::new(Snapshot::default()))
        .with(Orchestrator::new(requests, responses));
    if mfr.is_some() {
        // The manufacturer's own worker and limit, as in the app.
        let (mfr_requests, mfr_from_ui) = mpsc::channel(CAPACITY);
        let (mfr_to_ui, mfr_responses) = mpsc::channel(CAPACITY);
        let mfr_workers = workers.clone();
        rt.spawn(worker::run(
            mfr_from_ui,
            mfr_to_ui,
            manufacturer_orchestrator::LIMIT,
            || {},
            move |r| worker::handle(mfr_workers.clone(), r),
        ));
        app = app.with_manufacturer(ManufacturerOrchestrator::new(
            mfr_requests,
            mfr_responses,
        ));
    }
    app.sign_in();
    app.read(Rows::All);
    let h = Harness::builder()
        .with_size([1180.0, 760.0])
        .with_theme(egui::Theme::Light)
        .build_ui_state(|ui, app: &mut CairnApp| app.show(ui), app);
    (h, last)
}

/// Shadow mode for the length of a test: `cairn_app` keeps `SELECT`
/// on the editable tables and nothing else. Dropped, even on a panic,
/// it gives the rights back.
struct Shadow(Vec<String>);

impl Shadow {
    fn on(rt: &Runtime) -> Shadow {
        rt.block_on(async {
            let su = superuser().await;
            let tables: Vec<String> = sqlx::query_scalar(
                "SELECT DISTINCT table_name::text
                   FROM information_schema.role_table_grants
                  WHERE grantee = 'cairn_app'
                    AND privilege_type = 'UPDATE'
                  ORDER BY 1",
            )
            .fetch_all(&su)
            .await
            .unwrap();
            assert!(
                !tables.is_empty(),
                "cairn_app already read-only"
            );
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "REVOKE INSERT, UPDATE, DELETE ON {} FROM cairn_app",
                tables.join(", ")
            )))
            .execute(&su)
            .await
            .unwrap();
            Shadow(tables)
        })
    }
}

impl Drop for Shadow {
    fn drop(&mut self) {
        let sql = format!(
            "GRANT INSERT, UPDATE, DELETE ON {} TO cairn_app",
            self.0.join(", ")
        );
        std::thread::spawn(move || {
            Runtime::new().unwrap().block_on(async {
                let su = superuser().await;
                sqlx::query(sqlx::AssertSqlSafe(sql))
                    .execute(&su)
                    .await
                    .unwrap();
            })
        })
        .join()
        .expect("grants back");
    }
}

/// The read brought the server's clock; stop it at the tests' day, so
/// a new row's date doesn't change the snapshot from one day to the
/// next.
fn stop_the_clock(h: &mut Harness<'_, CairnApp>) {
    let app = h.state_mut();
    app.ctx.data.clock =
        Some(Clock::fixed(common::TODAY.parse().unwrap()));
    app.ctx.rebuild();
}

fn first_order(
    h: &Harness<'_, CairnApp>,
) -> Option<cairn_core::OrderId> {
    h.state().ctx.data.orders.first().and_then(|o| o.id)
}

#[test]
#[ignore = "signs in against the dev database"]
fn priya_signs_in_by_picking_her_name() {
    let rt = Runtime::new().unwrap();
    let _cleanup = cleanup(&rt, "cairn", "Priya Shah", 3);
    let (mut h, _) = app(&rt, "cairn", "Priya Shah");
    common::until(&mut h, "Signed in as Priya Shah");
    stop_the_clock(&mut h);
    let d = &h.state().ctx.data;
    println!(
        "{} is {:?}, read-only {}",
        d.role, d.person, d.read_only
    );
    assert!(d.role.starts_with("rep_"), "{}", d.role);
    assert!(!d.read_only);
    let order = first_order(&h);
    h.state_mut().open(Target::Order(order));
    h.run();
    h.snapshot("stub-signed-in-order");
}

#[test]
#[ignore = "signs in against the dev database"]
fn shadow_mode_reads_but_never_writes() {
    let rt = Runtime::new().unwrap();
    let _cleanup = cleanup(&rt, "cairn", "Priya Shah", 3);
    let _shadow = Shadow::on(&rt);
    let (mut h, last) = app(&rt, "cairn", "Priya Shah");
    common::until(&mut h, "Shadow mode: read-only");
    stop_the_clock(&mut h);
    assert!(h.state().ctx.data.read_only);
    let order = first_order(&h);
    h.state_mut().open(Target::Order(order));
    h.run();
    let save = h.get_by_label("Save & Close");
    assert!(save.accesskit_node().is_disabled(), "Save & Close");
    h.snapshot("stub-shadow-order");

    // Postgres says no too, with the rep's own login.
    let login = last.lock().unwrap().clone().unwrap();
    let refused = rt.block_on(async {
        let db = cairn_app::data::connect_with(login).await.unwrap();
        sqlx::query("UPDATE orders SET notes = notes WHERE id = $1")
            .bind(order.map(|o| o.0))
            .execute(&db)
            .await
            .unwrap_err()
    });
    let pg = refused.as_database_error().unwrap();
    println!("SQLSTATE {}: {}", pg.code().unwrap(), pg.message());
    assert_eq!(pg.code().as_deref(), Some("42501"));
}

#[test]
#[ignore = "signs in against the dev database"]
fn a_disabled_account_is_refused_on_the_page() {
    let rt = Runtime::new().unwrap();
    let auth = stub_auth(&rt, "cairn");
    let pick = Pick {
        auth,
        base: PgConnectOptions::new(),
        who: "Ben Hartley",
        login: Last::default(),
    };
    let refused = rt.block_on(pick.sign_in()).unwrap_err();
    println!("{refused}");
    assert!(
        refused.0.contains("disabled in the directory"),
        "{refused}"
    );
}

/// Carla Mendes's September 2026 order with the largest total, on V1's
/// history: the month Chapter 14's statement printed her $25,701.07.
fn carla_september_order(rt: &Runtime) -> cairn_core::OrderId {
    rt.block_on(async {
        let su = superuser_in("cairn_v1").await;
        let on: bool = sqlx::query_scalar(
            "SELECT NOT has_table_privilege('cairn_app', 'orders',
                                            'UPDATE')",
        )
        .fetch_one(&su)
        .await
        .unwrap();
        assert!(on, "shadow mode is off on cairn_v1: run dev-v1.sh");
        let id: i32 = sqlx::query_scalar(
            "SELECT o.id FROM orders o
               JOIN order_lines l ON l.order_id = o.id
              WHERE o.rep_id = 7 AND o.order_status <> 'Cancelled'
                AND o.order_date >= '2026-09-01'
                AND o.order_date < '2026-10-01'
              GROUP BY o.id
              ORDER BY sum(l.quantity * l.unit_price
                           * (1 - l.discount_pct)) DESC, o.id
              LIMIT 1",
        )
        .fetch_one(&su)
        .await
        .unwrap();
        cairn_core::OrderId(id)
    })
}

#[test]
#[ignore = "signs in against cairn_v1, loaded by dev-v1.sh"]
fn carla_reads_her_own_order_from_v1_in_shadow_mode() {
    let rt = Runtime::new().unwrap();
    let order = carla_september_order(&rt);
    let _cleanup = cleanup(&rt, "cairn_v1", "Carla Mendes", 7);
    let (mut h, _) = app(&rt, "cairn_v1", "Carla Mendes");
    common::until(&mut h, "Shadow mode: read-only");
    stop_the_clock(&mut h);
    let d = &h.state().ctx.data;
    println!(
        "{} is {:?}, read-only {}, {} orders",
        d.role,
        d.person,
        d.read_only,
        d.orders.len()
    );
    assert_eq!(d.person.as_deref(), Some("Carla Mendes"));
    assert!(d.read_only);
    assert_eq!(d.orders.len(), 13_531);
    h.state_mut().open(Target::Order(Some(order)));
    h.run();
    let save = h.get_by_label("Save & Close");
    assert!(save.accesskit_node().is_disabled(), "Save & Close");
    h.snapshot("v1-carla-shadow-order");
}

#[test]
#[ignore = "signs in against cairn_v1, loaded by dev-v1.sh"]
fn carla_cannot_write_to_v1_even_around_the_app() {
    let rt = Runtime::new().unwrap();
    let order = carla_september_order(&rt);
    let _cleanup = cleanup(&rt, "cairn_v1", "Carla Mendes", 7);
    let (mut h, last) = app(&rt, "cairn_v1", "Carla Mendes");
    common::until(&mut h, "Signed in as Carla Mendes");
    let login = last.lock().unwrap().clone().unwrap();
    let refused = rt.block_on(async {
        let db = cairn_app::data::connect_with(login).await.unwrap();
        sqlx::query("UPDATE orders SET notes = notes WHERE id = $1")
            .bind(order.0)
            .execute(&db)
            .await
            .unwrap_err()
    });
    let pg = refused.as_database_error().unwrap();
    println!("SQLSTATE {}: {}", pg.code().unwrap(), pg.message());
    assert_eq!(pg.code().as_deref(), Some("42501"));
}

/// `text` in lines of 70 columns at most, the book's code width, the
/// lines after the first indented 4.
fn wrapped(text: &str) -> String {
    let mut lines: Vec<String> = vec![String::new()];
    for word in text.split_whitespace() {
        let last = lines.last_mut().unwrap();
        if !last.trim().is_empty() && last.len() + 1 + word.len() > 70
        {
            lines.push(format!("    {word}"));
        } else {
            if !last.trim().is_empty() {
                last.push(' ');
            }
            last.push_str(word);
        }
    }
    lines.join("\n")
}

/// Cutover for the length of a test: the one `GRANT` that gives
/// `cairn_app` its writes on `cairn_v1` back (`shadow off`).
/// Dropped, even on a panic, it puts shadow mode back on.
struct Cutover;

impl Cutover {
    fn on(rt: &Runtime) -> Cutover {
        rt.block_on(async {
            let su = superuser_in("cairn_v1").await;
            let sql = cairn_etl::shadow::statement(false);
            sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
                .execute(&su)
                .await
                .unwrap();
        });
        Cutover
    }
}

impl Drop for Cutover {
    fn drop(&mut self) {
        std::thread::spawn(|| {
            Runtime::new().unwrap().block_on(async {
                let su = superuser_in("cairn_v1").await;
                let sql = cairn_etl::shadow::statement(true);
                sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
                    .execute(&su)
                    .await
                    .unwrap();
            })
        })
        .join()
        .expect("shadow mode back on");
    }
}

/// Carla's latest open order that V1 sent, and the one number the
/// manufacturer gave V1 for it.
fn carla_order_v1_sent(rt: &Runtime) -> (i32, String, String) {
    rt.block_on(async {
        let su = superuser_in("cairn_v1").await;
        sqlx::query_as(
            "SELECT o.id, o.order_number, m.manufacturer_ref
               FROM orders o
               JOIN manufacturer_orders m ON m.order_id = o.id
              WHERE o.rep_id = 7 AND o.order_status = 'Open'
                AND m.v1_request_id IS NOT NULL
                AND m.manufacturer_ref IS NOT NULL
              ORDER BY m.sent_at DESC
              LIMIT 1",
        )
        .fetch_one(&su)
        .await
        .unwrap()
    })
}

/// How many rows `manufacturer_orders` holds for one sales order.
fn calls_for(rt: &Runtime, order: i32) -> i64 {
    rt.block_on(async {
        let su = superuser_in("cairn_v1").await;
        sqlx::query_scalar(
            "SELECT count(*) FROM manufacturer_orders
              WHERE order_id = $1",
        )
        .bind(order)
        .fetch_one(&su)
        .await
        .unwrap()
    })
}

#[test]
#[ignore = "signs in against cairn_v1, loaded by dev-v1.sh"]
fn v2_will_not_send_an_order_v1_already_sent() {
    let rt = Runtime::new().unwrap();
    let (order, number, held) = carla_order_v1_sent(&rt);
    let before = calls_for(&rt, order);
    let ledger = std::env::temp_dir()
        .join(format!("cairn-v1-guard-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&ledger);
    let url = rt.block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(mock_manufacturer::serve(
            listener,
            mock_manufacturer::Settings {
                mode: mock_manufacturer::Mode::Normal,
                times: 0,
                delay: std::time::Duration::ZERO,
                ledger: ledger.clone(),
                first_order_number: 200001,
            },
        ));
        format!("http://{addr}/orders")
    });

    let _cutover = Cutover::on(&rt);
    let _cleanup = cleanup(&rt, "cairn_v1", "Carla Mendes", 7);
    let (mut h, _) =
        app_with(&rt, "cairn_v1", "Carla Mendes", Some(&url));
    common::until(&mut h, "Signed in as Carla Mendes");
    assert!(!h.state().ctx.data.read_only, "cutover");
    // The read: 13,531 orders, V1's ten years.
    let start = std::time::Instant::now();
    while h.state().ctx.order(cairn_core::OrderId(order)).is_none() {
        assert!(start.elapsed().as_secs() < 30, "the read");
        std::thread::sleep(std::time::Duration::from_millis(16));
        h.step();
    }
    h.state_mut()
        .open(Target::Order(Some(cairn_core::OrderId(order))));
    h.run();
    h.get_by_label("Send to Manufacturer").click();
    common::until(&mut h, "not sent");
    // The status line, as the screen reader has it.
    let status = h
        .query_all_by(|n| {
            n.value().is_some_and(|v| v.contains("not sent"))
        })
        .find_map(|n| n.accesskit_node().value())
        .unwrap();
    println!("{number}, V1's call held {held}");
    println!("{}", wrapped(&status));
    assert!(status.contains(&held), "{status}");

    // Nothing went out, and nothing was written.
    let ledger: Vec<serde_json::Value> = std::fs::read(&ledger)
        .ok()
        .map(|b| serde_json::from_slice(&b).unwrap())
        .unwrap_or_default();
    println!(
        "{}",
        wrapped(&format!(
            "manufacturer's ledger: {} orders; {number}'s calls: {} \
             before, {} after",
            ledger.len(),
            before,
            calls_for(&rt, order)
        ))
    );
    assert!(ledger.is_empty());
    assert_eq!(calls_for(&rt, order), before);
}

#[test]
#[ignore = "reads cairn_v1, loaded by dev-v1.sh"]
fn the_guard_on_every_open_order_in_v1s_history() {
    use cairn_app::manufacturer::{sent_by_v1, v1_calls};
    let rt = Runtime::new().unwrap();
    let (mut send, mut once, mut twice, mut doubt) = (0, 0, 0, 0);
    rt.block_on(async {
        // As the app connects: times in this machine's zone.
        let su = cairn_app::data::connect(&format!(
            "postgres://cairn_owner:cairn_owner_dev@127.0.0.1:{PORT}\
             /cairn_v1"
        ))
        .await
        .unwrap();
        let open: Vec<(i32, String)> = sqlx::query_as(
            "SELECT id, order_number FROM orders
              WHERE order_status IN ('Open', 'In Production')
              ORDER BY id",
        )
        .fetch_all(&su)
        .await
        .unwrap();
        for (id, number) in &open {
            let calls = v1_calls(&su, *id).await.unwrap();
            match sent_by_v1(&calls) {
                None => send += 1,
                Some(why) if why.contains("more than once") => {
                    twice += 1;
                    println!(
                        "{}",
                        wrapped(&format!("{number}: {why}"))
                    );
                }
                Some(why) if why.contains("no answer") => {
                    doubt += 1;
                    println!(
                        "{}",
                        wrapped(&format!("{number}: {why}"))
                    );
                }
                Some(_) => once += 1,
            }
        }
        println!(
            "{}",
            wrapped(&format!(
                "{} open or in production: {send} V2 may send; \
                 refused: {once} with one number, {twice} sent more \
                 than once, {doubt} with no answer",
                open.len()
            ))
        );
    });
    assert!(once > 0);
}
