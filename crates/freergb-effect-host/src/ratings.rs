//! Ratings and download counts of marketplace effects. A vote belongs to a random
//! key that stays on this computer; download counts carry no identity at all.

use crate::online::Service;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Summary {
    pub average: f64,
    pub count: u64,
    pub downloads: u64,
}

/// Persisted user choice for the online community service (ratings, shared
/// download counts). Both switches default to off: until the user opts in, no
/// request reaches the service and neither key nor download note is created.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct CommunitySettings {
    /// Allow contact with the community service at all.
    pub online: bool,
    /// Additionally count installed effects. Only effective together with `online`.
    pub count_downloads: bool,
}
impl CommunitySettings {
    pub fn counting(&self) -> bool {
        self.online && self.count_downloads
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Ratings {
    pub configured: bool,
    pub by_effect: BTreeMap<String, Summary>,
    pub mine: BTreeMap<String, u8>,
    pub updated_at: Option<u64>,
    pub loading: bool,
    pub saving: Option<String>,
    pub error: Option<String>,
}

const KEY_FILE: &str = "rating-key";
/// Installed effect versions and whether each was counted, so that a
/// reinstallation or a lost connection counts once.
const COUNTS_FILE: &str = "download-counts.json";
const MAX_FILE: u64 = 64 * 1024;

pub struct Client {
    service: Service,
    folder: PathBuf,
    /// Held while the files change.
    files: Mutex<()>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn safe_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        && !s.contains("..")
}

/// `None` if the file does not exist.
fn read(path: &Path) -> Result<Option<String>, String> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("Cannot read the rating files".into()),
    };
    let mut text = String::new();
    file.take(MAX_FILE)
        .read_to_string(&mut text)
        .map_err(|_| "Cannot read the rating files")?;
    Ok(Some(text))
}

/// Replaces the file; only the user may read it.
fn write(path: &Path, text: &str) -> Result<(), String> {
    let save = || {
        let temporary = path.with_extension("tmp");
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(temporary, path)
    };
    save().map_err(|_: std::io::Error| "Cannot save the rating files".into())
}

impl Client {
    pub fn configured(folder: PathBuf) -> Result<Option<Self>, String> {
        // Identities of the previous service (Appwrite, up to 0.1.0-beta.12).
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with("appwrite-session-")
            {
                let path = entry.path();
                let _ = std::fs::remove_file(&path).or_else(|_| std::fs::remove_dir_all(&path));
            }
        }
        Ok(Service::configured()?.map(|service| Self::new(service, folder)))
    }

    pub fn new(service: Service, folder: PathBuf) -> Self {
        Self {
            service,
            folder,
            files: Mutex::new(()),
        }
    }

    fn files(&self) -> MutexGuard<'_, ()> {
        self.files.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn key(&self, create: bool) -> Result<Option<String>, String> {
        let path = self.folder.join(KEY_FILE);
        if let Some(key) = read(&path)? {
            if key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Ok(Some(key));
            }
        }
        if !create {
            return Ok(None);
        }
        let mut bytes = [0; 32];
        getrandom::fill(&mut bytes).map_err(|_| "No random numbers available")?;
        let key = hex::encode(bytes);
        write(&path, &key)?;
        Ok(Some(key))
    }

    pub fn fetch(&self, effects: &[String]) -> Result<Ratings, String> {
        self.flush_downloads()?;
        let mut ratings = Ratings {
            configured: true,
            updated_at: Some(now()),
            ..Default::default()
        };
        for chunk in effects.chunks(64) {
            let data = self
                .service
                .call("effect_summary", &json!({ "effects": chunk }))?;
            let entries: BTreeMap<String, Summary> =
                serde_json::from_value(data).map_err(|_| "Invalid rating summary")?;
            if entries
                .iter()
                .any(|(id, s)| !safe_id(id) || !(0.0..=5.0).contains(&s.average))
            {
                return Err("Invalid rating summary".into());
            }
            ratings.by_effect.extend(entries);
        }
        let key = {
            let _guard = self.files();
            self.key(false)?
        };
        if let Some(key) = key {
            let data = self.service.call("my_ratings", &json!({ "key": key }))?;
            let mine: BTreeMap<String, u8> =
                serde_json::from_value(data).map_err(|_| "Invalid own ratings")?;
            if mine
                .iter()
                .any(|(id, s)| !safe_id(id) || !(1..=5).contains(s))
            {
                return Err("Invalid own ratings".into());
            }
            ratings.mine = mine;
        }
        Ok(ratings)
    }

    pub fn rate(&self, id: &str, stars: Option<u8>) -> Result<(), String> {
        if !safe_id(id) || stars.is_some_and(|s| !(1..=5).contains(&s)) {
            return Err("Choose one to five stars".into());
        }
        let _guard = self.files();
        let Some(key) = self.key(stars.is_some())? else {
            return Ok(());
        };
        self.service.call(
            "rate_effect",
            &json!({ "key": key, "effect": id, "stars": stars }),
        )?;
        Ok(())
    }

    /// Whether votes of this computer may still be stored.
    pub fn has_votes(&self) -> bool {
        self.folder.join(KEY_FILE).exists()
    }

    /// Deletes all votes of this computer, then the key they belong to.
    pub fn forget(&self) -> Result<(), String> {
        let _guard = self.files();
        if let Some(key) = self.key(false)? {
            self.service
                .call("delete_my_ratings", &json!({ "key": key }))?;
        }
        match std::fs::remove_file(self.folder.join(KEY_FILE)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err("Cannot delete the rating key".into())
            }
            _ => Ok(()),
        }
    }

    fn counts(&self) -> Result<BTreeMap<String, bool>, String> {
        Ok(read(&self.folder.join(COUNTS_FILE))?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default())
    }

    fn save_counts(&self, counts: &BTreeMap<String, bool>) -> Result<(), String> {
        write(&self.folder.join(COUNTS_FILE), &json!(counts).to_string())
    }

    pub fn download(&self, id: &str, version: &str) -> Result<(), String> {
        if !safe_id(id) || !safe_id(version) {
            return Err("Invalid download".into());
        }
        {
            let _guard = self.files();
            let mut counts = self.counts()?;
            counts.entry(format!("{id} {version}")).or_insert(false);
            self.save_counts(&counts)?;
        }
        self.flush_downloads()
    }

    /// Forgets which effects were counted or are still waiting to be.
    pub fn discard_downloads(&self) {
        let _guard = self.files();
        let _ = std::fs::remove_file(self.folder.join(COUNTS_FILE));
    }

    fn flush_downloads(&self) -> Result<(), String> {
        let _guard = self.files();
        let mut counts = self.counts()?;
        let waiting: Vec<_> = counts
            .iter()
            .filter(|(_, sent)| !**sent)
            .map(|(name, _)| name.clone())
            .collect();
        for name in waiting {
            let Some((id, version)) = name.split_once(' ') else {
                continue;
            };
            let sent = self.service.call(
                "count_download",
                &json!({ "effect": id, "version": version }),
            );
            // A refused one would be refused again.
            if sent.as_ref().is_err_and(|e| e.is_temporary()) {
                return Err(sent.map(|_: Value| ()).unwrap_err().into());
            }
            counts.insert(name, true);
            self.save_counts(&counts)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::stand_in;

    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("frgb-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn votes_keep_their_key_until_they_are_deleted() {
        let folder = folder("votes");
        let (service, server) = stand_in(vec![
            (204, Value::Null),
            (
                200,
                json!({"aurora": {"average": 4.5, "count": 2, "downloads": 1}}),
            ),
            (200, json!({"aurora": 5})),
            (500, json!({})),
            (204, Value::Null),
        ]);
        let client = Client::new(service, folder.clone());
        assert!(!client.has_votes());
        client.rate("aurora", Some(5)).unwrap();
        let ratings = client.fetch(&["aurora".into()]).unwrap();
        assert_eq!(ratings.by_effect["aurora"].downloads, 1);
        assert_eq!(ratings.mine["aurora"], 5);
        assert!(client.forget().is_err());
        assert!(client.has_votes(), "still needed to delete the votes");
        client.forget().unwrap();
        assert!(!client.has_votes());
        // Without a vote there is nothing to ask or delete.
        client.forget().unwrap();
        client.rate("aurora", None).unwrap();

        let calls = server.join().unwrap();
        let names: Vec<_> = calls.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(
            names,
            [
                "rate_effect",
                "effect_summary",
                "my_ratings",
                "delete_my_ratings",
                "delete_my_ratings"
            ]
        );
        assert_eq!(calls[0].1["stars"], 5);
        assert_eq!(calls[0].1["key"].as_str().unwrap().len(), 64);
        assert_eq!(calls[0].1["key"], calls[4].1["key"]);
        assert!(calls[1].1.get("key").is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_download_counts_once_even_after_a_lost_connection() {
        let folder = folder("counts");
        let (service, server) = stand_in(vec![(503, json!({})), (204, Value::Null)]);
        let client = Client::new(service, folder.clone());
        assert!(client.download("aurora", "1.0.0").is_err());
        client.flush_downloads().unwrap();
        client.download("aurora", "1.0.0").unwrap();
        for (name, arguments) in server.join().unwrap() {
            assert_eq!(name, "count_download");
            assert_eq!(arguments, json!({"effect": "aurora", "version": "1.0.0"}));
        }
        assert!(!client.has_votes(), "counting needs no key");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
