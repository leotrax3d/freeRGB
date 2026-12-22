//! freeRGB GUI in Slint with a shadcn/ui look. Holds no device logic: every
//! action is a call to freergbd, made off the UI thread (see `ctx`).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cooling;
mod ctx;
mod devices;
mod headers;
mod i18n;
mod keyboard;
mod lighting;
mod onboarding;
mod macros;
mod marketplace;
mod models;
mod monitoring;
mod prefs;
mod profiles;
mod scene;
mod sensors;
mod settings;

#[allow(unsafe_code, clippy::all)]
mod ui {
    slint::include_modules!();
}

use i18n::{t, tf};
use serde_json::Value;
use slint::ComponentHandle;
use ui::{AppWindow, Shell, Tr};

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    let tr = ui.global::<Tr>();
    tr.on_lookup(|key, _| t(&key).into());
    tr.on_lookup_named(|key, name, _| tf(&key, &[("name", &name)]).into());

    let ctx = ctx::Ctx::new(&ui);
    settings::init(&ctx);
    lighting::init(&ctx);
    devices::init(&ctx);
    profiles::init(&ctx);
    headers::init(&ctx);
    keyboard::init(&ctx);
    onboarding::init(&ctx);
    macros::init(&ctx);
    marketplace::init(&ctx);
    cooling::init(&ctx);
    monitoring::init(&ctx);
    ctx.on_slice(shell_state);

    let shell = ui.global::<Shell>();
    shell.set_status(t("status.connecting").into());
    let pages = ctx.clone();
    shell.on_page_changed(move |page| pages.set_page(page));
    // `--page N` opens a page directly (used for screenshots and shortcuts).
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--page") {
        shell.set_page(args.next().and_then(|n| n.parse().ok()).unwrap_or(0));
    }
    ctx.set_page(shell.get_page());
    ui.run()
}

/// Status line and the warning banner above every page.
fn shell_state(ctx: &ctx::Ctx, slice: &str, _: &Value) {
    if !matches!(slice, "connection" | "diagnostics") {
        return;
    }
    let ui = ctx.ui();
    let shell = ui.global::<Shell>();
    let connected = ctx.slice("connection")["connected"] == true;
    let diagnostics = ctx.slice("diagnostics");
    shell.set_connecting(false);
    shell.set_connected(connected);
    if !connected {
        shell.set_status(t("status.offline").into());
        shell.set_banner(t("shell.offline.title").into());
        return;
    }
    shell.set_status(
        diagnostics["measured_fps"]
            .as_f64()
            .map_or_else(
                || t("status.running"),
                |fps| tf("status.runningFps", &[("fps", &format!("{fps:.0}"))]),
            )
            .into(),
    );
    let conflicts: Vec<_> = diagnostics["conflicts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    shell.set_banner(
        match conflicts.as_slice() {
            [] => String::new(),
            names if names.contains(&"Paused by you") => t("shell.paused"),
            [name] => tf("shell.conflict_one", &[("names", name)]),
            names => tf("shell.conflict_other", &[("names", &names.join(", "))]),
        }
        .into(),
    );
}
