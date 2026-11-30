//! The reconciliation: every order the manufacturer holds, against
//! the calls V1 and V2 logged in `manufacturer_orders`. Prints the
//! report, writes it as a PDF through the report pipeline, and exits
//! 1 if any sales order does not reconcile.
//!
//!   DATABASE_URL=postgres://.../cairn_v1 \
//!     cargo run -p cairn-app --bin reconcile -- [out-dir]
//!
//! `CAIRN_MANUFACTURER_URL` overrides the dev mock's
//! `http://localhost:8765/orders`. `CAIRN_TEMPLATES` and
//! `CAIRN_WEASYPRINT` work as they do for `examples/print.rs`.

use cairn_app::data;
use cairn_app::manufacturer::Manufacturer;
use cairn_app::reports::reconcile::{logged, reconcile};
use cairn_app::reports::Renderer;
use std::path::PathBuf;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out: PathBuf = std::env::args()
        .nth(1)
        .unwrap_or("/tmp/cairn-reconcile".into())
        .into();
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| data::DEV_DATABASE_URL.into());
    let db = data::connect(&url).await?;
    let mfr_url = std::env::var("CAIRN_MANUFACTURER_URL")
        .unwrap_or_else(|_| "http://localhost:8765/orders".into());

    let mfr = Manufacturer::new(&mfr_url, Duration::from_secs(60))?;
    let held = mfr.orders().await?;
    let calls = logged(&db).await?;
    let company: String = sqlx::query_scalar(
        "SELECT company_name FROM company_info ORDER BY id LIMIT 1",
    )
    .fetch_one(&db)
    .await?;
    let report = reconcile(&company, &mfr_url, &held, &calls);
    print!("{}", report.text());

    let templates =
        std::env::var("CAIRN_TEMPLATES").unwrap_or_else(|_| {
            concat!(env!("CARGO_MANIFEST_DIR"), "/templates").into()
        });
    let mut renderer = Renderer::new(templates, out.clone());
    if let Ok(p) = std::env::var("CAIRN_WEASYPRINT") {
        renderer = renderer.with_weasyprint(p);
    }
    tokio::fs::create_dir_all(&out).await?;
    let pdf = out.join("reconcile.pdf");
    let html = renderer.html("reconcile", &report)?;
    renderer.bake(&html, &pdf).await?;
    eprintln!("{}", pdf.display());
    if !report.ok() {
        std::process::exit(1);
    }
    Ok(())
}
