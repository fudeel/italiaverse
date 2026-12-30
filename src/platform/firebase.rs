//! Firebase, as far as this server uses it: the accounts of Authentication, the verification and
//! password emails, and documents in Firestore. Everything goes from this server to Google with
//! the key of a service account. The browser of a player never talks to Firebase.
use super::web::{Answer, Ask, Refusal, encode};
use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rsa::{
    RsaPrivateKey,
    pkcs1v15::SigningKey,
    pkcs8::DecodePrivateKey,
    sha2::Sha256,
    signature::{SignatureEncoding, Signer},
};
use std::sync::{Mutex, MutexGuard};

const IDENTITY: &str = "identitytoolkit.googleapis.com";
const FIRESTORE: &str = "firestore.googleapis.com";
pub(super) const TOKENS: &str = "oauth2.googleapis.com/token";

/// What the project says about itself.
#[derive(Clone, Debug)]
pub(super) struct About {
    /// Names the project in the requests that a browser could make too. It opens nothing.
    pub key: String,
    /// The sites that a link in an email may lead back to.
    pub sites: Vec<String>,
    /// Whether players can sign in with an address and a password.
    pub email: bool,
    /// The client for signing in with Google, when the provider is on.
    pub google: Option<(String, String)>,
}
/// A user of Firebase Authentication.
#[derive(Clone, Debug)]
pub(super) struct Person {
    pub uid: String,
    pub email: String,
    pub name: String,
    pub verified: bool,
    pub password: bool,
    /// When the password last changed, in milliseconds.
    pub changed: i64,
}
pub struct Firebase {
    pub(super) project: String,
    account: String,
    key: SigningKey<Sha256>,
    /// Another server in the place of Google, for the tests.
    instead: String,
    token: Mutex<Option<(String, Instant)>>,
    about: Mutex<Option<About>>,
}

fn open<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|e| e.into_inner())
}
fn person(v: &Value) -> Option<Person> {
    let text = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
    let providers = v["providerUserInfo"].as_array();
    Some(Person {
        uid: v["localId"].as_str()?.to_owned(),
        email: text("email"),
        name: text("displayName"),
        verified: v["emailVerified"] == true,
        password: providers.is_some_and(|p| p.iter().any(|p| p["providerId"] == "password")),
        // A number, which some answers write as a text.
        changed: v["passwordUpdatedAt"]
            .as_f64()
            .map(|n| n as i64)
            .or_else(|| v["passwordUpdatedAt"].as_str()?.parse().ok())
            .unwrap_or(0),
    })
}
impl Firebase {
    /// Read the file that the console of Firebase makes for a service account.
    pub(super) fn new(text: &str, instead: &str) -> std::result::Result<Self, &'static str> {
        let v: Value = serde_json::from_str(text).map_err(|_| {
            "is not the JSON of a service account. Write the whole file on one line, or its name"
        })?;
        let part = |k: &str| {
            v[k].as_str()
                .filter(|s| !s.is_empty())
                .ok_or("misses a part of the service account")
        };
        let project = part("project_id")?.to_owned();
        if v["type"] != "service_account" || !project.bytes().all(|b| b.is_ascii_graphic()) {
            return Err("is not the key of a service account");
        }
        let key = RsaPrivateKey::from_pkcs8_pem(part("private_key")?)
            .map_err(|_| "holds a private key that cannot be read")?;
        Ok(Self {
            project,
            account: part("client_email")?.to_owned(),
            key: SigningKey::new(key),
            instead: instead.trim_end_matches('/').to_owned(),
            token: Mutex::default(),
            about: Mutex::default(),
        })
    }
    /// Whether another server stands in for Google.
    pub(super) fn rehearsal(&self) -> bool {
        !self.instead.is_empty()
    }
    pub(super) fn address(&self, place: &str) -> String {
        if self.rehearsal() {
            format!("{}/{place}", self.instead)
        } else {
            format!("https://{place}")
        }
    }
    /// A statement of this server, signed with its key.
    fn sign(&self, claims: Value) -> String {
        let part = |v: Value| URL_SAFE_NO_PAD.encode(v.to_string());
        let text = part(json!({"alg":"RS256","typ":"JWT"})) + "." + &part(claims);
        let signature = self.key.sign(text.as_bytes()).to_bytes();
        text + "." + &URL_SAFE_NO_PAD.encode(signature)
    }
    /// The pass for the interfaces of Google. It lasts an hour.
    fn token(&self) -> Answer<String> {
        let mut kept = open(&self.token);
        if let Some((token, until)) = &*kept
            && *until > Instant::now()
        {
            return Ok(token.clone());
        }
        let claims = json!({
            "iss":self.account,"aud":format!("https://{TOKENS}"),"iat":now(),"exp":now()+3600,
            "scope":"https://www.googleapis.com/auth/cloud-platform https://www.googleapis.com/auth/firebase https://www.googleapis.com/auth/datastore"
        });
        let grant = "urn:ietf:params:oauth:grant-type:jwt-bearer";
        let answer = Ask::new("POST", self.address(TOKENS))
            .form(&[
                ("grant_type", grant.into()),
                ("assertion", self.sign(claims)),
            ])
            .send()?;
        let token = answer["access_token"].as_str().ok_or_else(strange)?;
        let life = answer["expires_in"].as_u64().unwrap_or(3600);
        let until = Instant::now() + Duration::from_secs(life.saturating_sub(120));
        *kept = Some((token.to_owned(), until));
        Ok(token.to_owned())
    }
    fn call(&self, method: &str, place: &str, body: Option<&Value>) -> Answer {
        let send = || {
            let mut ask = Ask::new(method, self.address(place))
                .header("Authorization", &format!("Bearer {}", self.token()?));
            if let Some(body) = body {
                ask = ask.json(body);
            }
            ask.send()
        };
        match send() {
            // The pass can end early, such as after a change of its rights.
            Err(e) if e.status == 401 => {
                *open(&self.token) = None;
                send()
            }
            other => other,
        }
    }
    /// A request that a browser could make too. `language` is the one of the email it sends.
    fn public(&self, verb: &str, language: &str, body: &Value) -> Answer {
        let key = self.about()?.key;
        let place = format!("{IDENTITY}/v1/accounts:{verb}?key={}", encode(&key));
        let mut ask = Ask::new("POST", self.address(&place)).json(body);
        if !language.is_empty() {
            ask = ask.header("X-Firebase-Locale", language);
        }
        ask.send()
    }
    fn accounts(&self, verb: &str, body: &Value) -> Answer {
        let place = format!("{IDENTITY}/v1/projects/{}/accounts{verb}", self.project);
        self.call("POST", &place, Some(body))
    }

    /// What the project said before, without asking it.
    pub(super) fn known(&self) -> Option<About> {
        open(&self.about).clone()
    }
    pub(super) fn about(&self) -> Answer<About> {
        if let Some(about) = &*open(&self.about) {
            return Ok(about.clone());
        }
        self.renew()
    }
    /// Ask again, because the owner can change the project at any time.
    pub(super) fn renew(&self) -> Answer<About> {
        let place = format!("{IDENTITY}/admin/v2/projects/{}", self.project);
        let v = self.call("GET", &format!("{place}/config"), None)?;
        let google = format!("{place}/defaultSupportedIdpConfigs/google.com");
        let google = match self.call("GET", &google, None) {
            Ok(g) if g["enabled"] == true => {
                let part = |k: &str| g[k].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
                part("clientId").zip(part("clientSecret"))
            }
            Ok(_) => None,
            Err(e) if e.status == 404 => None,
            Err(e) => return Err(e),
        };
        let about = About {
            key: v["client"]["apiKey"].as_str().ok_or_else(strange)?.into(),
            email: v["signIn"]["email"]["enabled"] == true,
            sites: serde_json::from_value(v["authorizedDomains"].clone()).unwrap_or_default(),
            google,
        };
        *open(&self.about) = Some(about.clone());
        Ok(about)
    }
    /// Let the links in the emails lead back to this site.
    pub(super) fn allow(&self, site: &str) -> Answer<()> {
        let mut sites = self.about()?.sites;
        if sites.iter().any(|s| s == site) {
            return Ok(());
        }
        sites.push(site.to_owned());
        let place = format!(
            "{IDENTITY}/admin/v2/projects/{}/config?updateMask=authorizedDomains",
            self.project
        );
        self.call("PATCH", &place, Some(&json!({"authorizedDomains":sites})))?;
        self.renew().map(|_| ())
    }

    /// Create a user. Without a password they set one through an email or come in with Google.
    pub(super) fn create(
        &self,
        uid: &str,
        email: &str,
        name: &str,
        verified: bool,
        password: Option<&str>,
    ) -> Answer<()> {
        let mut body =
            json!({"localId":uid,"email":email,"displayName":name,"emailVerified":verified});
        if let Some(password) = password {
            body["password"] = json!(password);
        }
        self.accounts("", &body).map(|_| ())
    }
    /// Change some fields of a user.
    pub(super) fn update(&self, uid: &str, mut fields: Value) -> Answer<()> {
        fields["localId"] = json!(uid);
        self.accounts(":update", &fields).map(|_| ())
    }
    pub(super) fn delete(&self, uid: &str) -> Answer<()> {
        match self.accounts(":delete", &json!({"localId":uid})) {
            Err(e) if e.reason() != "USER_NOT_FOUND" => Err(e),
            _ => Ok(()),
        }
    }
    fn find(&self, by: Value) -> Answer<Option<Person>> {
        Ok(person(&self.accounts(":lookup", &by)?["users"][0]))
    }
    pub(super) fn user(&self, uid: &str) -> Answer<Option<Person>> {
        self.find(json!({"localId":[uid]}))
    }
    pub(super) fn named(&self, email: &str) -> Answer<Option<Person>> {
        self.find(json!({"email":[email]}))
    }
    /// The user that this password opens.
    pub(super) fn enter(&self, email: &str, password: &str) -> Answer<String> {
        let body = json!({"email":email,"password":password,"returnSecureToken":true});
        let v = self.public("signInWithPassword", "", &body)?;
        Ok(v["localId"].as_str().ok_or_else(strange)?.to_owned())
    }
    /// Send the email with the link that confirms the address of a user.
    pub(super) fn confirm(&self, uid: &str, language: &str, back: Option<&str>) -> Answer<()> {
        // Only the user can ask for this email, so the server signs in as that user first.
        let token = self.sign(json!({
            "iss":self.account,"sub":self.account,"uid":uid,"iat":now(),"exp":now()+600,
            "aud":format!("https://{IDENTITY}/google.identity.identitytoolkit.v1.IdentityToolkit")
        }));
        let body = json!({"token":token,"returnSecureToken":true});
        let v = self.public("signInWithCustomToken", "", &body)?;
        self.mail(
            json!({"requestType":"VERIFY_EMAIL","idToken":v["idToken"]}),
            language,
            back,
        )
    }
    /// Send the email with the link for a new password.
    pub(super) fn forgot(&self, email: &str, language: &str, back: Option<&str>) -> Answer<()> {
        self.mail(
            json!({"requestType":"PASSWORD_RESET","email":email}),
            language,
            back,
        )
    }
    fn mail(&self, mut body: Value, language: &str, back: Option<&str>) -> Answer<()> {
        let plain = body.clone();
        if let Some(back) = back {
            body["continueUrl"] = json!(back);
        }
        match self.public("sendOobCode", language, &body) {
            // The link in the email works without the way back too.
            Err(e) if back.is_some() && e.reason().ends_with("_CONTINUE_URI") => {
                self.public("sendOobCode", language, &plain).map(|_| ())
            }
            other => other.map(|_| ()),
        }
    }

    fn document(&self, collection: &str, id: &str) -> String {
        format!(
            "{FIRESTORE}/v1/projects/{}/databases/(default)/documents/{collection}/{id}",
            self.project
        )
    }
    /// Write these fields of a document and leave its other fields as they are.
    pub(super) fn save(&self, collection: &str, id: &str, fields: &Value) -> Answer<()> {
        let mut place = self.document(collection, id);
        let mut typed = serde_json::Map::new();
        for (k, v) in fields.as_object().into_iter().flatten() {
            let mark = if typed.is_empty() { '?' } else { '&' };
            place += &format!("{mark}updateMask.fieldPaths={k}");
            typed.insert(k.clone(), field_value(v));
        }
        self.call("PATCH", &place, Some(&json!({"fields":typed})))
            .map(|_| ())
    }
    pub(super) fn forget(&self, collection: &str, id: &str) -> Answer<()> {
        self.call("DELETE", &self.document(collection, id), None)
            .map(|_| ())
    }
    /// Whether the database is there and open to this server.
    pub(super) fn storage(&self) -> Answer<()> {
        match self.call("GET", &self.document("users", "none"), None) {
            // The document is missing, not the database.
            Err(e) if e.status == 404 && e.to_string().contains("/documents/") => Ok(()),
            other => other.map(|_| ()),
        }
    }
}
fn strange() -> Refusal {
    Refusal {
        status: 502,
        body: json!({"error":"UNEXPECTED_ANSWER"}),
    }
}
/// A value as Firestore writes it. A moment in Unix seconds comes as `{"at":seconds}`.
fn field_value(v: &Value) -> Value {
    match v {
        Value::Null => json!({"nullValue":null}),
        Value::Bool(b) => json!({"booleanValue":b}),
        Value::Number(n) => json!({"integerValue":n.to_string()}),
        Value::Object(o) if o.contains_key("at") => {
            json!({"timestampValue":moment(o["at"].as_i64().unwrap_or(0))})
        }
        other => json!({"stringValue":other.as_str().unwrap_or_default()}),
    }
}
/// Unix seconds as a date and a time in UTC.
pub(super) fn moment(at: i64) -> String {
    let (days, rest) = (at.div_euclid(86400), at.rem_euclid(86400));
    // Years that begin in March have the odd day of a leap year at their end.
    let z = days + 719_468;
    let (era, day) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let rest_of_year = day - (365 * year + year / 4 - year / 100);
    let m = (5 * rest_of_year + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    format!(
        "{:04}-{month:02}-{:02}T{:02}:{:02}:{:02}Z",
        era * 400 + year + i64::from(month <= 2),
        rest_of_year - (153 * m + 2) / 5 + 1,
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

/// A project that is nowhere, and its key.
#[cfg(test)]
pub(super) fn sample() -> (Firebase, RsaPrivateKey) {
    use rsa::pkcs8::EncodePrivateKey;
    let key = RsaPrivateKey::new(&mut rsa::rand_core::OsRng, 1024).unwrap();
    let pem = key.to_pkcs8_pem(Default::default()).unwrap();
    let file = json!({"type":"service_account","project_id":"sample","client_email":"a@sample.invalid",
        "private_key":pem.as_str()});
    (Firebase::new(&file.to_string(), "").unwrap(), key)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_account_signs() {
        let (f, key) = sample();
        let token = f.sign(json!({"iss":"a"}));
        let parts: Vec<_> = token.split('.').collect();
        let text = format!("{}.{}", parts[0], parts[1]);
        let signature = URL_SAFE_NO_PAD.decode(parts[2]).unwrap();
        use rsa::{pkcs1v15, signature::Verifier};
        let public = pkcs1v15::VerifyingKey::<Sha256>::new(key.to_public_key());
        let signature = pkcs1v15::Signature::try_from(signature.as_slice()).unwrap();
        public.verify(text.as_bytes(), &signature).unwrap();
        let claims = URL_SAFE_NO_PAD.decode(parts[1]).unwrap();
        assert_eq!(claims, br#"{"iss":"a"}"#);
        assert_eq!(f.address("a.example/b"), "https://a.example/b");
        // The message about a wrong key never repeats it.
        for (wrong, why) in [
            (json!("text"), "misses"),
            (json!({"type":"authorized_user"}), "misses"),
            (
                json!({"type":"service_account","project_id":"a","private_key":"x","client_email":"b"}),
                "cannot be read",
            ),
        ] {
            let error = Firebase::new(&wrong.to_string(), "").err().unwrap();
            assert!(error.contains(why), "{error}");
        }
    }
    #[test]
    fn dates_and_values_of_firestore() {
        for (at, text) in [
            (0, "1970-01-01T00:00:00Z"),
            (951_782_399, "2000-02-28T23:59:59Z"),
            (951_782_400, "2000-02-29T00:00:00Z"),
            (1_798_561_465, "2026-12-29T16:24:25Z"),
            (1_830_297_600, "2028-01-01T00:00:00Z"),
        ] {
            assert_eq!(moment(at), text);
        }
        assert_eq!(field_value(&json!(5)), json!({"integerValue":"5"}));
        assert_eq!(
            field_value(&json!({"at":0})),
            json!({"timestampValue":"1970-01-01T00:00:00Z"})
        );
    }
}
