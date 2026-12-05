//! Self-update for the setup: before installing, look for a newer signed
//! release on GitHub. If one exists, the user can download it (SHA-256 and
//! Ed25519 verified by `freergb-update`) and start it instead of this one.

use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub enum State {
    #[default]
    Checking,
    /// No newer release, or the check failed (offline): install normally.
    Current,
    Available(freergb_update::Update),
    Downloading(String),
    /// Newer setup was started; this one should close.
    Started,
    Failed(String),
}

pub type Shared = Arc<Mutex<State>>;

fn set(state: &Shared, ctx: &eframe::egui::Context, value: State) {
    *state.lock().unwrap_or_else(|e| e.into_inner()) = value;
    ctx.request_repaint();
}

pub fn get(state: &Shared) -> State {
    state.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn spawn_check(ctx: &eframe::egui::Context) -> Shared {
    let state = Shared::default();
    if std::env::var_os("FREERGB_SETUP_NO_UPDATE").is_some() {
        *state.lock().unwrap() = State::Current;
        return state;
    }
    let (s, ctx) = (state.clone(), ctx.clone());
    std::thread::spawn(move || {
        let next = match freergb_update::check() {
            Ok(Some(update)) => State::Available(update),
            _ => State::Current,
        };
        set(&s, &ctx, next);
    });
    state
}

pub fn spawn_update(state: &Shared, ctx: &eframe::egui::Context) {
    let State::Available(update) = get(state) else {
        return;
    };
    set(state, ctx, State::Downloading(update.version.clone()));
    let (s, ctx) = (state.clone(), ctx.clone());
    std::thread::spawn(move || {
        let dir = std::env::temp_dir().join("freeRGB-setup-update");
        let result = freergb_update::download(&update, &dir)
            .and_then(|path| freergb_update::install_verified(&path, &update));
        set(
            &s,
            &ctx,
            match result {
                Ok(()) => State::Started,
                Err(e) => State::Failed(e),
            },
        );
    });
}
