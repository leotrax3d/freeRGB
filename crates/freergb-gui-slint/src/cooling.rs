//! Cooling page: curve editor (`curve`), live fan control (`fans`) and the
//! rarely used settings (`expert`). Nothing here changes a fan without an
//! explicit click, and never before the safety notice is accepted.

mod curve;
mod expert;
mod fans;
mod safety;

use crate::ctx::Ctx;
use crate::i18n::t;
use crate::models::{set_model, strings};
use crate::sensors::{self, Sensor};
use crate::ui::{Cooling, LiveTile, SafetyText};
use freergb_control::FanCurve;
use serde_json::{json, Value};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Tiles above the curve; the monitoring page lists every sensor.
const MAX_TILES: usize = 12;

type Shared = Rc<RefCell<State>>;

/// A question whose "yes" runs the action.
#[derive(Clone, Debug, PartialEq)]
enum Ask {
    /// Load this curve (or a new one) although there are unsaved edits.
    Open(Option<String>),
    DeleteCurve(String),
    Header(String),
    Start(String),
    Background,
    Activate(String),
    DeleteProfile(String),
    Unrestricted,
    Withdraw,
}

struct State {
    // Curve editor
    curve: FanCurve,
    /// The curve as it is saved (or the untouched default).
    base: FanCurve,
    name: Option<String>,
    new_name: String,
    /// Name just stored, until the daemon's list contains it.
    saving: Option<String>,
    selected: Option<usize>,
    drag: Option<usize>,
    drag_t_min: Option<f32>,
    focus_tick: i32,
    revision: i32,
    /// Key of the live sensor for the marker, empty for the simulation.
    source: String,
    simulated: f32,
    sensors: Vec<Sensor>,
    // Live control
    headers: BTreeMap<String, fans::Draft>,
    applied: BTreeMap<String, fans::Draft>,
    pick: fans::Selection,
    duty: f32,
    profile: String,
    profile_name: String,
    // Expert settings
    confirmation: String,
    understood: bool,
    editors: expert::Editors,
    ask: Option<Ask>,
    notice_checked: [bool; safety::CONFIRMATIONS.len()],
}

impl Default for State {
    fn default() -> Self {
        Self {
            curve: FanCurve::default(),
            base: FanCurve::default(),
            name: None,
            new_name: String::new(),
            saving: None,
            selected: None,
            drag: None,
            drag_t_min: None,
            focus_tick: 0,
            revision: 0,
            source: String::new(),
            simulated: 45.0,
            sensors: Vec::new(),
            headers: BTreeMap::new(),
            applied: BTreeMap::new(),
            pick: fans::Selection::default(),
            duty: 60.0,
            profile: String::new(),
            profile_name: String::new(),
            confirmation: String::new(),
            understood: false,
            editors: expert::Editors::default(),
            ask: None,
            notice_checked: Default::default(),
        }
    }
}

fn connected(ctx: &Ctx) -> bool {
    ctx.slice("connection")["connected"] == true
}

/// Fan control stays locked unless the daemon confirms the acceptance.
fn locked(ctx: &Ctx) -> bool {
    ctx.slice("onboarding")["safety_acknowledged"] != true
}

fn ask(ctx: &Ctx, state: &mut State, what: Ask, title: String, text: String, yes: String) {
    let ui = ctx.ui();
    let g = ui.global::<Cooling>();
    g.set_ask_danger(matches!(
        what,
        Ask::Open(_)
            | Ask::DeleteCurve(_)
            | Ask::DeleteProfile(_)
            | Ask::Unrestricted
            | Ask::Withdraw
    ));
    state.ask = Some(what);
    g.set_ask_title(title.into());
    g.set_ask_text(text.into());
    g.set_ask_yes(yes.into());
    g.set_asking(true);
}

fn answer(ctx: &Ctx, shared: &Shared, yes: bool) {
    let mut s = shared.borrow_mut();
    ctx.ui().global::<Cooling>().set_asking(false);
    let Some(what) = s.ask.take().filter(|_| yes) else {
        return;
    };
    match what {
        Ask::Open(name) => {
            curve::open(ctx, &mut s, name);
            curve::show(ctx, &mut s);
        }
        Ask::DeleteCurve(name) => {
            ctx.act(
                "cooling.curves.delete",
                json!({ "name": name }),
                t("cooling.curvesSection.curveDeleted"),
            );
            curve::open(ctx, &mut s, None);
            curve::show(ctx, &mut s);
        }
        Ask::Header(id) => fans::apply_header(ctx, &mut s, shared, id, true),
        Ask::Start(mode) => fans::start(ctx, &s, &mode),
        Ask::Background => fans::run_background(ctx, &s),
        Ask::Activate(name) if !name.is_empty() && !locked(ctx) => {
            ctx.act("cooling.profiles.activate", json!({ "name": name }), "");
        }
        Ask::DeleteProfile(name) if !name.is_empty() => {
            ctx.act("cooling.profiles.delete", json!({ "name": name }), "");
        }
        Ask::Activate(_) | Ask::DeleteProfile(_) => {}
        Ask::Unrestricted if !locked(ctx) => ctx.act(
            "cooling.support.settings",
            json!({ "unrestricted_enabled": true }),
            "",
        ),
        Ask::Unrestricted => {}
        Ask::Withdraw => ctx.act("safety.revoke", Value::Null, ""),
    }
}

fn tiles(sensors: &[Sensor]) -> Vec<LiveTile> {
    let tile = |s: &Sensor| LiveTile {
        name: s.name.as_str().into(),
        detail: s.device.as_str().into(),
        value: s
            .value
            .map_or_else(|| "–".to_owned(), |v| sensors::number(v, &s.unit))
            .into(),
        unit: s.unit.as_str().into(),
        fan: s.is_speed(),
        stale: s.stale(),
    };
    let temperatures = sensors.iter().filter(|s| s.is_temperature());
    // A fan header without a tachometer never reports a speed.
    let speeds = sensors.iter().filter(|s| s.is_speed() && s.value.is_some());
    temperatures
        .chain(speeds)
        .map(tile)
        .take(MAX_TILES)
        .collect()
}

fn refresh(ctx: &Ctx, state: &mut State) {
    state.sensors = sensors::collect(&ctx.slice("devices"), &ctx.slice("monitoring_sensors"));
    let ui = ctx.ui();
    let g = ui.global::<Cooling>();
    set_model(&g.get_live(), tiles(&state.sensors), |m| g.set_live(m));
    g.set_locked(locked(ctx));
    curve::show(ctx, state);
    fans::show(ctx, state);
    expert::show(ctx, state);
}

fn init_notice(ctx: &Ctx, shared: &Shared) {
    let ui = ctx.ui();
    let g = ui.global::<Cooling>();
    g.set_notice_title(safety::TITLE.into());
    g.set_notice_risks(ModelRc::new(VecModel::from(
        safety::RISKS
            .iter()
            .map(|(title, text)| SafetyText {
                title: (*title).into(),
                text: (*text).into(),
            })
            .collect::<Vec<_>>(),
    )));
    g.set_notice_terms(strings(safety::TERMS.map(str::to_owned).to_vec()));
    g.set_notice_confirmations(strings(safety::CONFIRMATIONS.map(str::to_owned).to_vec()));
    let show_checks = |ctx: &Ctx, s: &State| {
        let ui = ctx.ui();
        let g = ui.global::<Cooling>();
        g.set_notice_checked(ModelRc::new(VecModel::from(s.notice_checked.to_vec())));
        g.set_notice_ready(s.notice_checked.iter().all(|c| *c));
    };
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_notice_show(move |open| {
        // Every reading starts with empty boxes.
        let mut s = s.borrow_mut();
        s.notice_checked = Default::default();
        show_checks(&c, &s);
        let ui = c.ui();
        let g = ui.global::<Cooling>();
        g.set_notice_sure(false);
        g.set_notice_open(open);
    });
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_notice_check(move |i, on| {
        let mut s = s.borrow_mut();
        if let Some(check) = s.notice_checked.get_mut(i as usize) {
            *check = on;
        }
        show_checks(&c, &s);
    });
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_notice_accept(move || {
        let all = s.borrow().notice_checked.iter().all(|c| *c);
        c.ui().global::<Cooling>().set_notice_sure(all);
    });
    let c = ctx.clone();
    g.on_notice_back(move || c.ui().global::<Cooling>().set_notice_sure(false));
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_notice_confirm(move || {
        let ui = c.ui();
        let g = ui.global::<Cooling>();
        g.set_notice_open(false);
        g.set_notice_sure(false);
        if s.borrow().notice_checked.iter().all(|c| *c) {
            c.act(
                "safety.acknowledge",
                json!({ "version": safety::VERSION, "accepted": true }),
                t("onboarding.accepted.title"),
            );
        }
    });
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_notice_withdraw(move || {
        ask(
            &c,
            &mut s.borrow_mut(),
            Ask::Withdraw,
            t("settings.setup.withdraw"),
            t("settings.setup.accepted"),
            t("settings.setup.withdraw"),
        );
    });
}

pub fn init(ctx: &Ctx) {
    let shared: Shared = Rc::default();
    let ui = ctx.ui();
    let g = ui.global::<Cooling>();
    curve::init(ctx, &shared);
    fans::init(ctx, &shared);
    expert::init(ctx, &shared);
    init_notice(ctx, &shared);
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_answer(move |yes| answer(&c, &s, yes));
    refresh(ctx, &mut shared.borrow_mut());

    ctx.on_slice(move |ctx, slice, value| {
        if !WATCHED.contains(&slice) {
            return;
        }
        let mut s = shared.borrow_mut();
        match slice {
            "curves" => {
                let known = |name: &String| value.get(name).is_some();
                if let Some(name) = s.saving.take().filter(known) {
                    s.name = Some(name);
                    s.new_name.clear();
                }
            }
            "hwmon" => fans::settle(&mut s),
            _ => {}
        }
        refresh(ctx, &mut s);
    });
}

const WATCHED: &[&str] = &[
    "connection",
    "onboarding",
    "devices",
    "monitoring_sensors",
    "curves",
    "hwmon",
    "providers",
    "cooling_channels",
    "cooling_session",
    "cooling_bindings",
    "cooling_background",
    "cooling_support",
    "cooling_profiles",
    "sensor_values",
    "sensor_graph",
    "sensor_sources",
    "curve_set",
    "curve_set_values",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_readings_are_marked_and_missing_fans_left_out() {
        let devices = json!([{"info": {"id": "a", "name": "Hub"}, "status": "Connected", "sensors": [
            {"id": "f0", "name": "Empty", "unit": "RPM", "value": null, "age_ms": 0},
            {"id": "f1", "name": "Fan", "unit": "RPM", "value": 900.4, "age_ms": 0},
            {"id": "t", "name": "CPU", "unit": "°C", "value": 40.0, "age_ms": 9000}]}]);
        let tiles = tiles(&sensors::collect(&devices, &Value::Null));
        assert_eq!(tiles.len(), 2);
        assert!(tiles[0].stale && !tiles[0].fan);
        assert_eq!(tiles[1].value, "900");
    }
}
