//! Devices page: status and brightness per device, setup of new hardware and
//! the placement of devices on the effect canvas.

use crate::ctx::Ctx;
use crate::i18n::{t, tf};
use crate::ui::{DeviceRow, Devices, SensorRow, SetupRow, Tone};
use freergb_core::Region;
use serde_json::{json, Value};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

const EDIT_GRACE: Duration = Duration::from_millis(1500);
const MIN_SIZE: f32 = 0.05;

pub fn init(ctx: &Ctx) {
    let rows: Rc<VecModel<DeviceRow>> = Rc::default();
    let edited: Rc<Cell<Option<Instant>>> = Rc::default();
    let ui = ctx.ui();
    let g = ui.global::<Devices>();
    g.set_rows(rows.clone().into());

    let (c, model, at) = (ctx.clone(), rows.clone(), edited.clone());
    g.on_set_brightness(move |id, value| {
        at.set(Some(Instant::now()));
        // Update the row too, so later refreshes start from the new value.
        if let Some(i) =
            (0..model.row_count()).find(|i| model.row_data(*i).is_some_and(|r| r.id == id))
        {
            if let Some(mut row) = model.row_data(i) {
                row.brightness = value;
                model.set_row_data(i, row);
            }
        }
        c.act(
            "devices.set_brightness",
            json!({ "id": id.as_str(), "value": value }),
            "",
        );
    });

    let (c, model, at) = (ctx.clone(), rows.clone(), edited.clone());
    g.on_set_region(move |index, x, y, w, h, commit| {
        let Some(mut row) = model.row_data(index as usize) else {
            return;
        };
        at.set(Some(Instant::now()));
        let r = fit(x, y, w, h);
        (row.x, row.y, row.w, row.h) = (r.x, r.y, r.w, r.h);
        let id = row.id.to_string();
        model.set_row_data(index as usize, row);
        if commit {
            c.act(
                "devices.set_region",
                json!({ "id": id, "x": r.x, "y": r.y, "w": r.w, "h": r.h }),
                "",
            );
        }
    });

    let c = ctx.clone();
    g.on_light_test(move |id| {
        c.act(
            "modules.light_test",
            json!({ "devices": [id.as_str()] }),
            "",
        )
    });
    let setup = |method: &'static str| {
        let c = ctx.clone();
        move |key: slint::SharedString| c.act(method, json!({ "keys": [key.as_str()] }), "")
    };
    g.on_setup_start(setup("modules.setup.start"));
    g.on_setup_retry(setup("modules.setup.retry"));
    g.on_setup_forget(setup("modules.forget"));

    ctx.on_slice(move |ctx, slice, value| match slice {
        "devices" => {
            let busy = edited.get().is_some_and(|at| at.elapsed() < EDIT_GRACE);
            show(ctx, &rows, value, busy);
        }
        "modules_setup" => show_setup(ctx, value),
        _ => {}
    });
}

/// Keeps a dragged rectangle inside the canvas and at a usable size.
fn fit(x: f32, y: f32, w: f32, h: f32) -> Region {
    let (w, h) = (w.clamp(MIN_SIZE, 1.0), h.clamp(MIN_SIZE, 1.0));
    Region {
        x: x.clamp(0.0, 1.0 - w),
        y: y.clamp(0.0, 1.0 - h),
        w,
        h,
    }
}

fn row(device: &Value) -> DeviceRow {
    let info = &device["info"];
    let kind = info["kind"].as_str().unwrap_or("Other");
    let (status, tone, fault) = match &device["status"] {
        Value::String(s) if s == "Connected" => ("devices.status.connected", Tone::Success, None),
        Value::Object(o) => (
            "devices.status.faulted",
            Tone::Danger,
            o.values().next().and_then(Value::as_str),
        ),
        _ => ("devices.status.disconnected", Tone::Neutral, None),
    };
    let region: Region = serde_json::from_value(device["region"].clone()).unwrap_or(Region::FULL);
    let sensors: Vec<SensorRow> = device["sensors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| SensorRow {
            name: s["name"].as_str().unwrap_or_default().into(),
            value: s["value"]
                .as_f64()
                .map_or_else(
                    || "–".to_owned(),
                    |v| format!("{v:.0} {}", s["unit"].as_str().unwrap_or_default()),
                )
                .into(),
        })
        .collect();
    let leds = device["leds"].as_u64().unwrap_or(0).to_string();
    DeviceRow {
        id: info["id"].as_str().unwrap_or_default().into(),
        name: info["name"].as_str().unwrap_or_default().into(),
        detail: tf(
            "layout.leds",
            &[
                ("n", &leds),
                ("vendor", info["vendor"].as_str().unwrap_or_default()),
            ],
        )
        .into(),
        kind: kind.into(),
        status: t(status).into(),
        tone,
        fault: fault
            .or(device["last_error"].as_str())
            .unwrap_or_default()
            .into(),
        brightness: device["brightness"].as_f64().unwrap_or(1.0) as f32,
        sensors: ModelRc::new(VecModel::from(sensors)),
        x: region.x,
        y: region.y,
        w: region.w,
        h: region.h,
    }
}

fn show(ctx: &Ctx, model: &VecModel<DeviceRow>, devices: &Value, busy: bool) {
    let list = devices.as_array().map(Vec::as_slice).unwrap_or_default();
    let mut next: Vec<_> = list.iter().map(row).collect();
    let connected = list
        .iter()
        .filter(|d| d["status"] == "Connected")
        .count()
        .to_string();
    let total = list.len().to_string();
    ctx.ui().global::<Devices>().set_summary(
        tf(
            "devices.summary",
            &[("connected", &connected), ("total", &total)],
        )
        .into(),
    );
    let same_ids = model.row_count() == next.len()
        && next
            .iter()
            .enumerate()
            .all(|(i, n)| model.row_data(i).is_some_and(|o| o.id == n.id));
    if !same_ids {
        model.set_vec(next);
        return;
    }
    for (i, new) in next.iter_mut().enumerate() {
        let Some(old) = model.row_data(i) else {
            continue;
        };
        if busy {
            // Do not pull a slider or rectangle back while the user moves it.
            new.brightness = old.brightness;
            (new.x, new.y, new.w, new.h) = (old.x, old.y, old.w, old.h);
        }
        if (
            &new.name,
            &new.detail,
            &new.status,
            &new.fault,
            new.brightness,
            new.x,
            new.y,
            new.w,
            new.h,
        ) != (
            &old.name,
            &old.detail,
            &old.status,
            &old.fault,
            old.brightness,
            old.x,
            old.y,
            old.w,
            old.h,
        ) || !new.sensors.iter().eq(old.sensors.iter())
        {
            model.set_row_data(i, new.clone());
        }
    }
}

fn setup_row(card: &Value) -> Option<SetupRow> {
    let text = |key: &str| card[key].as_str().unwrap_or_default();
    let phase = text("phase");
    let is = |key: &str| card[key] == true;
    let supported = !card["module"].is_null() && !is("builtin");
    // Built-in devices and finished ones already appear as device cards.
    if is("dismissed") || is("builtin") || phase == "ready" && !is("configured") {
        return None;
    }
    let tone = match phase {
        "ready" => Tone::Success,
        "failed" => Tone::Danger,
        "downloading" | "verifying" | "installing" | "initializing" => Tone::Warning,
        _ => Tone::Neutral,
    };
    let hint = match phase {
        "failed" => {
            let kind = card["error"]["kind"].as_str().unwrap_or("other");
            let key = format!("setup.err.{kind}");
            let known = t(&key);
            if known == key {
                t("setup.err.other")
            } else {
                known
            }
        }
        "unsupported" => t("setup.card.cannot"),
        "detected" if is("installed") => t("setup.card.installed"),
        "detected" => card["download_size"]
            .as_u64()
            .map_or_else(String::new, |size| {
                tf(
                    "setup.card.needs",
                    &[("size", &format!("{:.1} MB", size as f64 / 1e6))],
                )
            }),
        _ => text("vendor").to_owned(),
    };
    let total = card["progress"]["total"].as_f64().unwrap_or(0.0);
    let progress = if phase == "downloading" && total > 0.0 {
        (card["progress"]["done"].as_f64().unwrap_or(0.0) / total) as f32
    } else {
        -1.0
    };
    Some(SetupRow {
        key: text("key").into(),
        name: text("name").into(),
        kind: text("kind").into(),
        phase: t(&format!("setup.phase.{phase}")).into(),
        tone,
        hint: hint.into(),
        progress,
        can_start: supported && phase == "detected",
        can_retry: supported && phase == "failed",
        can_forget: is("configured"),
    })
}

fn show_setup(ctx: &Ctx, status: &Value) {
    let rows: Vec<_> = status["cards"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(setup_row)
        .collect();
    ctx.ui()
        .global::<Devices>()
        .set_setup(ModelRc::new(VecModel::from(rows)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_stay_on_the_canvas() {
        for (x, y, w, h) in [
            (-1.0, 2.0, 0.3, 0.3),
            (0.9, 0.9, 0.5, 0.5),
            (0.0, 0.0, 3.0, 0.0),
        ] {
            let r = fit(x, y, w, h);
            assert!(r.is_valid(), "{r:?}");
            assert!(r.x + r.w <= 1.0001 && r.y + r.h <= 1.0001, "{r:?}");
        }
    }

    #[test]
    fn faults_are_shown_with_their_message() {
        let row = row(&json!({
            "info": {"id": "a", "name": "A", "vendor": "V", "kind": "Mouse"},
            "status": {"Faulted": "no answer"}, "leds": 2, "brightness": 0.5,
        }));
        assert_eq!(row.fault, "no answer");
        assert_eq!(row.tone, Tone::Danger);
        assert_eq!((row.x, row.w), (0.0, 1.0));
    }

    #[test]
    fn only_supported_cards_can_be_set_up() {
        let card = |module: Value, phase: &str| {
            setup_row(&json!({"key": "k", "name": "n", "phase": phase, "module": module})).unwrap()
        };
        assert!(card(json!("razer-chroma"), "detected").can_start);
        assert!(!card(Value::Null, "unsupported").can_start);
        assert!(card(json!("razer-chroma"), "failed").can_retry);
    }
}
