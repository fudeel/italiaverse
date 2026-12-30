//! Signing in with a Google account. The browser goes to Google and comes back to a page of
//! this site with a code, which this server exchanges itself. So no page loads anything from
//! Google, and only who presses the button ever visits it.
use super::firebase::{Firebase, TOKENS};
use super::web::{Ask, encode};
use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use std::sync::{
    LazyLock,
    atomic::{AtomicBool, Ordering::Relaxed},
};

/// The page that Google sends the browser back to. The owner of the project enters this address
/// once in the console of Google.
pub(super) fn landing(cfg: &Config) -> String {
    format!("{}/game/google", cfg.base)
}
/// Google said that it does not know the address of that page yet.
static UNKNOWN: AtomicBool = AtomicBool::new(false);

/// Somebody on the way to Google and back, for ten minutes.
struct Visit {
    until: Instant,
    /// The browser that began. A link from somebody else leads nowhere.
    browser: String,
    next: String,
    step: Step,
}
enum Step {
    Asked {
        verifier: String,
        nonce: String,
    },
    /// A new player, who still has to choose a name.
    New(Claims),
}
struct Claims {
    sub: String,
    email: String,
    name: String,
}
static VISITS: LazyLock<Mutex<HashMap<String, Visit>>> = LazyLock::new(Default::default);
fn remember(visit: Visit) -> String {
    let key = crypto::random();
    let mut all = VISITS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|_, v| v.until > Instant::now());
    if all.len() >= 10_000 {
        all.clear();
    }
    all.insert(key.clone(), visit);
    key
}
fn recall(key: &str, browser: &str) -> Result<Visit> {
    let mut all = VISITS.lock().unwrap_or_else(|e| e.into_inner());
    all.remove(key)
        .filter(|v| v.until > Instant::now() && crypto::equal(&v.browser, browser))
        .ok_or_else(failed)
}
fn failed() -> Error {
    Error(422, t!("auth.google_did_not_work").into())
}
fn cookie_name(cfg: &Config) -> &'static str {
    if cfg.public.is_some() {
        "__Host-iv-google"
    } else {
        "iv_google"
    }
}

/// Whether the button leads somewhere: the provider is on, and Google knows this site.
pub(super) fn ready(cfg: &Config) -> bool {
    let Some(fb) = &cfg.firebase else {
        return false;
    };
    (cfg.public.is_some() || fb.rehearsal())
        && !UNKNOWN.load(Relaxed)
        && fb.known().is_some_and(|about| about.google.is_some())
}
/// Whether the page of this site is still missing in the console of Google.
pub(super) fn unknown() -> bool {
    UNKNOWN.load(Relaxed)
}
fn door(cfg: &Config, fb: &Firebase, client: &str, more: &[(&str, &str)]) -> String {
    let landing = landing(cfg);
    let mut url = fb.address("accounts.google.com/o/oauth2/v2/auth");
    let fields = [
        ("client_id", client),
        ("redirect_uri", &landing),
        ("response_type", "code"),
        ("scope", "openid email profile"),
    ];
    for (k, (name, value)) in fields.iter().chain(more).enumerate() {
        url += if k == 0 { "?" } else { "&" };
        url += &format!("{name}={}", encode(value));
    }
    url
}
/// Ask Google whether it accepts the address of this site. Without a clear no the button stays.
pub(super) fn look(cfg: &Config) {
    let Some(fb) = &cfg.firebase else { return };
    let Some((client, _)) = fb.known().and_then(|about| about.google) else {
        return;
    };
    if cfg.public.is_none() && !fb.rehearsal() {
        return;
    }
    let url = door(cfg, fb, &client, &[]);
    let answer = web::curl(url.split(':').next().unwrap_or_default())
        .args(["--output", web::NOWHERE, "--write-out", "%{redirect_url}"])
        .arg(url)
        .output();
    if let Ok(answer) = answer {
        let no = mismatch(&String::from_utf8_lossy(&answer.stdout));
        if no && !UNKNOWN.swap(no, Relaxed) {
            eprintln!(
                "Google does not know this site yet, so its button stays hidden. Add {} to the\n\
                authorized redirect URIs of the web client of the project {}.",
                landing(cfg),
                fb.project
            );
        }
        UNKNOWN.store(no, Relaxed);
    }
}
/// Whether Google sends a visitor to its page about an unknown address. The reason is in Base64.
fn mismatch(to: &str) -> bool {
    let reason = to.split("authError=").nth(1).unwrap_or_default();
    let reason = reason.split(['&', '%', '=']).next().unwrap_or_default();
    let words = URL_SAFE_NO_PAD.decode(reason).unwrap_or_default();
    String::from_utf8_lossy(&words).contains("redirect_uri_mismatch")
}

pub(super) fn sign_in(
    db: &mut Connection,
    cfg: &Config,
    v: &Value,
    cookies: &str,
    language: &str,
    out: &mut Option<String>,
) -> Result<Value> {
    let fb = cfg.firebase.as_ref().filter(|_| ready(cfg));
    let fb = fb.ok_or_else(failed)?;
    let (client, secret) = fb.known().and_then(|a| a.google).ok_or_else(failed)?;
    let name = cookie_name(cfg);
    let browser = cookies
        .split(';')
        .filter_map(|s| s.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map_or(String::new(), |(_, v)| crypto::digest(v));
    let until = Instant::now() + Duration::from_secs(600);
    match field(v, "op")? {
        "begin" => {
            let (token, verifier, nonce) = (crypto::random(), crypto::random(), crypto::random());
            let challenge = URL_SAFE_NO_PAD.encode(crypto::fingerprint(&verifier));
            let state = remember(Visit {
                until,
                browser: crypto::digest(&token),
                next: v["next"].as_str().unwrap_or("").chars().take(300).collect(),
                step: Step::Asked {
                    verifier,
                    nonce: nonce.clone(),
                },
            });
            *out = Some(format!(
                "{name}={token}; Path=/; Max-Age=600; HttpOnly; SameSite=Lax{}",
                if cfg.public.is_some() { "; Secure" } else { "" }
            ));
            let more = [
                ("state", state.as_str()),
                ("nonce", &nonce),
                ("code_challenge", &challenge),
                ("code_challenge_method", "S256"),
                ("prompt", "select_account"),
            ];
            Ok(json!({"url":door(cfg,fb,&client,&more)}))
        }
        "finish" => {
            let visit = recall(field(v, "state")?, &browser)?;
            let Step::Asked { verifier, nonce } = &visit.step else {
                return Err(failed());
            };
            let answer = Ask::new("POST", fb.address(TOKENS))
                .form(&[
                    ("grant_type", "authorization_code".into()),
                    ("code", field(v, "code")?.into()),
                    ("client_id", client.clone()),
                    ("client_secret", secret),
                    ("redirect_uri", landing(cfg)),
                    ("code_verifier", verifier.clone()),
                ])
                .send()
                .map_err(|e| {
                    eprintln!("Google did not take a sign-in: {e}");
                    failed()
                })?;
            let claims = read(field(&answer, "id_token")?, &client, nonce).ok_or_else(failed)?;
            let next = visit.next.clone();
            if let Some((id, replaced)) = member(db, fb, &claims, language)? {
                let tx = transaction(db)?;
                let mut result = auth::admit(&tx, cfg, &id, out)?;
                tx.commit()?;
                (result["next"], result["replaced"]) = (json!(next), json!(replaced));
                return Ok(result);
            }
            if !settings::signups(db)? {
                return Err(Error(403, t!("auth.new_accounts_closed_now").into()));
            }
            // Other players see the name, so nobody gets their real one without a word.
            let (email, name) = (claims.email.clone(), claims.name.clone());
            let ticket = remember(Visit {
                step: Step::New(claims),
                until,
                ..visit
            });
            Ok(json!({"ticket":ticket,"email":email,"name":name,"next":next}))
        }
        "register" => {
            let name = auth::name(v)?;
            let ticket = field(v, "ticket")?;
            let visit = recall(ticket, &browser)?;
            let Step::New(claims) = &visit.step else {
                return Err(failed());
            };
            if !settings::signups(db)? {
                return Err(Error(403, t!("auth.new_accounts_closed_now").into()));
            }
            if exists(db, "SELECT 1 FROM accounts WHERE email=?1", [&claims.email])? {
                return Err(auth::taken());
            }
            let id = crypto::random();
            let who = (id.as_str(), claims.email.as_str(), name);
            let p = members::found(db, fb, who, false, None)?;
            link(fb, &p.uid, claims, json!({"emailVerified":p.verified}))
                .map_err(members::refused)?;
            let tx = transaction(db)?;
            auth::insert(&tx, &id, &claims.email, name, members::KEPT)?;
            members::note(&tx, &id, &p)?;
            tx.execute(
                "UPDATE identities SET google=?1 WHERE account_id=?2",
                params![claims.sub, id],
            )?;
            if !p.verified {
                mirror::touch(&tx, "verify", &id, language)?;
            }
            mirror::touch(&tx, "user", &id, "")?;
            let mut result = auth::admit(&tx, cfg, &id, out)?;
            tx.commit()?;
            result["next"] = json!(visit.next);
            Ok(result)
        }
        _ => Err(failed()),
    }
}
/// What Google says about whoever signed in. The statement came straight from Google over HTTPS,
/// so its signature adds nothing.
fn read(token: &str, client: &str, nonce: &str) -> Option<Claims> {
    let v = URL_SAFE_NO_PAD.decode(token.split('.').nth(1)?).ok()?;
    let v: Value = serde_json::from_slice(&v).ok()?;
    let issuer = v["iss"].as_str()?.trim_start_matches("https://");
    let good = issuer == "accounts.google.com"
        && v["aud"] == client
        && v["nonce"] == nonce
        && v["exp"].as_i64()? > now()
        && v["email_verified"] == true;
    let email = auth::email(&v).ok().filter(|_| good)?;
    let first = v["given_name"].as_str().unwrap_or_default().trim();
    let name = versalis::lobby::valid_name(first).then_some(first);
    Some(Claims {
        sub: v["sub"].as_str().filter(|s| !s.is_empty())?.into(),
        email,
        name: name.unwrap_or_default().into(),
    })
}
fn link(fb: &Firebase, uid: &str, claims: &Claims, mut fields: Value) -> web::Answer<()> {
    fields["linkProviderUserInfo"] =
        json!({"providerId":"google.com","rawId":claims.sub,"email":claims.email});
    fb.update(uid, fields)
}
/// The account of whoever comes from Google, and whether its old password ended with this.
/// Google opens the account, but only the link in the email makes its address a verified one.
fn member(
    db: &mut Connection,
    fb: &Firebase,
    claims: &Claims,
    language: &str,
) -> Result<Option<(String, bool)>> {
    let known = "SELECT i.account_id FROM identities i JOIN accounts a ON a.id=i.account_id WHERE i.google=?1 AND a.password_hash<>''";
    let known: Option<String> = db
        .query_row(known, [&claims.sub], |r| r.get(0))
        .optional()?;
    if let Some(id) = known {
        return Ok(Some((id, false)));
    }
    let account: Option<String> = db
        .query_row(
            "SELECT id FROM accounts WHERE email=?1 AND password_hash<>''",
            [&claims.email],
            |r| r.get(0),
        )
        .optional()?;
    let Some(id) = account else {
        return Ok(None);
    };
    let uid = members::ensure(db, fb, &id)?.ok_or_else(failed)?;
    let proven = "SELECT 1 FROM identities WHERE account_id=?1 AND verified=1";
    let proven = exists(db, proven, [&id])?;
    // Anybody can sign up with the address of somebody else. Google has now said whose it is,
    // so whatever was there before that opens the account no longer.
    let fields = if proven {
        json!({})
    } else {
        json!({"emailVerified":false,"deleteProvider":["password"]})
    };
    link(fb, &uid, claims, fields).map_err(members::refused)?;
    let tx = transaction(db)?;
    tx.execute(
        "UPDATE identities SET google=?1 WHERE account_id=?2",
        params![claims.sub, id],
    )?;
    if !proven {
        auth::reset(&tx, &id, members::KEPT)?;
        tx.execute(
            "UPDATE identities SET password=0 WHERE account_id=?1",
            [&id],
        )?;
        mirror::touch(&tx, "verify", &id, language)?;
        mirror::touch(&tx, "user", &id, "")?;
    }
    tx.commit()?;
    Ok(Some((id, !proven)))
}

#[test]
fn an_unknown_address() {
    let error = "https://accounts.google.com/signin/oauth/error?authError=ChVyZWRpcmVjdF91cmlfbWlzbWF0Y2g%3D&client_id=a";
    assert!(mismatch(error));
    for fine in [
        "",
        "https://accounts.google.com/v3/signin/identifier?client_id=a",
    ] {
        assert!(!mismatch(fine));
    }
}
#[test]
fn only_statements_for_this_site_count() {
    let token = |change: Value| {
        let mut v = json!({"iss":"https://accounts.google.com","aud":"client","nonce":"n","exp":now()+60,
            "sub":"1234","email":"Ada@Example.org","email_verified":true,"given_name":"Ada"});
        for (k, new) in change.as_object().unwrap() {
            v[k] = new.clone();
        }
        format!("x.{}.y", URL_SAFE_NO_PAD.encode(v.to_string()))
    };
    let good = read(&token(json!({})), "client", "n").unwrap();
    assert_eq!(
        (good.sub.as_str(), good.email.as_str(), good.name.as_str()),
        ("1234", "ada@example.org", "Ada")
    );
    assert_eq!(
        read(&token(json!({"given_name":"<b>"})), "client", "n")
            .unwrap()
            .name,
        ""
    );
    for wrong in [
        json!({"iss":"https://other.example"}),
        json!({"aud":"another"}),
        json!({"nonce":"m"}),
        json!({"exp":now() - 1}),
        json!({"email_verified":false}),
        json!({"email":"no address"}),
        json!({"sub":""}),
    ] {
        assert!(read(&token(wrong), "client", "n").is_none());
    }
}
