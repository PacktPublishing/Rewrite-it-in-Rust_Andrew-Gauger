//! A report template filled from a JSON view, no database. For a
//! figure that needs data the dev database does not have (V1's own
//! order): a script builds the JSON from the Access file, this bakes it.
//!
//!   cargo run -p cairn-app --example render_view -- invoice view.json out.pdf
//!
//! The JSON has the fields of `InvoiceView` (or whichever view the
//! template reads). `CAIRN_TEMPLATES` and `CAIRN_WEASYPRINT` as for the
//! app.

use cairn_app::reports::Renderer;
use std::path::PathBuf;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let template = args.next().ok_or("template name")?;
    let json: PathBuf = args.next().ok_or("view.json")?.into();
    let out: PathBuf = args.next().ok_or("out.pdf")?.into();
    let templates =
        std::env::var("CAIRN_TEMPLATES").unwrap_or_else(|_| {
            concat!(env!("CARGO_MANIFEST_DIR"), "/templates").into()
        });
    let mut renderer = Renderer::new(templates, ".");
    if let Ok(p) = std::env::var("CAIRN_WEASYPRINT") {
        renderer = renderer.with_weasyprint(p);
    }
    let view: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(json)?)?;
    let html = renderer.html(&template, &view)?;
    renderer.bake(&html, &out).await?;
    println!("{}", out.display());
    Ok(())
}
