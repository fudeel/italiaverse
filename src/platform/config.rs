//! Everything that whoever runs the server can set from outside, and the only place in the code
//! that reads a key. The values are in `.env` in the data folder or in the environment.
use super::firebase::Firebase;
use std::{collections::HashMap, env, fs, path::PathBuf, process::Command};

/// The settings that nobody else may see. Programs that the server starts never get them.
const SECRETS: [&str; 3] = ["FIREBASE_KEY", "STRIPE_SECRET_KEY", "STRIPE_WEBHOOK_SECRET"];
pub fn hide(cmd: &mut Command) {
    for key in SECRETS {
        cmd.env_remove(key);
    }
}

#[derive(Default)]
pub struct Config {
    pub db: PathBuf,
    pub public: Option<String>,
    pub base: String,
    pub mode: &'static str,
    /// The secret key of Stripe.
    pub secret: String,
    /// The signature of a webhook that somebody made by hand. Usually the server makes its own.
    pub webhook: String,
    /// Where Stripe answers.
    pub stripe: String,
    /// The accounts of Firebase, with the key of its service account.
    pub firebase: Option<Firebase>,
    /// The address of the first administrator, who begins with a user name alone.
    pub admin_email: String,
    /// Where the real weather comes from.
    pub weather: String,
}

/// The JSON of a service account, or the name of a file with it.
fn firebase(key: &str, google: &str) -> Option<Firebase> {
    if key.is_empty() {
        return None;
    }
    let text = if key.starts_with('{') {
        key.to_owned()
    } else {
        fs::read_to_string(key)
            .unwrap_or_else(|e| panic!("Cannot read the file that FIREBASE_KEY names: {e}"))
    };
    Some(Firebase::new(&text, google).unwrap_or_else(|e| panic!("FIREBASE_KEY {e}")))
}

impl Config {
    pub fn load(port: u16, online: bool) -> Self {
        let file = match fs::read_to_string(".env") {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => panic!("Cannot read .env: {e}"),
        };
        let fields: HashMap<_, _> = file
            .trim_start_matches('\u{feff}')
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with('#'))
            .map(|s| s.split_once('=').expect("Expected KEY=value in .env"))
            .map(|(k, v)| (k.trim(), v.trim().trim_matches(['"', '\''])))
            .collect();
        let setting = |key: &str| {
            env::var(key).unwrap_or_else(|_| fields.get(key).unwrap_or(&"").to_string())
        };
        let db = setting("IV_DATABASE_PATH");
        let url = setting("IV_PUBLIC_URL").trim_end_matches('/').to_owned();
        let public = (!url.is_empty()).then_some(url);
        if let Some(origin) = &public {
            let authority = origin
                .strip_prefix("https://")
                .expect("IV_PUBLIC_URL must be an HTTPS origin");
            assert!(
                !authority.is_empty()
                    && authority
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b".-:".contains(&b)),
                "Invalid IV_PUBLIC_URL"
            );
        }
        let base = public
            .clone()
            .unwrap_or_else(|| format!("http://127.0.0.1:{port}"));
        let secret = setting("STRIPE_SECRET_KEY");
        let webhook = setting("STRIPE_WEBHOOK_SECRET");
        let kind = secret
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            .then(|| secret.split('_').take(2).collect::<Vec<_>>().join("_"))
            .unwrap_or_default();
        let mode = if secret.is_empty() && webhook.is_empty() {
            if public.is_none() && (!online || setting("IV_ALLOW_DEMO_ONLINE") == "true") {
                "local"
            } else {
                "disabled"
            }
        } else if !webhook.is_empty() && !webhook.starts_with("whsec_") {
            "disabled"
        } else {
            match kind.as_str() {
                "sk_live" | "rk_live" if public.is_some() => "live",
                "sk_test" | "rk_test" if !online || public.is_some() => "test",
                _ => "disabled",
            }
        };
        let otherwise = |key: &str, usual: &str| {
            let value = setting(key);
            if value.is_empty() {
                usual.into()
            } else {
                value
            }
        };
        Self {
            weather: otherwise(
                "IV_WEATHER_URL",
                "https://api.met.no/weatherapi/locationforecast/2.0/compact",
            ),
            stripe: otherwise("IV_STRIPE_URL", "https://api.stripe.com"),
            firebase: firebase(&setting("FIREBASE_KEY"), &setting("IV_GOOGLE_URL")),
            admin_email: setting("IV_ADMIN_EMAIL").to_ascii_lowercase(),
            db: if db.is_empty() {
                "saves/italia.sqlite3".into()
            } else {
                db.into()
            },
            public,
            base,
            mode,
            secret,
            webhook,
        }
    }
    /// The wallet in use. Without payments, tokens from an administrator still work.
    pub fn wallet(&self) -> &'static str {
        match self.mode {
            "disabled" if self.public.is_some() => "live",
            "disabled" => "local",
            mode => mode,
        }
    }
    /// Whether tokens cost money, or test money, that Stripe takes.
    pub fn stripe(&self) -> bool {
        matches!(self.mode, "test" | "live")
    }
}
