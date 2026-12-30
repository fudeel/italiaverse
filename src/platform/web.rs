//! Requests to Google and Stripe with the curl of the system, which knows whom to trust. Keys
//! and personal data go through its standard input, so they are in no list of processes.
use super::*;
use std::{
    io::Write,
    process::{Command as Process, Stdio},
};

/// The curl of the system. It never gets the keys of this server from the environment.
pub(super) fn curl(protocol: &str) -> Process {
    #[cfg(windows)]
    let curl = std::path::PathBuf::from(
        std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()),
    )
    .join("System32/curl.exe");
    #[cfg(not(windows))]
    let curl = "/usr/bin/curl";
    let mut cmd = Process::new(curl);
    cmd.args(["-q", "--silent", "--max-time", "10"])
        .args(["--connect-timeout", "3", "--proto"])
        .arg(format!("={protocol}"));
    config::hide(&mut cmd);
    cmd
}

/// Where an answer goes that nobody reads.
pub(super) const NOWHERE: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

/// Why a request came to nothing: what the service answered, or nothing at all.
#[derive(Debug, Default)]
pub(super) struct Refusal {
    /// The status of HTTP, or 0 when nobody answered.
    pub status: u16,
    pub body: Value,
}
impl Refusal {
    /// The word that Google or Stripe has for the reason, such as EMAIL_EXISTS.
    pub fn reason(&self) -> &str {
        let e = &self.body["error"];
        [&e["code"], &e["message"], e]
            .into_iter()
            .find_map(Value::as_str)
            .and_then(|s| s.split([' ', ':']).next())
            .unwrap_or_default()
    }
}
/// For the console of the server. The answers of these services repeat no key.
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.status == 0 {
            return f.write_str("no answer");
        }
        let e = &self.body["error"];
        let text = [&e["message"], &self.body["error_description"], e]
            .into_iter()
            .find_map(Value::as_str)
            .unwrap_or("no reason given");
        write!(f, "{} {text}", self.status)
    }
}
pub(super) type Answer<T = Value> = std::result::Result<T, Refusal>;

pub(super) struct Ask {
    url: String,
    lines: Vec<String>,
}
/// A value in the configuration that curl reads.
fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out + "\""
}
impl Ask {
    pub fn new(method: &str, url: String) -> Self {
        let lines = vec![
            format!("request = {}", quote(method)),
            format!("url = {}", quote(&url)),
        ];
        Self { url, lines }
    }
    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.lines
            .push(format!("header = {}", quote(&format!("{name}: {value}"))));
        self
    }
    pub fn json(self, body: &Value) -> Self {
        self.header("Content-Type", "application/json")
            .data(&body.to_string())
    }
    pub fn form<K: AsRef<str>>(self, fields: &[(K, String)]) -> Self {
        let fields: Vec<_> = fields
            .iter()
            .map(|(k, v)| format!("{}={}", encode(k.as_ref()), encode(v)))
            .collect();
        self.data(&fields.join("&"))
    }
    fn data(mut self, text: &str) -> Self {
        self.lines.push(format!("data-raw = {}", quote(text)));
        self
    }
    pub fn send(self) -> Answer {
        let nobody = |_| Refusal::default();
        let mut child = curl(self.url.split(':').next().unwrap_or_default())
            .args(["--config", "-", "--write-out", "\n%{http_code}"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(nobody)?;
        let text = self.lines.join("\n") + "\n";
        let wrote = child.stdin.take().unwrap().write_all(text.as_bytes());
        let output = child.wait_with_output().map_err(nobody)?;
        wrote.map_err(nobody)?;
        let text = String::from_utf8_lossy(&output.stdout);
        let (body, status) = text.rsplit_once('\n').unwrap_or_default();
        let status = status.parse().unwrap_or(0);
        if !output.status.success() || status == 0 {
            return Err(Refusal::default());
        }
        let body = serde_json::from_str(body).unwrap_or_default();
        if (200..300).contains(&status) {
            Ok(body)
        } else {
            Err(Refusal { status, body })
        }
    }
}
/// A value in an address or a form.
pub(super) fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

#[test]
fn requests_and_refusals() {
    let ask = Ask::new("POST", "https://example.org/v1".into())
        .header("Authorization", "Bearer x")
        .json(&json!({"text":"a \"b\"\\\n"}));
    assert_eq!(
        ask.lines[2..],
        [
            r#"header = "Authorization: Bearer x""#,
            r#"header = "Content-Type: application/json""#,
            r#"data-raw = "{\"text\":\"a \\\"b\\\"\\\\\\n\"}""#
        ]
    );
    let ask = Ask::new("POST", String::new()).form(&[("a[b]", "1 & 2".into()), ("c", "è".into())]);
    assert_eq!(
        ask.lines[2],
        r#"data-raw = "a%5Bb%5D=1%20%26%202&c=%C3%A8""#
    );
    let refused = |status, body| Refusal { status, body };
    let google = refused(
        400,
        json!({"error":{"code":400,"message":"WEAK_PASSWORD : At least 6"}}),
    );
    assert_eq!(google.reason(), "WEAK_PASSWORD");
    let oauth = refused(
        400,
        json!({"error":"invalid_grant","error_description":"Bad Request"}),
    );
    assert_eq!(oauth.reason(), "invalid_grant");
    assert_eq!(oauth.to_string(), "400 Bad Request");
    let stripe = refused(
        400,
        json!({"error":{"code":"resource_missing","message":"No such price: 'x'"}}),
    );
    assert_eq!(stripe.reason(), "resource_missing");
    assert_eq!(stripe.to_string(), "400 No such price: 'x'");
    assert_eq!(Refusal::default().to_string(), "no answer");
}
