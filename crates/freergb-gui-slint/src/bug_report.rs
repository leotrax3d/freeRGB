//! "Report a problem": the service collects and redacts, this shows it all.
//! Nothing leaves the computer before the user presses a button.

use crate::ctx::{error_text, on_ui, Ctx};
use crate::dialog;
use crate::i18n::t;
use crate::ui::BugReport;
use crate::usage;
use serde_json::{json, Value};
use slint::ComponentHandle;

pub fn init(ctx: &Ctx) {
    let ui = ctx.ui();
    let g = ui.global::<BugReport>();
    let c = ctx.clone();
    g.on_create(move || create(&c));
    let c = ctx.clone();
    g.on_close(move || {
        let ui = c.ui();
        let g = ui.global::<BugReport>();
        g.set_open(false);
        if g.get_crash() {
            // Asked once per crash.
            c.call("diagnostics.crash.dismiss", Value::Null, |_, _| {});
        }
    });
    let c = ctx.clone();
    g.on_send(move || {
        let ui = c.ui();
        let g = ui.global::<BugReport>();
        g.set_sending(true);
        let report = json!({
            "reviewed": true,
            "text": g.get_text().as_str(),
            "message": g.get_message().as_str(),
        });
        usage::run(&c, "diagnostics.send_report", report, |ctx, result| {
            let ui = ctx.ui();
            let g = ui.global::<BugReport>();
            g.set_sending(false);
            match result {
                Ok(()) => {
                    g.set_open(false);
                    ctx.toast(&t("settings.report.sent"));
                }
                Err(error) => ctx.toast_error(&error),
            }
        });
    });
    let c = ctx.clone();
    g.on_save(move || {
        let text = c.ui().global::<BugReport>().get_text().to_string();
        let title = t("settings.report.save");
        std::thread::spawn(move || {
            let chosen = dialog::choose(&dialog::Request {
                title: &title,
                filter: "Text",
                save: Some("freeRGB-report.txt"),
                kind: "txt",
                start: "",
            });
            let result = chosen.map(|path| path.map(|p| std::fs::write(p, text)));
            on_ui(move |ctx| match result {
                Ok(Some(Ok(()))) => ctx.toast(&t("settings.report.saved")),
                Ok(Some(Err(error))) => ctx.toast_error(&error.to_string()),
                Ok(None) => {}
                Err(()) => ctx.toast_error(&t("cooling.fancontrol.noDialog")),
            });
        });
    });
}

pub fn create(ctx: &Ctx) {
    ctx.call(
        "diagnostics.bug_report",
        json!({}),
        |ctx, reply| match reply {
            Ok(report) => show(ctx, &report),
            Err(error) => ctx.toast_error(&error_text(&error)),
        },
    );
}

fn show(ctx: &Ctx, report: &Value) {
    let ui = ctx.ui();
    let g = ui.global::<BugReport>();
    g.set_text(report["text"].as_str().unwrap_or_default().into());
    g.set_url(report["url"].as_str().unwrap_or_default().into());
    g.set_crash(report["crash"] == true);
    g.set_message("".into());
    g.set_sending(false);
    g.set_open(true);
}
