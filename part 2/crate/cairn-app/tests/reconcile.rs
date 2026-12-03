//! Shot 50 replayed against the Rust mock. V1 sends SO-2026-1225
//! once, and the Windows HTTP stack under `MSXML2.XMLHTTP` sends the
//! same bytes again on a dropped keep-alive connection. Access logs
//! one call, with the second answer's number. V1's request has no
//! correlation ID, so the mock takes both. V2's order, sent twice
//! with its ID, is one order. The reconciliation finds the order
//! nobody logged.

use cairn_app::manufacturer::Manufacturer;
use cairn_app::reports::reconcile::{reconcile, Logged, System};
use cairn_core::manufacturer::{
    ManufacturerOrder, ShipTo, SourceLine,
};
use cairn_core::Category;
use mock_manufacturer::{serve, Mode, Settings};
use std::time::Duration;
use tokio::net::TcpListener;
use uuid::Uuid;

/// V1's wire shape, pasted together as V1 does it: no correlation ID.
fn v1_request(po: &str) -> String {
    format!(
        r#"{{"dealer":"CAIRN","po":"{po}","customerPo":"","shipTo":"#
    ) + r#"{"name":"Granite Properties","address":"4809 Oak Pkwy","#
        + r#""city":"Napa","state":"CA","zip":"94207"},"lines":"#
        + r#"[{"sku":"CS-LK120","qty":12},"#
        + r#"{"sku":"CS-GW400","qty":2}]}"#
}

/// The 201's number, or nothing.
async fn post(url: &str, body: String) -> String {
    let answer: serde_json::Value = reqwest::Client::new()
        .post(url)
        .header("content-type", "application/json")
        .body(body)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    answer["mfrOrderId"].as_str().unwrap().to_string()
}

fn v1(po: &str, n: &str) -> Logged {
    Logged {
        system: System::V1,
        order: po.into(),
        correlation_id: None,
        mfr_order_id: Some(n.into()),
    }
}

#[tokio::test]
async fn shot_50_two_orders_one_log_line() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url =
        format!("http://{}/orders", listener.local_addr().unwrap());
    let ledger = std::env::temp_dir()
        .join(format!("cairn-reconcile-{}.json", Uuid::new_v4()));
    tokio::spawn(serve(
        listener,
        Settings {
            mode: Mode::Normal,
            times: 0,
            delay: Duration::ZERO,
            ledger: ledger.clone(),
            first_order_number: 200001,
        },
    ));

    // Shot 48: SO-2026-1226, one call, one order.
    let first = post(&url, v1_request("SO-2026-1226")).await;
    // Shot 49: SO-2026-1225 sent, and sent again by the HTTP stack.
    // Access sees the second answer only.
    let _unseen = post(&url, v1_request("SO-2026-1225")).await;
    let shown = post(&url, v1_request("SO-2026-1225")).await;
    let mut logged =
        vec![v1("SO-2026-1226", &first), v1("SO-2026-1225", &shown)];

    // V2 sends SO-2026-1227, and the rep retries with the same ID.
    let mfr =
        Manufacturer::new(&url, Duration::from_secs(5)).unwrap();
    let ship_to = ShipTo {
        name: "Vista Bakery".into(),
        address: "6503 Enterprise Rd".into(),
        city: "Lubbock".into(),
        state: "TX".into(),
        zip: "76161".into(),
    };
    let lines = [SourceLine {
        sku: "CS-TH100".into(),
        category: Category::Sensor,
        quantity: 40,
    }];
    let order =
        ManufacturerOrder::new("SO-2026-1227", None, ship_to, &lines)
            .unwrap();
    for _ in 0..2 {
        let (status, body) = mfr.post(&order).await.unwrap();
        let n: serde_json::Value =
            serde_json::from_str(&body).unwrap();
        println!("V2 SO-2026-1227: {status} {}", n["mfrOrderId"]);
        logged.push(Logged {
            system: System::V2,
            order: "SO-2026-1227".into(),
            correlation_id: Some(order.correlation_id()),
            mfr_order_id: n["mfrOrderId"].as_str().map(String::from),
        });
    }

    let held = mfr.orders().await.unwrap();
    let r =
        reconcile("Cairn Systems", "the Rust mock", &held, &logged);
    print!("{}", r.text());
    assert_eq!(r.held, 4);
    assert_eq!(r.lines.len(), 1);
    assert_eq!(r.lines[0].order, "SO-2026-1225");
    assert_eq!(r.lines[0].held, ["MFR-200002", "MFR-200003"]);
    assert_eq!(r.lines[0].unlogged, ["MFR-200002"]);
    let _ = std::fs::remove_file(ledger);
}
