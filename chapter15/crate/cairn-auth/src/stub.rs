//! A stand-in for Entra ID, for development and the book's screenshots.
//! Built only with the `entra-stub` feature, and run only when
//! `CAIRN_AUTH_STUB` names a directory file.
//!
//! The browser goes to a page served by `cairn-auth` itself that lists
//! the people in the file, instead of to Microsoft. Picking one stands in
//! for Entra's sign-in: the stub hands back the same `SignedIn` that
//! `Entra::finish` would. Everything after that is the real service:
//! `session::admit` still decides who Cairn lets in, and `/session`
//! still creates the role, sets the password `VALID UNTIL`, and writes
//! the `users` row.
//!
//! The directory file, one person per line, `|` between fields:
//!
//! ```text
//! cmendes  | Carla Mendes
//! lortiz   | Linda Ortiz  | admin
//! bhartley | Ben Hartley  | disabled
//! ```
//!
//! A sign-in name without an `@` gets one and the domain given to
//! `load` (`CAIRN_AUTH_STUB_DOMAIN`, default `cairnsystems.example`), so
//! the same file matches whatever domain the database's `entra_upn`
//! values carry. A name with an `@` is used as it is.
//!
//! `admin` gives the person the `Cairn.Admin` app role; `disabled` is a
//! person the directory refuses, as Entra refuses a disabled account
//! before `cairn-auth` ever hears of it. Blank lines and `#` comments are
//! skipped. Each person's object ID is derived from their sign-in name,
//! so it is the same on every run and their `users` row and role are
//! reused.

use crate::entra::{Outbound, SignedIn};
use crate::token::random_token;
use openidconnect::{CsrfToken, Nonce, PkceCodeChallenge};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// How long a picked person's code is good for.
const CODE_TTL: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq)]
pub struct StubUser {
    pub upn: String,
    pub display_name: String,
    pub oid: Uuid,
    pub roles: Vec<String>,
    pub enabled: bool,
}

pub struct EntraStub {
    users: Vec<StubUser>,
    codes: Mutex<HashMap<String, (usize, Instant)>>,
}

impl EntraStub {
    pub fn load(path: &Path, domain: &str) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let users = parse(&text, domain)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Self::new(users))
    }

    pub fn new(users: Vec<StubUser>) -> Self {
        EntraStub {
            users,
            codes: Mutex::default(),
        }
    }

    pub fn users(&self) -> &[StubUser] {
        &self.users
    }

    /// Where the browser goes instead of Entra: the picker, on
    /// `cairn-auth` itself. The nonce and verifier are made so the
    /// server's bookkeeping is the same for both; the stub never checks
    /// them, because no token crosses a network.
    pub fn start(&self) -> (String, CsrfToken, Outbound) {
        let state = CsrfToken::new_random();
        let (_, pkce) = PkceCodeChallenge::new_random_sha256();
        let url = format!("/stub/sign-in?state={}", state.secret());
        (
            url,
            state,
            Outbound {
                nonce: Nonce::new_random(),
                pkce,
            },
        )
    }

    /// The picker page: one button per person in the directory.
    pub fn page(&self, state: &str) -> String {
        let state = escape(state);
        let mut rows = String::new();
        for (i, u) in self.users.iter().enumerate() {
            let mut tags = Vec::new();
            if u.roles.iter().any(|r| r == "Cairn.Admin") {
                tags.push("admin");
            }
            if !u.enabled {
                tags.push("disabled");
            }
            let tags = if tags.is_empty() {
                String::new()
            } else {
                format!(" <small>({})</small>", tags.join(", "))
            };
            rows.push_str(&format!(
                "<li><a href=\"/stub/pick?state={state}&amp;who={i}\">\
                 <b>{}</b><br><span>{}</span>{tags}</a></li>\n",
                escape(&u.display_name),
                escape(&u.upn),
            ));
        }
        format!(
            "<!doctype html><html><head><meta charset=\"utf-8\">\
             <title>Cairn sign-in (stub)</title><style>{CSS}</style>\
             </head><body><main><h1>Pick an account</h1>\
             <p class=\"note\">Development stand-in for Entra ID. \
             No password is asked for.</p><ul>{rows}</ul></main>\
             </body></html>"
        )
    }

    /// The person was picked: a one-time code for the callback, or the
    /// refusal a disabled account gets.
    pub fn pick(&self, who: usize) -> Result<String, String> {
        let user = self
            .users
            .get(who)
            .ok_or_else(|| "No such account.".to_owned())?;
        if !user.enabled {
            return Err(format!(
                "{} is disabled in the directory.",
                user.upn
            ));
        }
        let code = random_token();
        let mut codes = self.codes.lock().unwrap();
        codes.retain(|_, (_, at)| at.elapsed() < CODE_TTL);
        codes.insert(code.clone(), (who, Instant::now()));
        Ok(code)
    }

    /// Stands in for `Entra::finish`: the code names the person picked.
    pub fn finish(&self, code: &str) -> Result<SignedIn, String> {
        let (who, at) = self
            .codes
            .lock()
            .unwrap()
            .remove(code)
            .ok_or_else(|| "Unknown stub code.".to_owned())?;
        if at.elapsed() > CODE_TTL {
            return Err("Stub code expired.".into());
        }
        let u = &self.users[who];
        Ok(SignedIn {
            oid: u.oid,
            upn: u.upn.clone(),
            display_name: u.display_name.clone(),
            roles: u.roles.clone(),
        })
    }
}

/// A stable object ID for a sign-in name: the first 16 bytes of its
/// SHA-256, marked as a version 8 (custom) UUID.
pub fn oid_for(upn: &str) -> Uuid {
    let digest = Sha256::digest(
        format!("cairn-entra-stub:{}", upn.to_lowercase()).as_bytes(),
    );
    let bytes: [u8; 16] = digest[..16].try_into().unwrap();
    uuid::Builder::from_custom_bytes(bytes).into_uuid()
}

pub fn parse(
    text: &str,
    domain: &str,
) -> Result<Vec<StubUser>, String> {
    let mut users = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut fields = line.split('|').map(str::trim);
        let upn = match fields.next().unwrap_or_default() {
            "" => String::new(),
            u if u.contains('@') => u.to_owned(),
            u => format!("{u}@{domain}"),
        };
        let name = fields.next().unwrap_or_default();
        if upn.is_empty() || upn.ends_with('@') || name.is_empty() {
            return Err(format!(
                "line {}: want `upn | Display Name [| flags]`",
                n + 1
            ));
        }
        let mut roles = Vec::new();
        let mut enabled = true;
        for flag in fields.flat_map(|f| f.split([',', ' '])) {
            match flag {
                "" => {}
                "admin" => roles.push("Cairn.Admin".to_owned()),
                "disabled" => enabled = false,
                other => {
                    return Err(format!(
                        "line {}: unknown flag `{other}`",
                        n + 1
                    ))
                }
            }
        }
        users.push(StubUser {
            oid: oid_for(&upn),
            upn,
            display_name: name.to_owned(),
            roles,
            enabled,
        });
    }
    if users.is_empty() {
        return Err("no accounts".into());
    }
    Ok(users)
}

/// `cairn-auth` with the stub, on a free loopback port, until the
/// runtime stops: for tests. Returns its address.
pub async fn serve(
    db: sqlx::PgPool,
    stub: EntraStub,
    lifetime_secs: f64,
) -> std::io::Result<String> {
    let app = crate::server::router(
        db,
        crate::entra::Provider::Stub(stub),
        lifetime_secs,
    );
    let listener =
        tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    tokio::spawn(async move {
        axum::serve(listener, app).await.ok();
    });
    Ok(format!("http://{addr}"))
}

/// What a person at the browser does with the stub: open the sign-in
/// address the app made (`desktop::SignIn::url`), click the account
/// shown as `display_name`, and follow the redirects back to the app's
/// loopback port. For tests and screenshots. A refusal comes back as
/// the words the page shows.
pub async fn pick(
    url: &str,
    display_name: &str,
) -> Result<(), String> {
    use openidconnect::reqwest;
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;
    let fail = |e: reqwest::Error| e.to_string();
    let mut at = url::Url::parse(url).map_err(|e| e.to_string())?;
    // Each answer is a redirect, the picker, or a refusal.
    for _ in 0..6 {
        let r = http.get(at.clone()).send().await.map_err(fail)?;
        let status = r.status();
        if status.is_redirection() {
            let to = r
                .headers()
                .get("location")
                .and_then(|l| l.to_str().ok())
                .ok_or("a redirect with no location")?
                .to_owned();
            at = at.join(&to).map_err(|e| e.to_string())?;
            continue;
        }
        let body = r.text().await.map_err(fail)?;
        if !status.is_success() {
            return Err(strip_tags(&body));
        }
        if at.path() != "/stub/sign-in" {
            // The app's loopback page: signed in.
            return Ok(());
        }
        let wanted = format!("<b>{}</b>", escape(display_name));
        let link = body
            .split("<li>")
            .find(|li| li.contains(&wanted))
            .and_then(|li| li.split("href=\"").nth(1))
            .and_then(|h| h.split('"').next())
            .ok_or_else(|| {
                format!("{display_name} isn't on the page")
            })?
            .replace("&amp;", "&");
        at = at.join(&link).map_err(|e| e.to_string())?;
    }
    Err("too many redirects".into())
}

fn strip_tags(html: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    out.trim().replace("&lt;", "<")
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const CSS: &str = "body{font:15px system-ui,sans-serif;background:#f3f3f3;\
margin:0}main{max-width:420px;margin:48px auto;background:#fff;\
padding:28px 32px;border:1px solid #ddd}h1{font-size:22px;margin:0 0 6px}\
.note{color:#666;margin:0 0 18px}ul{list-style:none;padding:0;margin:0}\
li a{display:block;padding:10px 12px;border:1px solid #ddd;\
margin-bottom:8px;color:#111;text-decoration:none}\
li a:hover{background:#eef4fb;border-color:#9bc}\
li span{color:#555;font-size:13px}small{color:#a33}";

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "\
# The cast
cmendes | Carla Mendes
lortiz@cairnsystems.example | Linda Ortiz  | admin
bhartley | Ben Hartley | disabled
";

    const D: &str = "cairnsystems.example";

    #[test]
    fn reads_the_directory_file() {
        let users = parse(FILE, D).unwrap();
        assert_eq!(users.len(), 3);
        assert_eq!(users[0].display_name, "Carla Mendes");
        assert_eq!(users[0].upn, "cmendes@cairnsystems.example");
        assert_eq!(users[1].upn, "lortiz@cairnsystems.example");
        assert!(users[0].roles.is_empty() && users[0].enabled);
        assert_eq!(users[1].roles, ["Cairn.Admin"]);
        assert!(!users[2].enabled);
    }

    #[test]
    fn refuses_a_bad_line() {
        assert!(parse(" | Someone", D).is_err());
        assert!(parse("a@b.example |", D).is_err());
        assert!(parse("a@b.example | A | owner", D).is_err());
        assert!(parse("# only a comment", D).is_err());
        assert!(parse("a | A", "").is_err(), "no domain to add");
    }

    #[test]
    fn the_object_id_is_the_same_every_run() {
        let a = oid_for("CMendes@cairnsystems.example");
        assert_eq!(a, oid_for("cmendes@cairnsystems.example"));
        assert_ne!(a, oid_for("sokafor@cairnsystems.example"));
        assert_eq!(a.get_version_num(), 8);
    }

    #[test]
    fn a_picked_person_signs_in_once() {
        let stub = EntraStub::new(parse(FILE, D).unwrap());
        let code = stub.pick(1).unwrap();
        let who = stub.finish(&code).unwrap();
        assert_eq!(who.upn, "lortiz@cairnsystems.example");
        assert_eq!(who.roles, ["Cairn.Admin"]);
        assert!(stub.finish(&code).is_err(), "codes are one-time");
    }

    #[test]
    fn a_disabled_account_never_gets_a_code() {
        let stub = EntraStub::new(parse(FILE, D).unwrap());
        let err = stub.pick(2).unwrap_err();
        assert!(err.contains("disabled"), "{err}");
        assert!(stub.pick(9).is_err());
    }

    #[test]
    fn the_domain_follows_the_database() {
        let users =
            parse("pshah | Priya Shah", "tenant.example").unwrap();
        assert_eq!(users[0].upn, "pshah@tenant.example");
    }

    #[test]
    fn the_page_escapes_what_it_prints() {
        let stub = EntraStub::new(
            parse("x@y.example | <script>", D).unwrap(),
        );
        let page = stub.page("a\"b");
        assert!(!page.contains("<script>"));
        assert!(page.contains("state=a&quot;b"));
    }
}
