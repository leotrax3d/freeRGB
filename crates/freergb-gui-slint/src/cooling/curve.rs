//! Fan-curve editor: geometry, editing rules and the saved curves. The rules
//! for moving and inserting points live on `FanCurve` and are shared with the
//! egui client.

use super::{ask, connected, Ask, Shared, State};
use crate::ctx::Ctx;
use crate::i18n::{t, tf};
use crate::models::set_model;
use crate::sensors::Sensor;
use crate::ui::{Cooling, CurvePointRow, SavedCurve};
use freergb_control::{CurveInterpolation, FanCurve, MAX_CURVE_POINTS};
use serde_json::{json, Value};
use slint::ComponentHandle;

const T_MAX: f32 = 110.0;
/// Pointer distance (px) at which a point counts as picked.
const PICK_RADIUS: f32 = 18.0;

/// Plot area in pixels with its temperature range.
#[derive(Clone, Copy)]
pub struct Plot {
    pub t_min: f32,
    pub w: f32,
    pub h: f32,
}
impl Plot {
    fn x(&self, t: f32) -> f32 {
        ((t - self.t_min) / (T_MAX - self.t_min)).clamp(0.0, 1.0) * self.w
    }
    fn y(&self, duty: f32) -> f32 {
        (1.0 - (duty / 100.0).clamp(0.0, 1.0)) * self.h
    }
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let t = self.t_min + (x / self.w.max(1.0)).clamp(0.0, 1.0) * (T_MAX - self.t_min);
        let duty = (1.0 - (y / self.h.max(1.0)).clamp(0.0, 1.0)) * 100.0;
        (t.round(), duty.round())
    }
    fn pick(&self, curve: &FanCurve, x: f32, y: f32) -> Option<usize> {
        curve
            .points
            .iter()
            .map(|p| (self.x(p.temperature_c) - x).hypot(self.y(p.duty_percent) - y))
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, distance)| *distance <= PICK_RADIUS)
            .map(|(index, _)| index)
    }
}

/// Negative temperatures are rare, so the axis starts at 0 unless needed.
pub fn t_min(curve: &FanCurve) -> f32 {
    if curve.points.iter().any(|p| p.temperature_c < 0.0) {
        -20.0
    } else {
        0.0
    }
}

/// SVG path of the duty over temperature; `closed` fills down to the axis.
fn path(curve: &FanCurve, plot: Plot, closed: bool) -> String {
    let (Some(first), Some(last)) = (curve.points.first(), curve.points.last()) else {
        return String::new();
    };
    let mut nodes = vec![(0.0, plot.y(first.duty_percent))];
    for pair in curve.points.windows(2) {
        nodes.push((plot.x(pair[0].temperature_c), plot.y(pair[0].duty_percent)));
        if curve.interpolation == CurveInterpolation::Step {
            nodes.push((plot.x(pair[1].temperature_c), plot.y(pair[0].duty_percent)));
        }
    }
    let critical = plot.x(curve.critical_c);
    nodes.push((plot.x(last.temperature_c), plot.y(last.duty_percent)));
    nodes.push((critical, plot.y(last.duty_percent)));
    if closed {
        nodes.extend([(critical, plot.h), (0.0, plot.h)]);
    } else {
        // From the emergency temperature on, the fan runs at 100 %.
        nodes.extend([(critical, 0.0), (plot.w, 0.0)]);
    }
    let mut out = String::new();
    for (i, (x, y)) in nodes.iter().enumerate() {
        out += &format!("{}{x:.1} {y:.1} ", if i == 0 { "M" } else { "L" });
    }
    if closed {
        out.push('Z');
    }
    out
}

/// Accepts a decimal comma and a trailing unit.
pub fn parse_number(text: &str) -> Option<f32> {
    let text = text.trim().replace(',', ".").replace('−', "-");
    text.trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.')
        .parse()
        .ok()
        .filter(|v: &f32| v.is_finite())
}

pub fn short(value: f32) -> String {
    let text = format!("{value:.1}");
    text.strip_suffix(".0").map_or(text.clone(), str::to_owned)
}

/// Raises the minimum and every point below it, so the curve stays valid.
fn set_minimum(curve: &mut FanCurve, minimum: f32) {
    curve.minimum_percent = minimum.clamp(0.0, 100.0);
    for point in &mut curve.points {
        point.duty_percent = point.duty_percent.max(curve.minimum_percent);
    }
}

/// Inserts a point; a place without room leaves the curve unchanged.
fn insert(curve: &mut FanCurve, temperature: f32, duty: f32) -> Option<usize> {
    let mut next = curve.clone();
    let index = next.insert_curve_point(temperature, duty)?;
    if curve.validate().is_ok() && next.validate().is_err() {
        return None;
    }
    *curve = next;
    Some(index)
}

/// Middle of the widest gap, the first place where another point helps.
fn widest_gap(curve: &FanCurve) -> Option<(f32, f32)> {
    let pair = curve.points.windows(2).max_by(|a, b| {
        let gap = |p: &[freergb_control::CurvePoint]| p[1].temperature_c - p[0].temperature_c;
        gap(a).total_cmp(&gap(b))
    })?;
    Some((
        (pair[0].temperature_c + pair[1].temperature_c) / 2.0,
        (pair[0].duty_percent + pair[1].duty_percent) / 2.0,
    ))
}

fn remove(curve: &mut FanCurve, index: usize) -> bool {
    let possible = curve.points.len() > 2 && index < curve.points.len();
    if possible {
        curve.points.remove(index);
    }
    possible
}

/// Daemon and curve errors in the user's language where we have the text.
pub fn explain(error: &str) -> String {
    let key = [
        ("curve needs 2..64 points", "validation.curvePointCount"),
        ("invalid cooling limits", "validation.criticalTemperature"),
        ("invalid curve point", "validation.pointDuty"),
        ("temperatures must increase", "validation.monotonicCurve"),
        (
            "extends beyond critical temperature",
            "validation.curveCriticalLimit",
        ),
        ("step limits must be", "validation.rateLimit"),
        ("constant must be", "validation.duty"),
        ("trigger needs 0 <=", "validation.triggerDuty"),
        ("trigger needs idle", "validation.triggerTemperature"),
        ("mix needs 1..16", "validation.mixSources"),
        ("equilibrium needs 20", "validation.equilibriumTemperature"),
        ("equilibrium needs 0", "validation.equilibriumDuty"),
        ("equilibrium gain", "validation.equilibriumResponse"),
        ("curve cycle", "validation.curveCycle"),
        ("Invalid provider, channel", "cooling.expert.headerName"),
        ("Duplicate control or header", "cooling.expert.headerName"),
    ]
    .into_iter()
    .find(|(part, _)| error.contains(part))
    .map(|(_, key)| key);
    let Some(key) = key else {
        return error.to_owned();
    };
    // Graph errors start with the name of the node they are about.
    match error.split_once(": ") {
        Some((name, _)) if !name.contains(' ') => format!("{name}: {}", t(key)),
        _ => t(key),
    }
}

/// `cooling.curves.list` as typed curves; broken entries are left out.
pub fn saved(slice: &Value) -> Vec<(String, FanCurve)> {
    slice
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, curve)| {
            Some((name.clone(), serde_json::from_value(curve.clone()).ok()?))
        })
        .collect()
}

/// Why a new curve cannot be stored under this name.
fn name_problem(name: &str, existing: &[(String, FanCurve)]) -> Option<String> {
    existing
        .iter()
        .any(|(n, _)| n == name.trim())
        .then(|| t("cooling.curvesSection.aCurveWithThisNameExists"))
}

fn valid_name(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty() && name.len() <= 64 && !name.chars().any(char::is_control)
}

/// Marker temperature: simulated, or the live reading of the chosen sensor.
fn marker(state: &State, sensors: &[Sensor]) -> (Option<f32>, String) {
    if state.source.is_empty() {
        let duty = state.curve.duty(Some(state.simulated), 0);
        return (
            Some(state.simulated),
            format!(
                "{} °C → {} % {}",
                short(state.simulated),
                short(duty),
                t("cooling.curvesSection.simulated")
            ),
        );
    }
    let value = sensors
        .iter()
        .find(|s| s.key() == state.source)
        .and_then(Sensor::fresh_value)
        .map(|v| v as f32);
    // Missing and stale readings request full speed, exactly like the daemon.
    let duty = short(state.curve.duty(value, 0));
    let text = match value {
        Some(v) => format!("{v:.1} °C → {duty} %"),
        None => format!("{} → {duty} %", t("monitoring.unavailable")),
    };
    (value, text)
}

pub fn show(ctx: &Ctx, state: &mut State) {
    let ui = ctx.ui();
    let g = ui.global::<Cooling>();
    let curves = saved(&ctx.slice("curves"));
    // Follow changes made elsewhere as long as nothing was edited here.
    if let (Some(name), None) = (&state.name, &state.saving) {
        match curves.iter().find(|(n, _)| n == name) {
            Some((_, curve)) if state.curve == state.base && *curve != state.base => {
                state.curve = curve.clone();
                state.base = curve.clone();
            }
            Some((_, curve)) if state.curve == *curve => state.base = curve.clone(),
            Some(_) => {}
            // Deleted elsewhere: keep the edits as a new curve.
            None if ctx.slice("curves").is_object() => {
                state.new_name = state.name.take().unwrap_or_default();
            }
            None => {}
        }
    }
    let curve = &state.curve;
    if state.selected.is_some_and(|i| i >= curve.points.len()) {
        state.selected = None;
    }
    let points = curve
        .points
        .iter()
        .map(|p| CurvePointRow {
            temperature: p.temperature_c,
            duty: p.duty_percent,
            label: format!(
                "{} °C · {} %",
                short(p.temperature_c),
                short(p.duty_percent)
            )
            .into(),
        })
        .collect();
    set_model(&g.get_points(), points, |m| g.set_points(m));
    state.revision = state.revision.wrapping_add(1);
    g.set_revision(state.revision);
    g.set_t_min(t_min(curve));
    g.set_selected(state.selected.map_or(-1, |i| i as i32));
    g.set_focus_tick(state.focus_tick);
    let last = curve.points.last().map_or(40.0, |p| p.temperature_c);
    g.set_critical_floor(last.ceil().max(40.0));
    g.set_minimum(curve.minimum_percent);
    g.set_critical(curve.critical_c);
    g.set_hysteresis(curve.hysteresis_c);
    g.set_rise(curve.max_rise_percent_per_s.unwrap_or(0.0));
    g.set_fall(curve.max_fall_percent_per_s.unwrap_or(0.0));
    let picked = state.selected.and_then(|i| curve.points.get(i));
    g.set_point_temperature(
        picked
            .map_or(String::new(), |p| short(p.temperature_c))
            .into(),
    );
    g.set_point_duty(
        picked
            .map_or(String::new(), |p| short(p.duty_percent))
            .into(),
    );
    g.set_can_remove(picked.is_some() && curve.points.len() > 2);
    g.set_can_add(curve.points.len() < MAX_CURVE_POINTS);

    let unnamed = state.name.is_none();
    let problem = curve.validate().err().map(|e| explain(&e)).or_else(|| {
        unnamed
            .then(|| name_problem(&state.new_name, &curves))
            .flatten()
    });
    let changed = state.curve != state.base;
    g.set_unnamed(unnamed);
    g.set_unsaved(changed);
    g.set_name(state.new_name.clone().into());
    g.set_title(
        match (&state.name, state.new_name.trim()) {
            (Some(name), _) => name.clone(),
            (None, "") => t("cooling.curvesSection.untitledCurve"),
            (None, name) => name.to_owned(),
        }
        .into(),
    );
    g.set_can_save(
        connected(ctx)
            && ctx.slice("curves").is_object()
            && problem.is_none()
            && if unnamed {
                valid_name(&state.new_name)
            } else {
                changed
            },
    );
    g.set_problem(problem.unwrap_or_default().into());
    let rows = curves
        .iter()
        .map(|(name, curve)| SavedCurve {
            name: name.as_str().into(),
            detail: format!(
                "{}–{} % · {} °C",
                short(curve.points.first().map_or(0.0, |p| p.duty_percent)),
                short(curve.points.last().map_or(0.0, |p| p.duty_percent)),
                short(curve.critical_c)
            )
            .into(),
            active: state.name.as_ref() == Some(name),
        })
        .collect();
    set_model(&g.get_saved(), rows, |m| g.set_saved(m));

    let temperatures: Vec<_> = state
        .sensors
        .iter()
        .filter(|s| s.is_temperature())
        .collect();
    let mut names = vec![t("cooling.curvesSection.previewTemperature").into()];
    names.extend(temperatures.iter().map(|s| {
        slint::SharedString::from(if s.device.is_empty() {
            s.name.clone()
        } else {
            format!("{} · {}", s.name, s.device)
        })
    }));
    if !state.source.is_empty() && !temperatures.iter().any(|s| s.key() == state.source) {
        state.source.clear();
    }
    let source = temperatures.iter().position(|s| s.key() == state.source);
    set_model(&g.get_sources(), names, |m| g.set_sources(m));
    g.set_source(source.map_or(0, |i| i as i32 + 1));
    let (temperature, text) = marker(state, &state.sensors);
    g.set_simulated(state.simulated);
    g.set_marker_known(temperature.is_some());
    g.set_marker_temperature(temperature.unwrap_or_default());
    g.set_marker_duty(state.curve.duty(temperature, 0));
    g.set_marker_text(text.into());
}

/// Loads a saved curve, or the default one as a new curve.
pub fn open(ctx: &Ctx, state: &mut State, name: Option<String>) {
    let curves = saved(&ctx.slice("curves"));
    let found = name.and_then(|n| curves.into_iter().find(|(name, _)| *name == n));
    let (name, curve) = found.map_or((None, FanCurve::default()), |(n, c)| (Some(n), c));
    state.name = name;
    state.new_name.clear();
    state.base = curve.clone();
    state.curve = curve;
    state.selected = None;
    state.drag = None;
}

fn save(ctx: &Ctx, shared: &Shared) {
    let (name, curve) = {
        let s = shared.borrow();
        let name = s
            .name
            .clone()
            .unwrap_or_else(|| s.new_name.trim().to_owned());
        (name, s.curve.clone())
    };
    if !valid_name(&name) || curve.validate().is_err() {
        return;
    }
    let shared = shared.clone();
    ctx.call(
        "cooling.curves.save",
        json!({ "name": name, "curve": curve }),
        move |ctx, reply| match reply {
            Ok(_) => {
                ctx.toast(&tf(
                    "cooling.curvesSection.curveValueSaved",
                    &[("p0", &name)],
                ));
                let mut s = shared.borrow_mut();
                // Show it as saved now, not only after the next poll.
                if s.curve == curve {
                    s.base = curve;
                    s.saving = Some(name);
                }
            }
            Err(error) => ctx.fail(&error),
        },
    );
}

pub fn init(ctx: &Ctx, shared: &Shared) {
    let ui = ctx.ui();
    let g = ui.global::<Cooling>();
    let s = shared.clone();
    g.on_curve_line(move |w, h, _| {
        let s = s.borrow();
        let t_min = t_min(&s.curve);
        path(&s.curve, Plot { t_min, w, h }, false).into()
    });
    let s = shared.clone();
    g.on_curve_area(move |w, h, _| {
        let s = s.borrow();
        let t_min = t_min(&s.curve);
        path(&s.curve, Plot { t_min, w, h }, true).into()
    });

    // Every edit: change the draft, then show it.
    let edit = |change: Box<dyn Fn(&mut State)>| {
        let (c, s) = (ctx.clone(), shared.clone());
        move || {
            let mut s = s.borrow_mut();
            change(&mut s);
            show(&c, &mut s);
        }
    };
    let pointer = |change: fn(&mut State, Plot, f32, f32)| {
        let (c, s) = (ctx.clone(), shared.clone());
        move |x, y, w, h| {
            let mut s = s.borrow_mut();
            let t_min = s.drag_t_min.unwrap_or_else(|| t_min(&s.curve));
            change(&mut s, Plot { t_min, w, h }, x, y);
            show(&c, &mut s);
        }
    };
    g.on_pointer_down(pointer(|s, plot, x, y| {
        s.drag = plot.pick(&s.curve, x, y);
        s.selected = s.drag;
        s.drag_t_min = Some(plot.t_min);
        s.focus_tick += 1;
    }));
    g.on_pointer_move(pointer(|s, plot, x, y| {
        if let Some(index) = s.drag {
            let (temperature, duty) = plot.at(x, y);
            s.curve.clamp_moved_point(index, temperature, duty);
        }
    }));
    g.on_add_at(pointer(|s, plot, x, y| {
        if plot.pick(&s.curve, x, y).is_none() {
            let (temperature, duty) = plot.at(x, y);
            if let Some(index) = insert(&mut s.curve, temperature, duty) {
                s.selected = Some(index);
                s.focus_tick += 1;
            }
        }
        s.drag = None;
    }));
    g.on_remove_at(pointer(|s, plot, x, y| {
        if let Some(index) = plot.pick(&s.curve, x, y) {
            if remove(&mut s.curve, index) {
                s.selected = None;
            }
        }
        s.drag = None;
    }));
    g.on_pointer_up(edit(Box::new(|s| {
        s.drag = None;
        s.drag_t_min = None;
    })));
    g.on_add_point(edit(Box::new(|s| {
        if let Some((temperature, duty)) = widest_gap(&s.curve) {
            if let Some(index) = insert(&mut s.curve, temperature.round(), duty.round()) {
                s.selected = Some(index);
            }
        }
    })));
    g.on_remove_point(edit(Box::new(|s| {
        if s.selected.is_some_and(|i| remove(&mut s.curve, i)) {
            s.selected = None;
        }
    })));
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_select_point(move |index| {
        let mut s = s.borrow_mut();
        s.selected = usize::try_from(index).ok();
        show(&c, &mut s);
    });
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_nudge(move |index, dt, dd| {
        let mut s = s.borrow_mut();
        let index = index as usize;
        s.selected = Some(index);
        if let Some(p) = s.curve.points.get(index).cloned() {
            s.curve
                .clamp_moved_point(index, p.temperature_c + dt, p.duty_percent + dd);
        }
        show(&c, &mut s);
    });
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_set_point(move |temperature, duty| {
        let mut s = s.borrow_mut();
        let point = s
            .selected
            .and_then(|i| Some((i, s.curve.points.get(i)?.clone())));
        if let Some((index, p)) = point {
            s.curve.clamp_moved_point(
                index,
                parse_number(&temperature).unwrap_or(p.temperature_c),
                parse_number(&duty).unwrap_or(p.duty_percent),
            );
        }
        show(&c, &mut s);
    });
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_set_limit(move |key, v| {
        let mut s = s.borrow_mut();
        let curve = &mut s.curve;
        let rate = (v >= 1.0).then_some(v.min(100.0));
        match key.as_str() {
            "minimum" => set_minimum(curve, v),
            "critical" => {
                let last = curve.points.last().map_or(40.0, |p| p.temperature_c);
                curve.critical_c = v.clamp(last.max(40.0), T_MAX);
            }
            "hysteresis" => curve.hysteresis_c = v.clamp(0.0, 10.0),
            "rise" => curve.max_rise_percent_per_s = rate,
            _ => curve.max_fall_percent_per_s = rate,
        }
        show(&c, &mut s);
    });
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_set_source(move |index| {
        let mut s = s.borrow_mut();
        s.source = s
            .sensors
            .iter()
            .filter(|x| x.is_temperature())
            .nth((index - 1).max(0) as usize)
            .filter(|_| index > 0)
            .map(Sensor::key)
            .unwrap_or_default();
        show(&c, &mut s);
    });
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_set_simulated(move |v| {
        let mut s = s.borrow_mut();
        s.simulated = v;
        show(&c, &mut s);
    });
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_set_name(move |name| {
        let mut s = s.borrow_mut();
        s.new_name = name.into();
        show(&c, &mut s);
    });
    let switch = |ctx: &Ctx, shared: &Shared, name: Option<String>| {
        let mut s = shared.borrow_mut();
        if s.curve != s.base {
            // Never drop edits without asking.
            ask(
                ctx,
                &mut s,
                Ask::Open(name),
                t("cooling.channelBindings.discardEdits"),
                t("cooling.curve.discard"),
                t("cooling.channelBindings.discardEdits"),
            );
        } else {
            open(ctx, &mut s, name);
            show(ctx, &mut s);
        }
    };
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_open_curve(move |name| switch(&c, &s, Some(name.into())));
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_new_curve(move || switch(&c, &s, None));
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_save_curve(move || save(&c, &s));
    let (c, s) = (ctx.clone(), shared.clone());
    g.on_delete_curve(move || {
        let mut s = s.borrow_mut();
        if let Some(name) = s.name.clone() {
            let title = tf("cooling.curvesSection.deleteValue", &[("p0", &name)]);
            ask(
                &c,
                &mut s,
                Ask::DeleteCurve(name),
                t("common.deleteConfirm"),
                title.clone(),
                title,
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLOT: Plot = Plot {
        t_min: 0.0,
        w: 1100.0,
        h: 200.0,
    };

    #[test]
    fn points_are_picked_near_the_pointer_and_moved_inside_the_limits() {
        let mut curve = FanCurve::default();
        assert_eq!(PLOT.pick(&curve, 255.0, 135.0), Some(0));
        assert_eq!(PLOT.pick(&curve, 380.0, 20.0), None);
        let (t, d) = PLOT.at(2000.0, -50.0);
        assert_eq!((t, d), (110.0, 100.0));
        curve.clamp_moved_point(2, t, d);
        assert_eq!(curve.points[2].temperature_c, curve.critical_c);
        curve.validate().unwrap();
    }

    #[test]
    fn inserting_and_removing_never_breaks_a_curve() {
        let mut curve = FanCurve::default();
        curve.clamp_moved_point(2, 200.0, 100.0);
        assert_eq!(insert(&mut curve, 100.0, 100.0), None, "no room there");
        assert_eq!(curve.points.len(), 3);
        for _ in 0..200 {
            if let Some((t, d)) = widest_gap(&curve) {
                insert(&mut curve, t.round(), d.round());
            }
            curve.validate().unwrap();
        }
        while remove(&mut curve, 0) {
            curve.validate().unwrap();
        }
        assert_eq!(curve.points.len(), 2);
    }

    #[test]
    fn raising_the_minimum_lifts_the_points() {
        let mut curve = FanCurve::default();
        set_minimum(&mut curve, 60.0);
        curve.validate().unwrap();
        assert_eq!(curve.points[0].duty_percent, 60.0);
    }

    #[test]
    fn the_line_jumps_to_full_speed_at_the_emergency_temperature() {
        let line = path(&FanCurve::default(), PLOT, false);
        assert!(line.starts_with("M0.0 140.0 L250.0 140.0 "), "{line}");
        assert!(line.ends_with("L850.0 0.0 L1100.0 0.0 "), "{line}");
        assert!(path(&FanCurve::default(), PLOT, true).ends_with('Z'));
    }

    #[test]
    fn numbers_accept_a_comma_and_a_unit() {
        assert_eq!(parse_number(" 45,5 °C"), Some(45.5));
        assert_eq!(parse_number("−5"), Some(-5.0));
        assert_eq!(parse_number("50%"), Some(50.0));
        assert_eq!(parse_number("warm"), None);
        assert_eq!(parse_number("NaN"), None);
    }

    #[test]
    fn names_must_be_new_and_errors_are_translated() {
        let existing = vec![("Quiet".to_owned(), FanCurve::default())];
        assert!(name_problem(" Quiet ", &existing).is_some());
        assert!(name_problem("Loud", &existing).is_none());
        assert!(!valid_name("  ") && !valid_name("a\nb") && valid_name("Leise"));
        let error = explain("curve_1: constant must be 0..100 percent");
        assert!(
            error.starts_with("curve_1: ") && !error.contains("constant"),
            "{error}"
        );
        assert_eq!(explain("something else"), "something else");
    }

    #[test]
    fn a_missing_live_reading_shows_full_speed() {
        let mut state = State {
            source: "a\nt".into(),
            ..State::default()
        };
        let (value, text) = marker(&state, &[]);
        assert_eq!(value, None);
        assert!(text.contains("100 %"), "{text}");
        state.source.clear();
        assert_eq!(marker(&state, &[]).0, Some(state.simulated));
    }
}
