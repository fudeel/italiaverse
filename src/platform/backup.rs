//! Copies of the database. SQLite writes them while the game runs, so nobody has to stop the
//! server. They lie in `backups` beside the database, one for each of the last days.
use super::*;
use std::{fs, path::PathBuf};

const DAYS_KEPT: usize = 14;
/// Copies from before an update or a restore.
const REASONS_KEPT: usize = 5;

fn folder(cfg: &Config) -> PathBuf {
    cfg.db.with_file_name("backups")
}
fn stem(cfg: &Config) -> String {
    let stem = cfg.db.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}
fn stamp(db: &Connection, format: &str) -> Result<String> {
    Ok(db.query_row("SELECT strftime(?1,'now')", [format], |r| r.get(0))?)
}
fn trouble(e: impl std::fmt::Display) -> Error {
    eprintln!("Backup failed: {e}");
    Error(500, format!("The backup failed: {e}"))
}
/// Write one copy. It appears under its name only when it is complete.
fn write(db: &Connection, cfg: &Config, name: &str) -> Result<PathBuf> {
    private_folder(&folder(cfg)).map_err(trouble)?;
    let path = folder(cfg).join(format!("{}-{name}.sqlite3", stem(cfg)));
    let draft = path.with_extension("draft");
    let _ = fs::remove_file(&draft);
    db.execute("VACUUM INTO ?1", [draft.to_string_lossy()])
        .map_err(trouble)?;
    fs::rename(&draft, &path).map_err(trouble)?;
    Ok(path)
}
/// A copy for a reason, of which the newest stay. One that somebody asked for has none, and it
/// stays until somebody deletes it.
pub(super) fn now(db: &Connection, cfg: &Config, why: &str) -> Result<PathBuf> {
    let time = stamp(db, "%Y-%m-%d-%H%M%S")?;
    let path = write(db, cfg, &format!("{why}{time}"))?;
    if !why.is_empty() {
        let alike = format!("{}-{why}", stem(cfg));
        let copies = list(cfg).into_iter().map(|c| c.0);
        for old in copies.filter(|n| n.starts_with(&alike)).skip(REASONS_KEPT) {
            let _ = fs::remove_file(folder(cfg).join(old));
        }
    }
    Ok(path)
}
/// The copies in the folder, the newest first: name, size and time.
pub(super) fn list(cfg: &Config) -> Vec<(String, u64, i64)> {
    let mut all: Vec<_> = fs::read_dir(folder(cfg))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| {
            let name = f.file_name().to_string_lossy().into_owned();
            let about = f.metadata().ok()?;
            let time = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
            (name.starts_with(&stem(cfg)) && name.ends_with(".sqlite3")).then_some((
                name,
                about.len(),
                time.as_secs() as i64,
            ))
        })
        .collect();
    all.sort_by_key(|c| std::cmp::Reverse(c.2));
    all
}
fn daily(db: &Connection, cfg: &Config) -> Result<()> {
    let today = stamp(db, "%Y-%m-%d")?;
    let name = |day: &str| format!("{}-{day}.sqlite3", stem(cfg));
    if !folder(cfg).join(name(&today)).exists() {
        write(db, cfg, &today)?;
        // Dates have the same length, which tells them from copies with a time or a reason.
        let mut days: Vec<_> = list(cfg)
            .into_iter()
            .map(|c| c.0)
            .filter(|n| n.len() == name(&today).len())
            .collect();
        days.sort();
        for old in days.iter().rev().skip(DAYS_KEPT) {
            let _ = fs::remove_file(folder(cfg).join(old));
        }
    }
    Ok(())
}
/// Keep one copy a day for as long as the server runs, without what is too old to keep.
pub(super) fn watch(cfg: Arc<Config>) {
    let db = open(&cfg).expect("Cannot open backup database");
    std::thread::spawn(move || {
        loop {
            // The reason is on the console already, and the next hour tries again.
            let _ = audit::prune(&db);
            let _ = lessons::prune(&db);
            let _ = daily(&db, &cfg);
            std::thread::sleep(Duration::from_secs(3600));
        }
    });
}
/// Put a copy back in place of the database, after saving what is there now.
pub(super) fn restore(db: &mut Connection, cfg: &Config, file: &str) -> Result<PathBuf> {
    let bad = |_| Error::invalid(format!("{file} is not a backup of this game."));
    let copy = Connection::open_with_flags(file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(bad)?;
    let whole: String = copy
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(bad)?;
    let accounts: i64 = copy
        .query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))
        .map_err(bad)?;
    if whole != "ok" || accounts == 0 {
        return Err(Error::invalid(format!("{file} is damaged or empty.")));
    }
    let safe = now(db, cfg, "before-restore-")?;
    rusqlite::backup::Backup::new(&copy, db)
        .and_then(|b| b.run_to_completion(1000, Duration::from_millis(5), None))
        .map_err(trouble)?;
    migrate(db)?;
    Ok(safe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_copies_that_somebody_asked_for_stay() {
        let home = std::env::temp_dir().join(format!("iv-copies-{}", crypto::random()));
        let cfg = Config {
            db: home.join("test.sqlite3"),
            public: None,
            base: String::new(),
            mode: "disabled",
            secret: String::new(),
            webhook: String::new(),
            weather: String::new(),
        };
        fs::create_dir_all(folder(&cfg)).unwrap();
        for k in 0..9 {
            for why in ["", "before-update-", "before-restore-"] {
                let name = format!("test-{why}2026-01-01-00000{k}.sqlite3");
                fs::write(folder(&cfg).join(name), "old").unwrap();
            }
        }
        let db = Connection::open_in_memory().unwrap();
        now(&db, &cfg, "").unwrap();
        now(&db, &cfg, "before-update-").unwrap();
        let count = |why: &str| {
            let copies = list(&cfg).into_iter().map(|c| c.0);
            copies.filter(|n| n.contains(why)).count()
        };
        assert_eq!(count("before-update-"), REASONS_KEPT);
        assert_eq!(count("before-restore-"), 9);
        assert_eq!(count("test-2"), 10);
        fs::remove_dir_all(home).unwrap();
    }
}
