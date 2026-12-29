//! risorgimento-deploy.exe: a double-click installs the game on the server, updates it, turns HTTPS
//! on for it, or gives it the keys of Firebase and Stripe.
//!
//! It asks for the address of the server and remembers it, and shows a menu. Then it signs in
//! with the ssh of Windows and runs `server.sh` there, which gets the newest version from GitHub,
//! or hands over to `https.sh` or `keys.sh`. Dropping a risorgimento-linux.run on the program installs that file
//! instead, without the menu.
//!
//! The password goes from the keyboard straight to ssh. This program never sees it. To work
//! without it the next time, it makes a key for this computer, if the user agrees.
use std::{
    env, fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::{IpAddr, Ipv4Addr, TcpStream, ToSocketAddrs},
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
    time::Duration,
};

const SERVER: &str = include_str!("../server.sh");
const HTTPS: &str = include_str!("../https.sh");
const KEYS: &str = include_str!("../keys.sh");

/// Where a server answers. The port is the one for ssh.
#[derive(Clone, Debug, PartialEq)]
struct Address {
    host: String,
    port: u16,
}
impl Address {
    /// An IP or a name, with a port after a colon if it is not the usual one.
    fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        let (host, port) = match text.split_once(':') {
            Some((host, port)) => (host, port.parse().ok().filter(|&p| p > 0)?),
            None => (text, 22),
        };
        // It becomes an argument of ssh, so nothing in it may look like an option.
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
        let numbers = host.chars().all(|c| c.is_ascii_digit() || c == '.');
        let valid = !host.is_empty()
            && host.len() < 254
            && host.chars().all(plain)
            && !host.starts_with(['-', '.'])
            && (!numbers || host.parse::<std::net::Ipv4Addr>().is_ok());
        valid.then(|| Self {
            host: host.to_owned(),
            port,
        })
    }
}
impl std::fmt::Display for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.port {
            22 => write!(f, "{}", self.host),
            port => write!(f, "{}:{port}", self.host),
        }
    }
}

/// What the program remembers, in a small text file that can also be changed by hand.
#[derive(Default)]
struct Settings {
    server: Option<Address>,
    /// Whether this computer has a key. None until the user was asked.
    key: Option<bool>,
}
impl Settings {
    fn file() -> Option<PathBuf> {
        let folder = env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| Some(env::home_dir()?.join(".config")))?;
        Some(folder.join("risorgimento").join("deploy.txt"))
    }
    fn read(text: &str) -> Self {
        let mut s = Self::default();
        for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
            match (name.trim(), value.trim()) {
                ("server", value) => s.server = Address::read(value),
                ("key", value) => s.key = Some(value == "yes"),
                _ => {}
            }
        }
        s
    }
    fn write(&self) -> String {
        let mut text = String::new();
        if let Some(server) = &self.server {
            text += &format!("server={server}\n");
        }
        if let Some(key) = self.key {
            text += &format!("key={}\n", if key { "yes" } else { "no" });
        }
        text
    }
    fn load() -> Self {
        let text = Self::file().and_then(|f| fs::read_to_string(f).ok());
        Self::read(&text.unwrap_or_default())
    }
    fn save(&self) {
        let done = Self::file().map(|f| {
            fs::create_dir_all(f.parent().unwrap()).and_then(|()| fs::write(&f, self.write()))
        });
        if !matches!(done, Some(Ok(()))) {
            println!("These choices could not be saved, so the next start asks again.");
        }
    }
}

/// What the scripts can do on the server.
enum Task {
    /// Install or update the game, from this file if there is one.
    Update(Vec<u8>),
    /// Players use https:// with this name, which is a domain or the same IP.
    Https(String, Ipv4Addr),
    /// Players use plain http:// again.
    Http,
    /// The game gets these lines for its settings, with the keys of Firebase and Stripe.
    Keys(String),
}
impl Task {
    /// The words after the key on the command line of `server.sh`.
    fn words(&self) -> String {
        match self {
            Task::Update(_) => "update".into(),
            Task::Https(name, ip) => format!("https {name} {ip}"),
            Task::Http => "http".into(),
            Task::Keys(_) => "keys".into(),
        }
    }
    /// What travels to the server beside the scripts, and the name of the file for it.
    fn load(&self) -> (&'static str, &[u8]) {
        match self {
            Task::Update(game) => ("game.run", game),
            Task::Keys(lines) => ("keys", lines.as_bytes()),
            _ => ("game.run", &[]),
        }
    }
}

/// A domain as people type or paste it, such as https://Play.example.org/, as a plain name.
fn read_domain(text: &str) -> Option<String> {
    let text = text.trim().to_ascii_lowercase();
    let text = text.strip_prefix("https://").unwrap_or(&text);
    let text = text.strip_prefix("http://").unwrap_or(text);
    let name = text.split('/').next()?.trim_end_matches('.');
    // It becomes a word of a command on the server.
    let part = |p: &str| {
        (1..64).contains(&p.len())
            && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !p.starts_with('-')
            && !p.ends_with('-')
    };
    let last = name.rsplit('.').next()?;
    let valid = name.len() < 254
        && name.contains('.')
        && name.split('.').all(part)
        && last.chars().any(|c| c.is_ascii_alphabetic());
    valid.then(|| name.to_owned())
}
/// The addresses that the DNS has for a name, as far as this computer knows.
fn addresses(name: &str) -> Vec<Ipv4Addr> {
    let mut found: Vec<_> = (name, 443)
        .to_socket_addrs()
        .into_iter()
        .flatten()
        .filter_map(|a| match a.ip() {
            IpAddr::V4(ip) => Some(ip),
            IpAddr::V6(_) => None,
        })
        .collect();
    found.sort();
    found.dedup();
    found
}
/// What is wrong with the DNS of a domain that should lead to the server.
fn dns_problem(name: &str, found: &[Ipv4Addr], ip: Ipv4Addr) -> Option<String> {
    if found == [ip] {
        return None;
    }
    let now = if found.is_empty() {
        format!("{name} does not lead to any server yet.")
    } else {
        let list: Vec<_> = found.iter().map(Ipv4Addr::to_string).collect();
        format!(
            "{name} leads to {}, not to this server.",
            list.join(" and ")
        )
    };
    Some(format!(
        "{now}\n\
         Where you bought the domain, open its DNS settings. There, {name} needs one record\n  \
           of type A with the value {ip}\n\
         and no other record of type A or AAAA. A change can take an hour to arrive here.\n\
         Then choose this again. Nothing was changed on the server."
    ))
}

/// The service account of Firebase on one line, as the settings of the game need it. A string in
/// JSON has no line ends of its own.
fn read_firebase(json: &str) -> Option<String> {
    let line = json
        .trim_start_matches('\u{feff}')
        .replace(['\r', '\n'], " ");
    let line = line.trim();
    let whole = line.starts_with('{') && line.ends_with('}');
    let parts = ["\"service_account\"", "\"private_key\"", "\"client_email\""];
    (whole && parts.iter().all(|p| line.contains(p)) && !line.contains(char::is_control))
        .then(|| line.to_owned())
}
/// What is wrong with a key of Stripe, or the key.
fn read_stripe(text: &str) -> Result<&str, String> {
    let text = text.trim();
    let plain = text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let secret = ["sk_live_", "rk_live_", "sk_test_", "rk_test_"];
    if plain && secret.iter().any(|s| text.starts_with(s)) {
        return Ok(text);
    }
    Err(if text.starts_with("pk_") {
        "This is the publishable key, which the game does not need. Copy the secret key."
    } else {
        "A secret key of Stripe begins with sk_live_ or, for pretend money, with sk_test_."
    }
    .into())
}
fn read_email(text: &str) -> Option<&str> {
    let text = text.trim();
    let (name, site) = text.split_once('@')?;
    let plain = |c: char| c.is_ascii_alphanumeric() || ".-_+".contains(c);
    (!name.is_empty() && site.contains('.') && format!("{name}{site}").chars().all(plain))
        .then_some(text)
}
/// Ask for the keys. None when none of them changes.
fn ask_keys() -> Result<Option<Task>, String> {
    println!("The game keeps its keys on the server, all in one file. Press Enter alone for");
    println!("everything that should stay as it is there.\n");
    let mut lines = String::new();
    println!("Firebase: drag the JSON file of the service account onto this window.");
    let file = ask("File: ").unwrap_or_default();
    // Windows puts a name with spaces in quotes, and other systems use a backslash.
    let file = file.trim_matches(['"', '\'']);
    if !file.is_empty() {
        let json = fs::read_to_string(file)
            .or_else(|_| fs::read_to_string(file.replace("\\ ", " ")))
            .map_err(|e| format!("The file {file} cannot be read ({e})."))?;
        let key = read_firebase(&json).ok_or(
            "This is not the file of a service account. In the Firebase console, open Project\n\
             settings > Service accounts and choose Generate new private key.",
        )?;
        lines += &format!("FIREBASE_KEY={key}\n");
    }
    println!("\nStripe: paste the secret key. It begins with sk_live_ and is under");
    println!("Developers > API keys in the Stripe dashboard.");
    let key = ask("Key: ").unwrap_or_default();
    if !key.is_empty() {
        lines += &format!("STRIPE_SECRET_KEY={}\n", read_stripe(&key)?);
    }
    println!("\nAdministrator: the email address for the account whose user name is admin.");
    let email = ask("Email: ").unwrap_or_default();
    if !email.is_empty() {
        let email = read_email(&email).ok_or(format!("\"{email}\" is not an email address."))?;
        lines += &format!("IV_ADMIN_EMAIL={email}\n");
    }
    println!();
    Ok((!lines.is_empty()).then_some(Task::Keys(lines)))
}

/// Show a question and read the answer. None when there is nobody to answer.
fn ask(question: &str) -> Option<String> {
    print!("{question}");
    io::stdout().flush().ok()?;
    let mut text = String::new();
    let n = io::stdin().read_line(&mut text).ok()?;
    (n > 0).then(|| text.trim().to_owned())
}
fn ask_address(known: Option<&Address>) -> Option<Address> {
    loop {
        let text = match known {
            Some(a) => {
                println!("Server:  {a}");
                ask("Press Enter to use it, or type another IP address: ")?
            }
            None => ask("IP address of the server: ")?,
        };
        println!();
        if let (true, Some(a)) = (text.is_empty(), known) {
            return Some(a.clone());
        }
        match Address::read(&text) {
            Some(a) => return Some(a),
            None => println!("\"{text}\" is not an address such as 203.0.113.7.\n"),
        }
    }
}

/// The ssh programs that come with Windows, or the ones in the path.
fn tool(name: &str) -> Command {
    let windows = env::var_os("SystemRoot").map(|root| {
        Path::new(&root)
            .join("System32")
            .join("OpenSSH")
            .join(format!("{name}.exe"))
    });
    Command::new(windows.filter(|f| f.is_file()).unwrap_or(name.into()))
}
fn key_file() -> Option<PathBuf> {
    Some(env::home_dir()?.join(".ssh").join("risorgimento_deploy"))
}
/// The public half of the key of this computer, made the first time.
fn public_key() -> io::Result<String> {
    let file = key_file().ok_or(io::ErrorKind::NotFound)?;
    if !file.is_file() {
        fs::create_dir_all(file.parent().unwrap())?;
        let made = tool("ssh-keygen")
            .args([
                "-q",
                "-t",
                "ed25519",
                "-N",
                "",
                "-C",
                "risorgimento-deploy",
                "-f",
            ])
            .arg(&file)
            .stdin(Stdio::null())
            .status()?;
        if !made.success() {
            return Err(io::Error::other("ssh-keygen failed"));
        }
    }
    let key = fs::read_to_string(file.with_extension("pub"))?;
    Ok(key.trim().to_owned())
}

/// How the work on the server ended.
struct Done {
    port: u16,
    /// The address with HTTPS, if the server has one.
    public: String,
    first_password: bool,
}
/// The lines of the scripts that start with @ are for this program: the result at the end, and
/// before HTTPS the ports that players need, which `ports` looks at from here.
fn report(lines: impl Iterator<Item = String>, mut ports: impl FnMut(Vec<u16>)) -> Option<Done> {
    let (mut done, mut first_password) = (None, false);
    for line in lines {
        if line == "@password" {
            first_password = true;
        } else if let Some(list) = line.strip_prefix("@ports ") {
            ports(list.split(' ').filter_map(|p| p.parse().ok()).collect());
        } else if let Some(end) = line.strip_prefix("@done ") {
            let (port, public) = end.split_once(' ').unwrap_or((end, ""));
            done = port.parse().ok().map(|port| (port, public.to_owned()));
        } else {
            println!("  {line}");
        }
    }
    done.map(|(port, public)| Done {
        port,
        public,
        first_password,
    })
}
fn deploy(to: &Address, key: &str, task: &Task) -> io::Result<Result<Done, Option<i32>>> {
    // A checkout on Windows can turn the line ends of the scripts into ones bash rejects.
    let scripts = [SERVER, HTTPS, KEYS].map(|s| s.replace('\r', ""));
    let (name, load) = task.load();
    // The scripts, the game and the keys travel over the connection that asked for the password,
    // so no list of running programs shows a key. After them it stays open for the answer about
    // the ports.
    let remote = format!(
        "w=$(mktemp -d) && head -c {} > \"$w/server.sh\" && head -c {} > \"$w/https.sh\" && \
         head -c {} > \"$w/keys.sh\" && head -c {} > \"$w/{name}\" && \
         {{ bash \"$w/server.sh\" \"$w\" '{key}' {}; r=$?; rm -rf \"$w\"; exit $r; }}",
        scripts[0].len(),
        scripts[1].len(),
        scripts[2].len(),
        load.len(),
        task.words()
    );
    let mut ssh = tool("ssh");
    ssh.args(["-T", "-o", "StrictHostKeyChecking=accept-new"])
        .args(["-o", "ConnectTimeout=20", "-o", "ServerAliveInterval=15"])
        .args(["-p", &to.port.to_string()]);
    if let Some(file) = key_file().filter(|f| f.is_file()) {
        ssh.arg("-i").arg(file);
    }
    let mut child = ssh
        .arg(format!("root@{}", to.host))
        .arg(remote)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().unwrap();
    // After a refused password nobody reads this. The exit code says so below.
    let _ = input
        .write_all(scripts.concat().as_bytes())
        .and_then(|()| input.write_all(load))
        .and_then(|()| input.flush());
    // The certificate is for this address, so the ports have to be open there.
    let (mut input, host) = match task {
        Task::Https(_, ip) => (Some(input), ip.to_string()),
        _ => (None, String::new()),
    };
    let lines = BufReader::new(child.stdout.take().unwrap()).split(b'\n');
    let done = report(
        lines
            .map_while(Result::ok)
            .map(|l| String::from_utf8_lossy(&l).trim_end().to_owned()),
        |ports| {
            let closed: Vec<_> = ports.into_iter().filter(|&p| !open(&host, p)).collect();
            for port in &closed {
                println!("  Players cannot reach TCP port {port} of the server.");
            }
            if !closed.is_empty() {
                println!("  {FIREWALL}");
            }
            if let Some(mut input) = input.take() {
                let word = if closed.is_empty() { "go" } else { "no" };
                let _ = writeln!(input, "{word}");
            }
        },
    );
    drop(input);
    let code = child.wait()?.code();
    Ok(done.filter(|_| code == Some(0)).ok_or(code))
}
const FIREWALL: &str = "Allow it in the firewall of your provider, such as Network > Firewall Policies in\n  \
     the IONOS panel, wait a minute and choose this again.";
/// Whether a port of the server can be reached. A firewall lets a visit run out of time, while a
/// server where no program uses the port yet refuses it at once.
fn open(host: &str, port: u16) -> bool {
    let to = (host, port)
        .to_socket_addrs()
        .ok()
        .and_then(|mut a| a.next());
    to.is_some_and(
        |to| match TcpStream::connect_timeout(&to, Duration::from_secs(8)) {
            Ok(_) => true,
            Err(e) => e.kind() == io::ErrorKind::ConnectionRefused,
        },
    )
}
/// Whether the website answers from this computer, as it has to for the players.
fn reachable(host: &str, port: u16) -> bool {
    let wait = Duration::from_secs(8);
    let visit = || -> io::Result<bool> {
        let to = (host, port).to_socket_addrs()?.next();
        let mut s = TcpStream::connect_timeout(&to.ok_or(io::ErrorKind::NotFound)?, wait)?;
        s.set_read_timeout(Some(wait))?;
        write!(s, "GET /admin HTTP/1.0\r\nHost: {host}:{port}\r\n\r\n")?;
        let mut start = [0; 5];
        s.read_exact(&mut start)?;
        Ok(&start == b"HTTP/")
    };
    visit().unwrap_or(false)
}

/// Do one task on the server and say how it went.
fn perform(
    settings: &mut Settings,
    server: &Address,
    key: &str,
    task: &Task,
) -> Result<(), String> {
    println!("Connecting to {server}");
    println!(
        "If it asks for the password of root, type it and press Enter. Nothing shows meanwhile.\n"
    );
    let done = deploy(server, key, task).map_err(|e| {
        format!(
            "ssh did not start ({e}).\n\
             Turn on OpenSSH Client in the optional features of Windows."
        )
    })?;
    // An address that nobody answers at does not replace the good one.
    if !matches!(done, Err(Some(255))) {
        settings.server = Some(server.clone());
        settings.save();
    }
    let done = done.map_err(|code| match (code, task) {
        (Some(255), _) => format!(
            "The connection to {server} failed. The lines above say why.\n\
                 - Permission denied: the password was wrong.\n\
                 - Timed out or refused: check the IP address and that the server is on.\n\
                 - Identification has changed: if you reinstalled this server, run\n  \
                   ssh-keygen -R {} and start again. If not, do not type the password.",
            if server.port == 22 {
                server.host.clone()
            } else {
                format!("[{}]:{}", server.host, server.port)
            }
        ),
        (_, Task::Update(_)) => "The game was not updated. The lines above say why.".to_owned(),
        (_, Task::Keys(_)) => {
            "The game has the same keys as before. The lines above say why.".to_owned()
        }
        _ => "The address of the game is the same as before. The lines above say why.".to_owned(),
    })?;

    let site = match (done.public.as_str(), done.port) {
        ("", 80) => format!("http://{}", server.host),
        ("", port) => format!("http://{}:{port}", server.host),
        (public, _) => public.to_owned(),
    };
    println!("\nDONE. The game is at {site}/ and the administration at {site}/admin");
    if let Task::Keys(lines) = task {
        println!("The keys are on the server and nowhere else.");
        if lines.contains("FIREBASE_KEY") {
            println!("Delete the JSON file on this PC, or keep it where nobody else can read it.");
        }
    }
    if matches!(task, Task::Https(..) | Task::Http) {
        println!(
            "Players use this address from now on. If it is new, everyone signs in once more."
        );
    }
    if done.public.is_empty() && !reachable(&server.host, done.port) {
        println!(
            "\nIt runs on the server, but this PC cannot open it. Allow TCP port {} in the\n\
             firewall of your provider, such as Network > Firewall Policies in the IONOS panel.",
            done.port
        );
    }
    if done.first_password {
        println!(
            "\nWARNING: the administrator still has the password admin, so anyone can sign in.\n\
             Change it now at {site}/admin#server"
        );
    }
    Ok(())
}

/// The task for a number of the menu, after the questions that it needs. None when the user
/// changed their mind.
fn choose(number: &str, server: &Address) -> Result<Option<Task>, String> {
    let ip = || {
        let ip = addresses(&server.host).first().copied();
        let ip = ip.ok_or(format!("No IP address is known for {}.", server.host))?;
        if ip.is_private() || ip.is_loopback() || ip.is_link_local() {
            return Err(format!(
                "{ip} is an address inside your own network. HTTPS needs one that everybody can reach."
            ));
        }
        Ok(ip)
    };
    Ok(Some(match number {
        "1" => Task::Update(vec![]),
        "2" => {
            let ip = ip()?;
            Task::Https(ip.to_string(), ip)
        }
        "3" => {
            let ip = ip()?;
            println!("Type the whole address that players will use, such as play.example.org.");
            let text = ask("Your domain: ").unwrap_or_default();
            println!();
            if text.is_empty() {
                return Ok(None);
            }
            let name = read_domain(&text).ok_or(format!(
                "\"{text}\" is not a domain such as play.example.org."
            ))?;
            if let Some(problem) = dns_problem(&name, &addresses(&name), ip) {
                return Err(problem);
            }
            Task::Https(name, ip)
        }
        "4" => {
            println!("Without HTTPS, passwords travel readable over the internet.");
            let answer = ask("Turn it off? [y/N] ").unwrap_or_default();
            println!();
            if !answer.to_lowercase().starts_with('y') {
                return Ok(None);
            }
            Task::Http
        }
        "5" => return ask_keys(),
        _ => return Err(format!("\"{number}\" is not in the menu.")),
    }))
}

/// The bytes of the file that was dropped on the program, if there is one.
fn dropped() -> Result<Option<Vec<u8>>, String> {
    let Some(file) = env::args_os().nth(1) else {
        return Ok(None);
    };
    let bytes = fs::read(&file).map_err(|e| format!("The file cannot be read ({e})."))?;
    if !bytes.starts_with(b"\x7fELF") {
        return Err("This is not a risorgimento-linux.run file.".into());
    }
    println!("Installing the file {}\n", Path::new(&file).display());
    Ok(Some(bytes))
}
fn show(result: Result<(), String>) -> bool {
    if let Err(e) = &result {
        println!("\nNOT DONE. {e}");
    }
    result.is_ok()
}
/// Everything between the title and the end of the window. The answer says whether the last
/// task worked.
fn run() -> Result<bool, String> {
    println!("risorgimento - put the game on the server\n");
    let game = dropped()?;
    let mut settings = Settings::load();
    let first = option_env!("IV_DEPLOY_SERVER").and_then(Address::read);
    let known = settings.server.clone().or(first);
    let server = ask_address(known.as_ref()).ok_or("No address was given.")?;

    if settings.key.is_none() {
        println!("You can sign in with the root password every time, or only this time.");
        let answer = ask("Remember this PC, so the next start needs no password? [Y/n] ");
        let answer = answer.ok_or("No answer was given.")?.to_lowercase();
        settings.key = Some(!answer.starts_with('n'));
        println!();
    }
    let key = if settings.key == Some(true) {
        public_key().unwrap_or_else(|e| {
            println!("This PC cannot be remembered ({e}).\n");
            String::new()
        })
    } else {
        String::new()
    };
    if let Some(game) = game {
        let done = perform(&mut settings, &server, &key, &Task::Update(game));
        let done = show(done);
        let _ = ask("\nPress Enter to close this window.");
        return Ok(done);
    }

    let mut last = None;
    loop {
        println!("  1  Install the game or update it");
        println!("  2  Turn on HTTPS without a domain, for the IP address");
        println!("  3  Turn on HTTPS for your own domain, or change the domain");
        println!("  4  Turn HTTPS off");
        println!("  5  Set the keys of Firebase and Stripe");
        println!();
        let enter = match last {
            None => "to install or update",
            Some(_) => "to close this window",
        };
        let Some(number) = ask(&format!("Type a number, or press Enter {enter}: ")) else {
            return Ok(last.unwrap_or(false));
        };
        println!();
        let number = match (number.as_str(), last) {
            ("", Some(done)) => return Ok(done),
            ("", None) => "1",
            (number, _) => number,
        };
        match choose(number, &server) {
            Ok(None) => continue,
            Ok(Some(task)) => last = Some(show(perform(&mut settings, &server, &key, &task))),
            Err(e) => last = Some(show(Err(e))),
        }
        println!();
    }
}
fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            show(Err(e));
            // The window of a double-click closes with the program.
            let _ = ask("\nPress Enter to close this window.");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_addresses_and_refuses_options() {
        let at = |host: &str, port| {
            Some(Address {
                host: host.into(),
                port,
            })
        };
        assert_eq!(Address::read(" 203.0.113.7 "), at("203.0.113.7", 22));
        assert_eq!(
            Address::read("play.example.org:2222"),
            at("play.example.org", 2222)
        );
        for wrong in [
            "",
            "203.0.113",
            "203.0.113.700",
            "-oProxyCommand=x",
            "a b",
            "root@203.0.113.7",
            "http://203.0.113.7",
            "203.0.113.7:0",
            "203.0.113.7:x",
            "$(x)",
        ] {
            assert_eq!(Address::read(wrong), None, "{wrong}");
        }
    }
    #[test]
    fn remembers_the_server_and_the_answer() {
        let s = Settings::read("# note\r\nserver = 203.0.113.7:2222\r\nkey=no\r\n");
        assert_eq!(s.write(), "server=203.0.113.7:2222\nkey=no\n");
        assert!(Settings::read("").key.is_none());
        assert_eq!(Settings::read("key=yes").key, Some(true));
    }
    #[test]
    fn understands_the_end_of_the_script() {
        let read = |text: &str| report(text.lines().map(str::to_owned), |_| panic!("no ports"));
        let done = read("Installing\n@password\n@done 8080 ").unwrap();
        assert_eq!(
            (done.port, done.public.as_str(), done.first_password),
            (8080, "", true)
        );
        let done = read("@done 8080 https://play.example.org").unwrap();
        assert_eq!(
            (done.public.as_str(), done.first_password),
            ("https://play.example.org", false)
        );
        assert!(read("STOPPED: no space").is_none());

        let mut asked = vec![];
        let lines = ["@ports 80 443", "@done 8080 https://203.0.113.7"];
        let done = report(lines.map(str::to_owned).into_iter(), |ports| asked = ports).unwrap();
        assert_eq!(done.public, "https://203.0.113.7");
        assert_eq!(asked, [80, 443]);
    }
    #[test]
    fn reads_domains_as_people_paste_them() {
        for text in [
            "play.example.org",
            " https://Play.Example.org/ ",
            "http://play.example.org/admin#server",
            "play.example.org.",
        ] {
            assert_eq!(
                read_domain(text).as_deref(),
                Some("play.example.org"),
                "{text}"
            );
        }
        for wrong in [
            "",
            "example",
            "203.0.113.7",
            "play..org",
            "-play.example.org",
            "play example.org",
            "play.example.org:8080",
            "$(x).org",
            "x';reboot;'.org",
            "città.example.org",
        ] {
            assert_eq!(read_domain(wrong), None, "{wrong}");
        }
    }
    #[test]
    fn reads_keys_and_refuses_the_wrong_ones() {
        let json = "{\r\n  \"type\": \"service_account\",\r\n  \"private_key\": \"-----A\\nB\\n\",\r\n  \"client_email\": \"a@b.c\"\r\n}\r\n";
        let line = read_firebase(json).unwrap();
        assert!(line.starts_with('{') && line.ends_with('}') && line.lines().count() == 1);
        assert!(
            line.contains("A\\nB\\n"),
            "the line ends inside the key stay"
        );
        for wrong in ["", "{}", "\u{7f}ELF", "{\"apiKey\": \"public\"}"] {
            assert_eq!(read_firebase(wrong), None, "{wrong}");
        }
        assert_eq!(read_stripe(" sk_test_a1 "), Ok("sk_test_a1"));
        assert!(
            read_stripe("pk_live_a1")
                .unwrap_err()
                .contains("publishable")
        );
        for wrong in [
            "",
            "whsec_a1",
            "sk_live_a b",
            "sk_live_a\nIV_X=1",
            "sk_live",
        ] {
            assert!(read_stripe(wrong).is_err(), "{wrong}");
        }
        assert_eq!(read_email(" a.b+c@example.org "), Some("a.b+c@example.org"));
        for wrong in [
            "",
            "admin",
            "@example.org",
            "a@example",
            "a b@example.org",
            "a@b@c.d",
        ] {
            assert_eq!(read_email(wrong), None, "{wrong}");
        }
        // The keys never become words of a command.
        let task = Task::Keys("STRIPE_SECRET_KEY=sk_test_a1\n".into());
        assert_eq!(task.words(), "keys");
        assert_eq!(task.load().0, "keys");
    }
    #[test]
    fn says_which_record_a_domain_needs() {
        let ip = Ipv4Addr::new(203, 0, 113, 7);
        let parked = Ipv4Addr::new(198, 51, 100, 1);
        assert_eq!(dns_problem("play.example.org", &[ip], ip), None);
        let text = dns_problem("play.example.org", &[], ip).unwrap();
        assert!(text.contains("does not lead to any server"));
        assert!(text.contains("type A with the value 203.0.113.7"));
        let text = dns_problem("play.example.org", &[parked, ip], ip).unwrap();
        assert!(text.contains("198.51.100.1 and 203.0.113.7"));
    }
    #[test]
    fn a_closed_port_is_not_an_unused_one() {
        let used = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = used.local_addr().unwrap().port();
        assert!(open("127.0.0.1", port));
        drop(used);
        assert!(open("127.0.0.1", port), "a refusal passed the firewall");
        assert!(!open("no-such-server.invalid", port));
    }
}
