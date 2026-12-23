//! `diagnostics.bug_report`: everything a bug report needs, with personal data
//! removed. It only returns text; the user reads it and sends it themselves.

use crate::redact::Redactor;
use crate::{lock, logbuf, SharedEngine};
use serde_json::{json, Value};

const ISSUES: &str = "https://github.com/leotrax3d/freeRGB/issues/new";
/// Longer links are cut off or refused by browsers and GitHub.
const MAX_URL: usize = 7000;
const PROMPT: &str = "## What happened?\n\n\n## What did you expect?\n\n\n";

fn system() -> String {
    let name = std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|l| l.strip_prefix("PRETTY_NAME="))
                .map(|v| v.trim_matches('"').to_owned())
        });
    format!(
        "{} {}{}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        name.map_or_else(String::new, |n| format!(", {n}"))
    )
}

fn redactor(engine: &mut crate::engine::Engine, modules: Vec<String>) -> Redactor {
    let mut r = Redactor::new(modules);
    let env = |name: &str| std::env::var(name).unwrap_or_default();
    for name in ["USER", "USERNAME", "LOGNAME"] {
        let user = env(name);
        // `root` is nobody's name and appears in ordinary words of a log.
        if user != "root" {
            r.hide(&user, "<user>");
        }
    }
    for home in [env("HOME"), env("USERPROFILE")] {
        if let Some(folder) = home.rsplit(['/', '\\']).next().filter(|f| *f != "root") {
            r.hide(folder, "<user>");
        }
    }
    r.hide(&env("COMPUTERNAME"), "<computer>");
    let hostname = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    r.hide(&hostname, "<computer>");
    for device in engine.devices() {
        if let Some(serial) = &device.info.serial {
            r.hide(serial, "<serial>");
        }
        // Network lights are named by the user.
        if device.info.id.0.starts_with("net:") {
            r.hide(&device.info.name, "<network light>");
        }
    }
    let names = engine
        .cooling_profiles
        .names()
        .into_iter()
        .chain(
            engine
                .profiles_dir()
                .and_then(|d| crate::profiles::list(d).ok())
                .unwrap_or_default(),
        )
        .chain(
            engine
                .layouts_dir()
                .and_then(|d| crate::layouts::list(&d).ok())
                .unwrap_or_default(),
        );
    let effects = engine
        .custom_effects_dir()
        .and_then(|d| crate::custom_effects::list(&d).ok())
        .unwrap_or_default();
    let macros = engine
        .controls
        .call("macros.list", &Value::Null)
        .ok()
        .and_then(|m| Some(m.as_object()?.keys().cloned().collect::<Vec<_>>()))
        .unwrap_or_default();
    for name in names
        .collect::<Vec<_>>()
        .into_iter()
        .chain(effects)
        .chain(macros)
    {
        r.hide(&name, "<name>");
    }
    r
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The issue link with as many of the newest log lines as fit.
fn link(title: &str, facts: &str, log: &[String]) -> String {
    let url = |count: usize| {
        let lines = log[log.len() - count..].join("\n");
        let body = format!("{PROMPT}{facts}\n## Log\n```\n{lines}\n```\n");
        format!("{ISSUES}?title={}&body={}", encode(title), encode(&body))
    };
    let mut count = log.len();
    while count > 0 && url(count).len() > MAX_URL {
        count -= 1;
    }
    let mut link = url(count);
    // Very many devices can fill the link without any log.
    link.truncate(MAX_URL);
    if let Some(at) = link.rfind('%').filter(|at| at + 3 > link.len()) {
        link.truncate(at);
    }
    link
}

pub fn create(engine: &SharedEngine) -> Value {
    let manager = lock(engine).modules.clone();
    let modules = manager.map(|m| m.status().installed).unwrap_or_default();
    let mut engine = lock(engine);
    let r = redactor(&mut engine, modules.iter().map(|m| m.id.clone()).collect());

    let version = env!("CARGO_PKG_VERSION");
    let mut facts = format!(
        "## System\n- freeRGB {version}\n- {}\n\n## Devices\n",
        r.line(&system())
    );
    let devices = engine.devices();
    if devices.is_empty() {
        facts.push_str("- none\n");
    }
    for device in &devices {
        let info = &device.info;
        // The name of a network light is the user's own text.
        let name = if info.id.0.starts_with("net:") {
            "Network light"
        } else {
            &info.name
        };
        let status = match device.status {
            freergb_device_api::DeviceStatus::Connected => "connected",
            freergb_device_api::DeviceStatus::Disconnected => "disconnected",
            freergb_device_api::DeviceStatus::Faulted(_) => "faulted",
        };
        facts.push_str(&format!(
            "- {} ({}), {status}, {} LEDs, `{}`\n",
            r.line(name),
            r.line(&info.vendor),
            device.leds,
            r.device_id(&info.id.0),
        ));
        if let Some(error) = &device.last_error {
            facts.push_str(&format!("  - error: {}\n", r.line(error)));
        }
    }
    facts.push_str("\n## Modules\n");
    if modules.is_empty() {
        facts.push_str("- none\n");
    }
    for module in &modules {
        facts.push_str(&format!("- {} {}\n", module.id, module.version));
    }

    let log: Vec<_> = logbuf::lines().iter().map(|l| r.line(l)).collect();
    let title = format!("Bug report (freeRGB {version}, {})", std::env::consts::OS);
    let url = link(&title, &facts, &log);
    let text = format!("{facts}\n## Log\n{}\n", log.join("\n"));
    json!({"title": title, "text": text, "url": url})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use freergb_core::{LedLayout, Rgb};
    use freergb_device_api::VirtualDevice;
    use std::sync::{Arc, Mutex};

    #[test]
    fn report_lists_devices_and_log_without_addresses() {
        let mut engine = Engine::new(freergb_effects::EffectSpec::Solid { color: Rgb::RED }, 30);
        engine.add_device(Box::new(VirtualDevice::new(
            "Desk strip",
            LedLayout::strip(3),
        )));
        logbuf::push("WARN lamp 10.1.2.3 did not answer");
        let report = create(&Arc::new(Mutex::new(engine)));
        let text = report["text"].as_str().unwrap();
        assert!(
            text.contains("3 LEDs") && text.contains("lamp <address>"),
            "{text}"
        );
        assert!(!text.contains("10.1.2.3"));
        assert!(report["url"].as_str().unwrap().starts_with(ISSUES));
    }

    #[test]
    fn links_stay_short_and_keep_the_newest_lines() {
        let log: Vec<_> = (0..500).map(|i| format!("line number {i}")).collect();
        let url = link("t", "facts", &log);
        assert!(url.len() <= MAX_URL);
        assert!(url.contains("number%20499") && !url.contains("number%200%0A"));
        assert!(link("t", &"ä".repeat(5000), &[]).len() <= MAX_URL);
    }
}
