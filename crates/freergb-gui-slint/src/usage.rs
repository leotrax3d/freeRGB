//! The user's answer to being counted, deleting sent reports, and the question
//! after a crash. The service counts and sends; without a yes it does neither.

use crate::ctx::Ctx;
use crate::i18n::t;
use crate::ui::{Onboarding, Usage};
use serde_json::{json, Value};
use slint::ComponentHandle;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

const POLL: Duration = Duration::from_millis(400);

pub fn init(ctx: &Ctx) {
    let ui = ctx.ui();
    let g = ui.global::<Usage>();
    let c = ctx.clone();
    g.on_set(move |allowed| answer(&c, allowed));
    let c = ctx.clone();
    g.on_delete_reports(move || {
        c.ui().global::<Usage>().set_busy(true);
        run(
            &c,
            "diagnostics.delete_reports",
            Value::Null,
            |ctx, result| {
                ctx.ui().global::<Usage>().set_busy(false);
                match result {
                    Ok(()) => ctx.toast(&t("usage.reports.deleted")),
                    Err(error) => ctx.toast_error(&error),
                }
            },
        );
    });
    let known = Rc::new(Cell::new(false));
    ctx.on_slice(move |ctx, slice, value| {
        if slice == "connection" && value["connected"] == true && !known.replace(true) {
            ctx.call("usage.opened", Value::Null, |_, _| {});
            ctx.call("usage.get", Value::Null, |ctx, reply| {
                if let Ok(view) = reply {
                    show(ctx, &view);
                }
                ctx.call("diagnostics.crash", Value::Null, |ctx, reply| {
                    // The setup covers the window; the next start asks.
                    let covered = ctx.ui().global::<Onboarding>().get_active();
                    if !covered && reply.is_ok_and(|crash| crash.is_object()) {
                        crate::bug_report::create(ctx);
                    } else {
                        crate::onboarding::ask_for_usage(ctx);
                    }
                });
            });
        }
    });
}

fn show(ctx: &Ctx, view: &Value) {
    let ui = ctx.ui();
    let g = ui.global::<Usage>();
    let available = view["available"] == true;
    g.set_available(available);
    g.set_asks(available && view["allowed"].is_null());
    g.set_allowed(view["allowed"] == true);
    g.set_reports(view["reports"].as_i64().unwrap_or(0) as i32);
}

pub fn answer(ctx: &Ctx, allowed: bool) {
    // Asked once, even if saving fails; no answer counts as a no.
    ctx.ui().global::<Usage>().set_asks(false);
    ctx.call(
        "usage.set",
        json!({ "allowed": allowed }),
        move |ctx, reply| match reply {
            Ok(view) => show(ctx, &view),
            Err(error) => {
                ctx.ui().global::<Usage>().set_allowed(!allowed);
                ctx.fail(&error);
            }
        },
    );
}

/// Starts a request the service passes on to the internet, and waits for its end.
pub fn run(
    ctx: &Ctx,
    method: &str,
    params: Value,
    done: impl FnOnce(&Ctx, Result<(), String>) + 'static,
) {
    ctx.call(method, params, move |ctx, reply| match reply {
        Ok(_) => wait(ctx, Box::new(done)),
        Err(error) => done(ctx, Err(crate::ctx::error_text(&error))),
    });
}

type Done = Box<dyn FnOnce(&Ctx, Result<(), String>)>;

fn wait(ctx: &Ctx, done: Done) {
    let c = ctx.clone();
    slint::Timer::single_shot(POLL, move || {
        c.call("usage.get", Value::Null, move |ctx, reply| match reply {
            Ok(view) if view["sending"] == "running" => wait(ctx, done),
            Ok(view) => {
                show(ctx, &view);
                done(
                    ctx,
                    match view["error"].as_str() {
                        Some(_) => Err(t("usage.failed")),
                        None => Ok(()),
                    },
                );
            }
            Err(error) => done(ctx, Err(crate::ctx::error_text(&error))),
        });
    });
}
