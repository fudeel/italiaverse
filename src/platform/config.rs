//! Everything that whoever runs the server can set from outside, and the only place in the code
//! that reads a key. The values are in `risorgimento.env` beside the program, as in the folder of
//! the project, in `.env` in the data folder of a server, or in the environment.
use super::firebase::Firebase;
use std::{collections::HashMap, env, fs, path::PathBuf, process::Command};

/// The settings that nobody else may see. Programs that the server starts never get them.
const SECRETS: [&str; 4] = [
    "FIREBASE_PRIVATE_KEY",
    "FIREBASE_KEY",
    "STRIPE_SECRET_KEY",
    "STRIPE_WEBHOOK_SECRET",
];
pub fn hide(cmd: &mut Command) {
    for key in SECRETS {
        cmd.env_remove(key);
    }
}

/// The one file with every setting. It is in the repository, without the keys.
const FILE: &str = "risorgimento.env";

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

/// The same JSON from its three parts that matter. The private key may be there as in the JSON,
/// with \n for every line end, or as all of the JSON.
fn service(project: &str, email: &str, key: &str) -> String {
    if key.starts_with('{') {
        return key.to_owned();
    }
    let key = key.replace("\\n", "\n");
    let from = key.find("-----BEGIN").unwrap_or(0);
    let key = key[from..].trim_end_matches(['"', ',', '\n', ' ']);
    serde_json::json!({
        "type":"service_account","project_id":project,"client_email":email,"private_key":key
    })
    .to_string()
}

const PEM: &str = "-----END";
/// What the last line of a value over many lines has in it.
fn ending(value: &str) -> &'static str {
    match value.trim_start_matches('"') {
        v if v.starts_with('{') => "}",
        v if v.starts_with("-----BEGIN") => PEM,
        _ => "",
    }
}
/// The lines NAME=value of a file. The JSON or the private key of Firebase may stand there over
/// many lines, on the line of its name or below it.
fn fields(text: &str) -> HashMap<String, String> {
    let mut found = HashMap::new();
    let mut last = String::new();
    // How a value over many lines ends.
    let mut end = "";
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        let value: Option<&mut String> = found.get_mut(&last);
        match value {
            Some(v) if !end.is_empty() || v.is_empty() && !ending(line).is_empty() => {
                if end == PEM {
                    v.push('\n');
                }
                *v += line;
                end = if end.is_empty() { ending(line) } else { end };
                end = if line.contains(end) { "" } else { end };
            }
            _ if line.is_empty() || line.starts_with('#') => {}
            _ => {
                let (name, value) = line
                    .split_once('=')
                    .expect("Expected NAME=value in the settings");
                let value = value.trim().trim_matches(['"', '\'']);
                last = name.trim().to_owned();
                end = ending(value);
                end = if value.contains(end) { "" } else { end };
                found.insert(last.clone(), value.to_owned());
            }
        }
    }
    found
}

impl Config {
    pub fn load(port: u16, online: bool) -> Self {
        let read = |name| match fs::read_to_string(name) {
            Ok(text) => fields(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => HashMap::new(),
            Err(e) => panic!("Cannot read {name}: {e}"),
        };
        let mut fields = read(".env");
        fields.extend(read(FILE).into_iter().filter(|(_, v)| !v.is_empty()));
        let setting = |key: &str| {
            env::var(key).unwrap_or_else(|_| fields.get(key).cloned().unwrap_or_default())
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
        let google = setting("IV_GOOGLE_URL");
        let firebase = match setting("FIREBASE_PRIVATE_KEY") {
            key if key.is_empty() => firebase(&setting("FIREBASE_KEY"), &google),
            key => {
                let [project, email] =
                    ["FIREBASE_PROJECT_ID", "FIREBASE_CLIENT_EMAIL"].map(setting);
                let all = service(&project, &email, &key);
                let made = Firebase::new(&all, &google);
                Some(made.unwrap_or_else(|e| panic!("FIREBASE_PRIVATE_KEY {e}")))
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
            firebase,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_json_of_firebase_as_it_was_pasted() {
        let json = "{\r\n  \"private_key\": \"A\\nB=\\n\",\r\n  \"client_email\": \"a@b.c\"\r\n}";
        let one = r#"{"private_key": "A\nB=\n","client_email": "a@b.c"}"#;
        for text in [
            format!(
                "\u{feff}# keys\r\nIV_X=1\r\nFIREBASE_KEY={json}\r\n\r\nSTRIPE_SECRET_KEY = 'sk'\r\n"
            ),
            format!("IV_X=1\nFIREBASE_KEY=\n\n{json}\nSTRIPE_SECRET_KEY=sk"),
            format!("STRIPE_SECRET_KEY=sk\nIV_X=1\nFIREBASE_KEY={one}"),
        ] {
            let found = fields(&text);
            assert_eq!(found.len(), 3, "{text}");
            assert_eq!(found["FIREBASE_KEY"], one, "{text}");
            assert_eq!(found["STRIPE_SECRET_KEY"], "sk", "{text}");
        }
        assert_eq!(fields("A=\n# note\nB=2")["A"], "");
    }
    #[test]
    fn reads_the_private_key_as_it_was_pasted() {
        let (begin, end) = ("-----BEGIN X-----", "-----END X-----");
        for text in [
            format!("P={begin}\\nAB=\\n{end}\\n\nQ=1"),
            format!("P=\"{begin}\\nAB=\\n{end}\\n\",\r\nQ=1"),
            format!("P=\"private_key\": \"{begin}\\nAB=\\n{end}\\n\",\nQ=1"),
            format!("P={begin}\r\nAB=\r\n{end}\r\nQ=1"),
            format!("P=\n{begin}\nAB=\n{end}\n\nQ=1"),
        ] {
            let found = fields(&text);
            assert_eq!((found.len(), found["Q"].as_str()), (2, "1"), "{text}");
            let all: serde_json::Value =
                serde_json::from_str(&service("p", "e", &found["P"])).unwrap();
            assert_eq!(all["private_key"], format!("{begin}\nAB=\n{end}"), "{text}");
            assert_eq!(
                (&all["project_id"], &all["client_email"]),
                (&"p".into(), &"e".into())
            );
        }
        assert_eq!(service("p", "e", "{\"a\":1}"), "{\"a\":1}");
    }
}
