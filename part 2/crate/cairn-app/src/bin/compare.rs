//! The shadow-mode comparison for one month: V1's month-end lists, as
//! Access wrote them (`part 2/MonthEnd/Export-MonthEnd.ps1`), against
//! V2's, read from the database V1's file was loaded into. Prints the
//! report, writes it as a PDF through the report pipeline, and exits 1
//! if any line differs that no decision explains.
//!
//!   DATABASE_URL=postgres://.../cairn_v1 \
//!     cargo run -p cairn-app --bin compare -- 2026-09 <v1-dir> [out]
//!
//! `<v1-dir>` holds the six CSVs and `run.txt`. `CAIRN_MERGES` names
//! the load's `merges.csv` (`cairn-etl/decisions/` by default).
//! `CAIRN_TEMPLATES` and `CAIRN_WEASYPRINT` work as they do for
//! `examples/print.rs`.

use cairn_app::context::AppContext;
use cairn_app::data::{self, Rows};
use cairn_app::reports::compare::{compare_month, Known};
use cairn_app::reports::Renderer;
use cairn_core::Date;
use std::path::PathBuf;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(month), Some(v1)) = (args.next(), args.next()) else {
        eprintln!("usage: compare <yyyy-mm> <v1-dir> [out-dir]");
        std::process::exit(2);
    };
    let out: PathBuf =
        args.next().unwrap_or("/tmp/cairn-compare".into()).into();
    let first: Date = format!("{month}-01").parse()?;
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| data::DEV_DATABASE_URL.into());
    let db = data::connect(&url).await?;

    // Which load V2's side is: the database, and the import's own
    // record of the file it read.
    let (name, loaded): (String, Option<String>) = sqlx::query_as(
        "SELECT current_database(),
                (SELECT to_char(changed_at, 'YYYY-MM-DD HH24:MI')
                        || ', sha256 '
                        || left(new_row->>'sha256', 16) || '...'
                   FROM audit_log
                  WHERE action = 'IMPORT' AND table_name = 'orders'
                  ORDER BY changed_at DESC LIMIT 1)",
    )
    .fetch_one(&db)
    .await?;
    let v2 = match loaded {
        Some(l) => format!("{name}, loaded {l}"),
        None => format!("{name}, no import recorded"),
    };

    // The load's own decisions, so a merged customer's new name is
    // explained, not reported as a difference.
    let merges = std::env::var("CAIRN_MERGES").unwrap_or_else(|_| {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../cairn-etl/decisions/merges.csv"
        )
        .into()
    });
    let known = Known::merges(merges.as_ref())?;

    let ctx = AppContext::new(data::read(&db, Rows::All).await?);
    let report =
        compare_month(&ctx, first, v1.as_ref(), &v2, &known)?;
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
    let pdf = out.join(format!("compare-{month}.pdf"));
    let html = renderer.html("compare", &report)?;
    renderer.bake(&html, &pdf).await?;
    eprintln!("{}", pdf.display());
    if !report.ok() {
        std::process::exit(1);
    }
    Ok(())
}
