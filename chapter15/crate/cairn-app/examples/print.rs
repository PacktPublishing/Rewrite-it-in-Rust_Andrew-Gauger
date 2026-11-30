//! One report, printed the way the app prints it, from the command
//! line. For captures, and to show that a template change needs no
//! rebuild: run it, edit a file in the templates folder, run it again.
//!
//!   cargo run -p cairn-app --example print -- invoice 13404 /tmp/out
//!   cargo run -p cairn-app --example print -- quote 19427 /tmp/out
//!   cargo run -p cairn-app --example print -- commission 2026-10 /tmp/out
//!
//! `DATABASE_URL` overrides the dev database; `CAIRN_TEMPLATES` names a
//! templates folder (the source tree's by default); `CAIRN_WEASYPRINT`
//! names the program.

use cairn_app::data;
use cairn_app::reports::{self, MonthList, Renderer, Report};
use cairn_core::{Date, OrderId, QuoteId};
use std::path::PathBuf;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let kind = args.next().ok_or("invoice|quote|commission|rma")?;
    let which =
        args.next().ok_or("an id, or a month like 2026-10")?;
    let out: PathBuf =
        args.next().unwrap_or("/tmp/cairn-print".into()).into();
    let month = || -> Result<Date, Box<dyn std::error::Error>> {
        Ok(format!("{which}-01").parse::<Date>()?)
    };
    let report = match kind.as_str() {
        "invoice" => Report::Invoice(OrderId(which.parse()?)),
        "quote" => Report::Quote(QuoteId(which.parse()?)),
        "commission" => Report::Commission(month()?),
        "rma" => Report::RmaSummary(month()?),
        "orders" => Report::List {
            list: MonthList::Orders,
            month: month()?,
            csv: false,
        },
        other => return Err(format!("not a report: {other}").into()),
    };
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| data::DEV_DATABASE_URL.into());
    let db = data::connect(&url).await?;
    let templates =
        std::env::var("CAIRN_TEMPLATES").unwrap_or_else(|_| {
            concat!(env!("CARGO_MANIFEST_DIR"), "/templates").into()
        });
    let mut renderer = Renderer::new(templates, out);
    if let Ok(p) = std::env::var("CAIRN_WEASYPRINT") {
        renderer = renderer.with_weasyprint(p);
    }
    let started = std::time::Instant::now();
    let path = reports::render(&db, &renderer, report).await?;
    println!(
        "{} ({} ms)",
        path.display(),
        started.elapsed().as_millis()
    );
    Ok(())
}
