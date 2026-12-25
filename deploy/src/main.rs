//! Garibaldi-deploy.exe: a double-click installs or updates the game on the server.
//!
//! It asks for the address of the server and remembers it. Then it signs in with the ssh of
//! Windows and runs `server.sh` there, which gets the newest version from GitHub. Dropping a
//! Garibaldi-linux.run on the program installs that file instead.
//!
//! The password goes from the keyboard straight to ssh. This program never sees it. To work
//! without it the next time, it makes a key for this computer, if the user agrees.
use std::{
    env, fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
    time::Duration,
};

const SERVER: &str = include_str!("../server.sh");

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
        Some(folder.join("Garibaldi").join("deploy.txt"))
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
    Some(env::home_dir()?.join(".ssh").join("garibaldi_deploy"))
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
                "garibaldi-deploy",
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
/// The last lines of `server.sh` that start with @ are for this program.
fn report(lines: impl Iterator<Item = String>) -> Option<Done> {
    let (mut done, mut first_password) = (None, false);
    for line in lines {
        if line == "@password" {
            first_password = true;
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
fn deploy(to: &Address, key: &str, game: &[u8]) -> io::Result<Result<Done, Option<i32>>> {
    // A checkout on Windows can turn the line ends of the script into ones bash rejects.
    let script = SERVER.replace('\r', "");
    // The script and the game travel over the connection that asked for the password.
    let remote = format!(
        "w=$(mktemp -d) && head -c {} > \"$w/server.sh\" && cat > \"$w/game.run\" && \
         {{ bash \"$w/server.sh\" \"$w\" '{key}'; r=$?; rm -rf \"$w\"; exit $r; }}",
        script.len()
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
        .write_all(script.as_bytes())
        .and_then(|()| input.write_all(game));
    drop(input);
    let lines = BufReader::new(child.stdout.take().unwrap()).split(b'\n');
    let done = report(
        lines
            .map_while(Result::ok)
            .map(|l| String::from_utf8_lossy(&l).trim_end().to_owned()),
    );
    let code = child.wait()?.code();
    Ok(done.filter(|_| code == Some(0)).ok_or(code))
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

fn run() -> Result<(), String> {
    println!("GARIBALDI - put the game on the server\n");
    let game = match env::args_os().nth(1) {
        Some(file) => {
            let bytes = fs::read(&file).map_err(|e| format!("The file cannot be read ({e})."))?;
            if !bytes.starts_with(b"\x7fELF") {
                return Err("This is not a Garibaldi-linux.run file.".into());
            }
            println!("Installing the file {}\n", Path::new(&file).display());
            bytes
        }
        None => vec![],
    };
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
    println!("Connecting to {server}");
    println!(
        "If it asks for the password of root, type it and press Enter. Nothing shows meanwhile.\n"
    );
    let done = deploy(&server, &key, &game).map_err(|e| {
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
    let done = done.map_err(|code| match code {
        Some(255) => format!(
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
        _ => "The game was not updated. The lines above say why.".to_owned(),
    })?;

    let site = match (done.public.as_str(), done.port) {
        ("", 80) => format!("http://{}", server.host),
        ("", port) => format!("http://{}:{port}", server.host),
        (public, _) => public.to_owned(),
    };
    println!("\nDONE. The game is at {site}/ and the administration at {site}/admin");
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
fn main() -> ExitCode {
    let result = run();
    if let Err(e) = &result {
        println!("\nNOT DONE. {e}");
    }
    // The window of a double-click closes with the program.
    let _ = ask("\nPress Enter to close this window.");
    if result.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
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
        let read = |text: &str| report(text.lines().map(str::to_owned));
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
    }
}
