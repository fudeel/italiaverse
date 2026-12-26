use std::{collections::HashMap, env, fs, path::PathBuf};

pub struct Config {
    pub db: PathBuf,
    pub public: Option<String>,
    pub base: String,
    pub mode: &'static str,
    pub secret: String,
    pub webhook: String,
    /// Where the real weather comes from.
    pub weather: String,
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
        let mode = if secret.is_empty() && webhook.is_empty() {
            if public.is_none() && (!online || setting("IV_ALLOW_DEMO_ONLINE") == "true") {
                "local"
            } else {
                "disabled"
            }
        } else if webhook.starts_with("whsec_")
            && secret
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            if secret.starts_with("sk_live_") && public.is_some() {
                "live"
            } else if secret.starts_with("sk_test_") && (!online || public.is_some()) {
                "test"
            } else {
                "disabled"
            }
        } else {
            "disabled"
        };
        let weather = setting("IV_WEATHER_URL");
        Self {
            weather: if weather.is_empty() {
                "https://api.met.no/weatherapi/locationforecast/2.0/compact".into()
            } else {
                weather
            },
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
    pub fn stripe(&self) -> bool {
        matches!(self.mode, "test" | "live")
    }
}
