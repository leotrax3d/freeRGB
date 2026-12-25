//! Counts how often freeRGB is installed, started, opened and crashes, for users
//! who agreed to it (docs/PRIVACY.md), and sends problem reports the user has read.
//!
//! The service only ever gets totals. To count a computer once a day and once a
//! month, this file remembers when it was last counted, instead of sending an ID.

use freergb_client::startlog;
use freergb_effect_host::online::{Error, Service, URL_VARIABLE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Bump when the question asks for more than before: users are asked again.
pub const QUESTION_VERSION: u32 = 1;
/// Set by whatever starts the service at sign-in.
pub const AUTOSTART_VARIABLE: &str = freergb_client::AUTOSTART_VARIABLE;
/// The sign-in is busy enough without us.
const FIRST_AFTER: Duration = Duration::from_secs(60);
const EVERY: Duration = Duration::from_secs(3600);
/// Bounds what a computer that is offline for long can collect.
const MAX_COUNT: u32 = 200;
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    /// The answer to the question; `None` until there is one.
    allowed: Option<bool>,
    question_version: u32,
    answered_unix: u64,
    /// The installation was counted, or is waiting to be sent.
    installed: bool,
    /// Last day and month counted, `2026-12-25` and `2026-12` in UTC.
    day: String,
    month: String,
    /// Time of the last crash that was counted.
    crash: u64,
    waiting: BTreeMap<String, u32>,
    /// Codes that delete the reports sent from here.
    reports: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Sending {
    Idle,
    Running,
    Done,
    Failed,
}

struct Inner {
    saved: Saved,
    /// State of the last report or of the deletion of reports.
    sending: Sending,
    error: Option<String>,
}

pub struct Usage {
    inner: Mutex<Inner>,
    path: Option<PathBuf>,
    service: Option<Service>,
    /// Development builds and tests are not users.
    counts: bool,
    wake: Mutex<Option<Sender<()>>>,
}

impl Default for Usage {
    /// Remembers and sends nothing.
    fn default() -> Self {
        Self::new(None, None, false)
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn system() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else {
        "linux"
    }
}

impl Saved {
    fn agrees(&self) -> bool {
        self.allowed == Some(true) && self.question_version == QUESTION_VERSION
    }

    fn add(&mut self, event: &str) {
        let count = self.waiting.entry(event.into()).or_default();
        *count = (*count + 1).min(MAX_COUNT);
    }

    /// What to send at `date` (`2026-12-25`), empty if there is nothing new.
    fn due(&self, date: &str) -> BTreeMap<String, u32> {
        let mut counts = self.waiting.clone();
        if self.day != date {
            counts.insert("active_day".into(), 1);
        }
        if self.month != date[..7] {
            counts.insert("active_month".into(), 1);
        }
        counts
    }

    fn sent(&mut self, date: &str, counts: &BTreeMap<String, u32>) {
        self.day = date.into();
        self.month = date[..7].into();
        // Something may have happened while the request was on its way.
        self.waiting.retain(|event, count| {
            *count = count.saturating_sub(counts.get(event).copied().unwrap_or(0));
            *count > 0
        });
    }
}

impl Usage {
    fn new(path: Option<PathBuf>, service: Option<Service>, counts: bool) -> Self {
        let saved = path
            .as_ref()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            inner: Mutex::new(Inner {
                saved,
                sending: Sending::Idle,
                error: None,
            }),
            path,
            service,
            counts,
            wake: Mutex::new(None),
        }
    }

    pub fn with_file(path: PathBuf) -> Self {
        let service = Service::configured().unwrap_or_else(|error| {
            tracing::warn!(%error, "online service unavailable");
            None
        });
        let counts = !cfg!(debug_assertions) || std::env::var_os(URL_VARIABLE).is_some();
        Self::new(Some(path), service, counts)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, saved: &Saved) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let write = || {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)?;
            }
            let temporary = path.with_extension("json.tmp");
            std::fs::write(&temporary, serde_json::to_vec_pretty(saved)?)?;
            std::fs::rename(temporary, path)
        };
        write().map_err(|error: std::io::Error| error.to_string())
    }

    /// Whether there is a service to count for, so that asking makes sense.
    fn available(&self) -> bool {
        self.service.is_some() && self.path.is_some()
    }

    pub fn view(&self) -> Value {
        let inner = self.lock();
        let saved = &inner.saved;
        let current = saved.question_version == QUESTION_VERSION;
        json!({
            "available": self.available(),
            "allowed": saved.allowed.filter(|_| current),
            "reports": saved.reports.len(),
            "sending": inner.sending,
            "error": inner.error,
        })
    }

    pub fn answer(&self, allowed: bool) -> Result<(), String> {
        let mut inner = self.lock();
        let mut next = inner.saved.clone();
        next.allowed = Some(allowed);
        next.question_version = QUESTION_VERSION;
        next.answered_unix = unix_now();
        if allowed {
            if !next.installed {
                next.installed = true;
                next.add("install");
            }
        } else {
            // Nothing noted before a "no" may be sent after a later "yes".
            if next.waiting.contains_key("install") {
                next.installed = false;
            }
            next.waiting.clear();
            next.day.clear();
            next.month.clear();
        }
        self.save(&next)?;
        inner.saved = next;
        drop(inner);
        self.wake_up();
        Ok(())
    }

    /// Notes an event, if the user agreed to it.
    pub fn note(&self, event: &str) {
        let mut inner = self.lock();
        if inner.saved.agrees() {
            inner.saved.add(event);
            let _ = self.save(&inner.saved);
        }
    }

    fn note_crash(&self, at: u64) {
        let mut inner = self.lock();
        if inner.saved.agrees() && inner.saved.crash != at {
            inner.saved.crash = at;
            inner.saved.add("crash");
            let _ = self.save(&inner.saved);
        }
    }

    /// Sends what is due. Failures are quiet; the next round tries again.
    fn send_counts(&self, now: u64) {
        let date = startlog::utc(now)[..10].to_owned();
        let counts = {
            let inner = self.lock();
            if !self.counts || !inner.saved.agrees() {
                return;
            }
            inner.saved.due(&date)
        };
        let Some(service) = self.service.as_ref().filter(|_| !counts.is_empty()) else {
            return;
        };
        let reply = service.call(
            "report_usage",
            &json!({ "version": VERSION, "os": system(), "counts": counts }),
        );
        if reply.as_ref().is_err_and(Error::is_temporary) {
            return;
        }
        let mut inner = self.lock();
        // The user may have withdrawn in the meantime.
        if inner.saved.agrees() {
            inner.saved.sent(&date, &counts);
            let _ = self.save(&inner.saved);
        }
    }

    fn wake_up(&self) {
        let wake = self.wake.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(wake) = &*wake {
            let _ = wake.send(());
        }
    }

    /// Counts this start and sends from now on in the background.
    pub fn start(self: &Arc<Self>) {
        self.note(if std::env::var_os(AUTOSTART_VARIABLE).is_some() {
            "autostart"
        } else {
            "start"
        });
        let (wake, woken) = mpsc::channel();
        *self.wake.lock().unwrap_or_else(|e| e.into_inner()) = Some(wake);
        // Weak: the thread ends with the service.
        let usage = Arc::downgrade(self);
        let run = move || {
            let mut pause = FIRST_AFTER;
            while !matches!(
                woken.recv_timeout(pause),
                Err(RecvTimeoutError::Disconnected)
            ) {
                pause = EVERY;
                let Some(usage) = usage.upgrade() else {
                    return;
                };
                if let Some(crash) = startlog::crash() {
                    usage.note_crash(crash.at);
                }
                usage.send_counts(unix_now());
            }
        };
        if let Err(error) = std::thread::Builder::new().name("usage".into()).spawn(run) {
            tracing::warn!(%error, "usage is not counted");
        }
    }

    /// Runs one request to the service in the background; `view` tells the result.
    fn send(
        self: &Arc<Self>,
        work: impl FnOnce(&Self, &Service) -> Result<(), String> + Send + 'static,
    ) -> Result<(), String> {
        if self.service.is_none() {
            return Err("The online service is switched off".into());
        }
        {
            let mut inner = self.lock();
            if inner.sending == Sending::Running {
                return Err("A report is already being sent".into());
            }
            inner.sending = Sending::Running;
            inner.error = None;
        }
        let usage = self.clone();
        let spawned = std::thread::Builder::new()
            .name("report".into())
            .spawn(move || {
                let result = match &usage.service {
                    Some(service) => work(&usage, service),
                    None => Ok(()),
                };
                let mut inner = usage.lock();
                inner.sending = if result.is_ok() {
                    Sending::Done
                } else {
                    Sending::Failed
                };
                inner.error = result.err();
            });
        if let Err(error) = spawned {
            self.lock().sending = Sending::Failed;
            return Err(error.to_string());
        }
        Ok(())
    }

    /// Sends exactly the text the user has read, plus their own words.
    pub fn send_report(self: &Arc<Self>, text: String, message: String) -> Result<(), String> {
        if text.trim().is_empty() || text.len() > crate::bug_report::MAX_TEXT {
            return Err("The report is empty or too long".into());
        }
        let message: String = message.trim().chars().take(2000).collect();
        self.send(move |usage, service| {
            // Tests must not touch the notes of the person who runs them.
            let crash = (!cfg!(test)).then(startlog::crash).flatten();
            let cause = crash
                .as_ref()
                .map(|c| format!("{} {}", c.program, c.place))
                .unwrap_or_default();
            let code = service.call(
                "send_report",
                &json!({
                    "version": crash.as_ref().map_or(VERSION, |c| &c.version),
                    "os": system(),
                    "crash": crash.is_some(),
                    "cause": cause.chars().take(200).collect::<String>(),
                    "message": message,
                    "body": text,
                }),
            )?;
            if crash.is_some() {
                startlog::forget_crash();
            }
            if let Some(code) = code.as_str() {
                let mut inner = usage.lock();
                inner.saved.reports.push(code.into());
                usage.save(&inner.saved)?;
            }
            Ok(())
        })
    }

    /// Deletes every report that was sent from this computer.
    pub fn delete_reports(self: &Arc<Self>) -> Result<(), String> {
        self.send(|usage, service| {
            let codes = usage.lock().saved.reports.clone();
            for code in codes {
                service.call("delete_report", &json!({ "code": code }))?;
                let mut inner = usage.lock();
                inner.saved.reports.retain(|c| *c != code);
                usage.save(&inner.saved)?;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freergb_effect_host::online::stand_in;

    /// 2026-12-23 19:16:08 UTC
    const NOW: u64 = 1_798_053_368;
    const DAY: u64 = 86_400;

    fn file(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("frgb-{name}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        path
    }

    #[test]
    fn nothing_is_noted_or_sent_without_a_yes() {
        let path = file("usage-no");
        // Any request would fail: the stand-in answers none.
        let (service, server) = stand_in(Vec::new());
        let usage = Usage::new(Some(path.clone()), Some(service), true);
        assert_eq!(usage.view()["allowed"], Value::Null);
        usage.note("start");
        usage.note_crash(1);
        usage.send_counts(NOW);
        assert!(!path.exists());
        usage.answer(false).unwrap();
        usage.note("start");
        usage.send_counts(NOW);
        assert_eq!(usage.view()["allowed"], false);
        assert!(usage.lock().saved.waiting.is_empty());
        assert!(server.join().unwrap().is_empty());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_computer_counts_once_a_day_and_once_a_month_without_an_id() {
        let path = file("usage-yes");
        let ok = || (204, Value::Null);
        let (service, server) = stand_in(vec![(503, json!({})), ok(), ok(), ok()]);
        let usage = Usage::new(Some(path.clone()), Some(service), true);
        usage.answer(true).unwrap();
        usage.note("open");
        usage.send_counts(NOW); // fails and is kept
        usage.send_counts(NOW);
        usage.send_counts(NOW + 60); // nothing new, no request
        usage.note_crash(7);
        usage.note_crash(7);
        usage.send_counts(NOW + DAY);
        usage.send_counts(NOW + 10 * DAY);
        let calls = server.join().unwrap();
        let counts: Vec<_> = calls.iter().map(|c| c.1["counts"].clone()).collect();
        let first = json!({"install": 1, "open": 1, "active_day": 1, "active_month": 1});
        assert_eq!(counts[0], first);
        assert_eq!(counts[1], first);
        assert_eq!(counts[2], json!({"crash": 1, "active_day": 1}));
        assert_eq!(counts[3], json!({"active_day": 1, "active_month": 1}));
        let fields: Vec<_> = calls[1].1.as_object().unwrap().keys().collect();
        assert_eq!(fields, ["counts", "os", "version"], "nothing else is sent");
        // A later no and yes does not count the installation again.
        let usage = Usage::new(Some(path.clone()), None, true);
        usage.answer(false).unwrap();
        usage.answer(true).unwrap();
        assert!(usage.lock().saved.waiting.is_empty());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_report_can_be_deleted_with_the_code_it_returned() {
        let path = file("usage-report");
        let (service, server) = stand_in(vec![(200, json!("c0de")), (200, json!(true))]);
        let usage = Arc::new(Usage::new(Some(path.clone()), Some(service), true));
        let finish = |usage: &Usage| {
            while usage.view()["sending"] == "running" {
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        assert!(usage.send_report(" ".into(), String::new()).is_err());
        usage.send_report("facts".into(), " words ".into()).unwrap();
        finish(&usage);
        assert_eq!(usage.view()["sending"], "done");
        assert_eq!(usage.view()["reports"], 1);
        usage.delete_reports().unwrap();
        finish(&usage);
        assert_eq!(usage.view()["reports"], 0);
        let calls = server.join().unwrap();
        assert_eq!(calls[0].1["body"], "facts");
        assert_eq!(calls[0].1["message"], "words");
        assert_eq!(calls[1], ("delete_report".into(), json!({"code": "c0de"})));
        std::fs::remove_file(path).unwrap();
    }
}
