use cairn_auth::config::Config;
use cairn_auth::entra::{Entra, Provider};
use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt().with_target(false).init();
    let cfg = Config::load()?;
    let db = PgPoolOptions::new()
        .max_connections(4)
        .connect(&cfg.database_url)
        .await?;
    let entra = match &cfg.stub {
        Some(path) => stub(path, &cfg.listen)?,
        None => Entra::discover(
            &cfg.issuer,
            &cfg.client_id,
            &cfg.client_secret,
            &cfg.redirect_uri,
        )
        .await?
        .into(),
    };
    let app = cairn_auth::server::router(db, entra, cfg.session_secs);
    let listener = tokio::net::TcpListener::bind(&cfg.listen).await?;
    tracing::info!(
        "cairn-auth on http://{}, logins last {} seconds",
        cfg.listen,
        cfg.session_secs
    );
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            tokio::signal::ctrl_c().await.ok();
        })
        .await?;
    Ok(())
}

/// The development stand-in for Entra, on a loopback address only.
#[cfg(feature = "entra-stub")]
fn stub(path: &str, listen: &str) -> Result<Provider, String> {
    let addr: std::net::SocketAddr =
        listen.parse().map_err(|_| {
            format!("CAIRN_AUTH_LISTEN isn't an address: {listen}")
        })?;
    if !addr.ip().is_loopback() {
        return Err(format!(
            "the Entra stub listens on loopback only, not {listen}"
        ));
    }
    let stub = cairn_auth::stub::EntraStub::load(
        path.as_ref(),
        &std::env::var("CAIRN_AUTH_STUB_DOMAIN")
            .unwrap_or_else(|_| "cairnsystems.example".into()),
    )?;
    tracing::warn!(
        "Entra stub: {} accounts from {path}, no passwords. \
         Development only.",
        stub.users().len()
    );
    Ok(Provider::Stub(stub))
}

#[cfg(not(feature = "entra-stub"))]
fn stub(_: &str, _: &str) -> Result<Provider, String> {
    Err("CAIRN_AUTH_STUB is set, but this cairn-auth was built \
         without the entra-stub feature"
        .into())
}
