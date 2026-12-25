//! `start.log` in the settings folder: what happened when a freeRGB program
//! started. Windows programs without a console would otherwise fail silently.
//! Holds only versions, steps and errors, so it can be sent along with a report.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const NAME: &str = "start.log";
/// The last crash of any freeRGB program, until the user has dealt with it.
const CRASH: &str = "last-crash.json";
/// Older entries are dropped once the file is larger than this.
const LIMIT: u64 = 64 * 1024;

pub fn path() -> Option<PathBuf> {
    let root = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?).join("freeRGB")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?
            .join("freergb")
    };
    Some(root.join(NAME))
}

/// First entry of a program; also records a later panic.
pub fn begin(program: &'static str, version: &'static str) {
    note(program, &format!("start, version {version}"));
    record_crashes(program, version);
}

/// What is known about a panic. `text` is not cleaned of personal data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Crash {
    pub program: String,
    pub version: String,
    /// Unix seconds.
    pub at: u64,
    /// File and line in the source code.
    pub place: String,
    pub text: String,
}

/// Remembers a panic in `start.log` and for [`crash`].
pub fn record_crashes(program: &'static str, version: &'static str) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        note(program, &format!("crashed: {info}"));
        let payload = info.payload();
        let text = payload
            .downcast_ref::<&str>()
            .map(|text| (*text).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let crash = Crash {
            program: program.into(),
            version: version.into(),
            at: now(),
            place: info
                .location()
                .map(|l| format!("{}:{}", place(l.file()), l.line()))
                .unwrap_or_default(),
            text: text.chars().take(2000).collect(),
        };
        if let (Some(path), Ok(json)) = (crash_path(), serde_json::to_vec(&crash)) {
            let _ = std::fs::write(path, json);
        }
        before(info);
    }));
}

/// The end of a source path: its start names folders of the build computer.
fn place(file: &str) -> String {
    let parts: Vec<_> = file.split(['/', '\\']).collect();
    parts[parts.len().saturating_sub(4)..].join("/")
}

fn crash_path() -> Option<PathBuf> {
    path().map(|log| log.with_file_name(CRASH))
}

pub fn crash() -> Option<Crash> {
    serde_json::from_slice(&std::fs::read(crash_path()?).ok()?).ok()
}

pub fn forget_crash() {
    if let Some(path) = crash_path() {
        let _ = std::fs::remove_file(path);
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Never fails: a missing log must not keep a program from starting.
pub fn note(program: &str, text: &str) {
    if let Some(path) = path() {
        let _ = append(&path, program, text);
    }
}

fn append(path: &Path, program: &str, text: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let full = std::fs::metadata(path).is_ok_and(|meta| meta.len() > LIMIT);
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(!full)
        .truncate(full)
        .open(path)?;
    let line = format!(
        "{} {program}: {}\n",
        utc(now()),
        text.replace(['\r', '\n'], " ")
    );
    file.write_all(line.as_bytes())
}

/// `2026-12-23 19:16:08Z` (civil-from-days, Howard Hinnant).
pub fn utc(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_correct() {
        assert_eq!(utc(0), "1970-01-01 00:00:00Z");
        assert_eq!(utc(951_782_399), "2000-02-28 23:59:59Z");
        assert_eq!(utc(951_782_400), "2000-02-29 00:00:00Z");
        assert_eq!(utc(1_798_053_368), "2026-12-23 19:16:08Z");
    }

    #[test]
    fn a_place_does_not_name_folders_of_the_build_computer() {
        assert_eq!(
            place("/home/someone/.cargo/registry/src/index/slint-1.0.0/src/a.rs"),
            "index/slint-1.0.0/src/a.rs"
        );
        assert_eq!(
            place("crates\\freergb-daemon\\src\\api.rs"),
            "crates/freergb-daemon/src/api.rs"
        );
    }

    #[test]
    fn entries_are_single_lines_and_the_file_stays_small() {
        let folder = std::env::temp_dir().join(format!("frgb-startlog-{}", std::process::id()));
        let path = folder.join(NAME);
        append(&path, "test", "one\r\ntwo").unwrap();
        append(&path, "test", "three").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains("test: one  two"));
        std::fs::write(&path, vec![b'x'; LIMIT as usize + 1]).unwrap();
        append(&path, "test", "fresh").unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() < 100);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
