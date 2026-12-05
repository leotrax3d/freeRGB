//! First-run wizard, same steps as the web app's `OnboardingWizard`:
//! welcome → safety → devices → fans → done. The safety wording is copied
//! verbatim from `apps/desktop/src/features/onboarding/safety.ts` and must
//! match the daemon's `SAFETY_TEXT_VERSION`.

use super::{i18n::t, theme, Command, Snapshot};
use eframe::egui;
use serde_json::{json, Value};
use std::sync::mpsc::Sender;

pub const SAFETY_TEXT_VERSION: u32 = 3;
const SAFETY_TITLE: &str = "Read this before freeRGB controls your fans and pumps";
const SAFETY_RISKS: [(&str, &str); 4] = [
    ("Hardware damage and overheating", "freeRGB can lower fan and pump speeds. Wrong settings, wrong header assignments, untested hardware or software faults can make components overheat and be damaged or destroyed."),
    ("Data loss", "Overheating can cause crashes, sudden shutdowns and corrupted files. Keep backups of important data."),
    ("Fire", "Overheated or failing components, power supplies or batteries can catch fire."),
    ("Serious injury and, in extreme cases, death", "A fire, burns from hot components or electrical faults can seriously injure people and, in extreme cases, be fatal."),
];
const SAFETY_TERMS: [&str; 8] = [
    "freeRGB is free, experimental open-source software provided by a private individual, without warranty. Motherboard fan control is new and has not been confirmed on real hardware for most boards.",
    "Normal settings request at least 40 % fan speed (or a higher backend minimum) and 100 % for pumps. \"Unrestricted\" settings can bypass these limits, including pump protection.",
    "In supported curve modes, a missing, stale or critical temperature requests 100 %. In fixed-speed (Manual) mode on Linux hwmon and GPU, a missing, invalid, stale or critical temperature, or a controller loop gap, requests 100 % - only when the controller runs again. GPU fixed-speed mode currently has no temperature source and therefore requests 100 %.",
    "On Linux hwmon and GPU, release, pause, normal shutdown and write faults attempt to return control to firmware or driver automatic mode. After a crash, recovery is attempted only when freeRGB next starts. Failed returns stay recorded and block reuse of the affected channels.",
    "On Windows motherboards, lower-tier channels attempt a return to firmware on a fault. Verified-tier channels instead request 100 % and stay reserved until the fault is explicitly resolved.",
    "A request is not proof: freeRGB cannot confirm the actual fan speed or cooling. No recovery is promised while freeRGB stays stopped, after an operating system, driver or power failure, or when drivers, firmware or hardware ignore commands. These measures may reduce risk; they cannot exclude it.",
    "You use fan and pump control at your own risk. Watch temperatures after every change and do not leave the system unattended while testing.",
    "freeRGB is provided free of charge by a private individual. To the extent permitted by law, liability is limited to intent and gross negligence and to fraudulently concealed defects. Liability for injury to life, body or health, for intent or gross negligence, and under mandatory product liability law is not limited.",
];
const SAFETY_CONFIRMATIONS: [&str; 2] = [
    "I have read and understood these risks.",
    "I use freeRGB's fan and pump control at my own risk, within the limits described above.",
];

const STEPS: [&str; 5] = [
    "onboarding.step.welcome",
    "onboarding.step.safety",
    "onboarding.step.devices",
    "onboarding.step.fans",
    "onboarding.step.summary",
];

#[derive(Default)]
pub struct Onboarding {
    step: usize,
    checked: [bool; SAFETY_CONFIRMATIONS.len()],
    confirming: bool,
    /// Set once the user finished or the daemon reports completion, so the
    /// wizard does not flash again before the next poll.
    done: bool,
}

fn send(tx: &Sender<Command>, method: &'static str, params: Value) {
    let _ = tx.send(Command { method, params });
}

fn text(ui: &mut egui::Ui, s: &str, size: f32, color: egui::Color32) {
    ui.label(egui::RichText::new(s).size(size).color(color));
}

impl Onboarding {
    /// Whether the wizard should cover the window (daemon says not completed).
    pub fn wanted(&self, snapshot: &Snapshot) -> bool {
        !self.done && snapshot.control["onboarding"]["completed"] == false
    }

    /// Draws the wizard as the whole window content.
    pub fn ui(&mut self, ctx: &egui::Context, tx: &Sender<Command>, snapshot: &Snapshot) {
        let ob = &snapshot.control["onboarding"];
        let acknowledged = ob["safety_acknowledged"] == true;
        let warning = self.step == 1 && !acknowledged;
        let bg = if warning {
            egui::Color32::from_rgb(0x3a, 0x06, 0x06)
        } else {
            theme::BG
        };
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(bg)
                    .inner_margin(egui::Margin::same(32.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_max_width(720.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("freeRGB").font(theme::semibold(20.0)));
                        text(ui, &t("onboarding.setup"), 13.0, theme::TEXT_SUBTLE);
                    });
                    ui.horizontal(|ui| {
                        for (i, s) in STEPS.iter().enumerate() {
                            let c = if i == self.step {
                                theme::TEXT
                            } else if i < self.step {
                                theme::ACCENT
                            } else {
                                theme::TEXT_SUBTLE
                            };
                            text(ui, &format!("{}. {}", i + 1, t(s)), 13.0, c);
                        }
                    });
                    ui.add_space(24.0);
                    match self.step {
                        0 => self.welcome(ui),
                        1 => self.safety(ui, tx, acknowledged),
                        2 => self.devices(ui, tx, snapshot),
                        3 => self.fans(ui),
                        _ => self.summary(ui, tx, acknowledged),
                    }
                });
            });
    }

    fn title(ui: &mut egui::Ui, s: &str) {
        ui.label(
            egui::RichText::new(s)
                .font(theme::semibold(28.0))
                .color(theme::TEXT),
        );
    }

    fn welcome(&mut self, ui: &mut egui::Ui) {
        Self::title(ui, &t("onboarding.welcome.title"));
        text(ui, &t("onboarding.welcome.text"), 14.0, theme::TEXT_MUTED);
        ui.add_space(12.0);
        for (title, body) in [
            (
                "onboarding.welcome.safetyTitle",
                "onboarding.welcome.safetyText",
            ),
            (
                "onboarding.welcome.devicesTitle",
                "onboarding.welcome.devicesText",
            ),
            (
                "onboarding.welcome.fansTitle",
                "onboarding.welcome.fansText",
            ),
        ] {
            theme_card(ui, |ui| {
                ui.label(egui::RichText::new(t(title)).font(theme::semibold(16.0)));
                text(ui, &t(body), 13.0, theme::TEXT_MUTED);
            });
        }
        ui.add_space(12.0);
        if ui.button(t("onboarding.welcome.start")).clicked() {
            self.step = 1;
        }
    }

    fn safety(&mut self, ui: &mut egui::Ui, tx: &Sender<Command>, acknowledged: bool) {
        if acknowledged {
            Self::title(ui, &t("onboarding.accepted.title"));
            text(ui, &t("onboarding.accepted.text"), 14.0, theme::TEXT_MUTED);
            if ui.button(t("onboarding.continue")).clicked() {
                self.step = 2;
            }
            return;
        }
        text(ui, &t("onboarding.safety.intro"), 13.0, theme::TEXT);
        text(
            ui,
            &t("onboarding.safety.langNote"),
            12.0,
            theme::TEXT_MUTED,
        );
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(SAFETY_TITLE)
                .font(theme::semibold(16.0))
                .color(theme::BAD),
        );
        for (title, d) in SAFETY_RISKS {
            ui.label(egui::RichText::new(title).strong().color(theme::TEXT));
            text(ui, d, 13.0, theme::TEXT_MUTED);
        }
        ui.add_space(8.0);
        for term in SAFETY_TERMS {
            text(ui, term, 13.0, theme::TEXT_MUTED);
        }
        ui.add_space(8.0);
        for (i, c) in SAFETY_CONFIRMATIONS.iter().enumerate() {
            ui.checkbox(&mut self.checked[i], *c);
        }
        ui.add_space(8.0);
        if self.confirming {
            ui.label(egui::RichText::new(t("onboarding.safety.sure")).strong());
            text(
                ui,
                &t("onboarding.safety.sureText"),
                13.0,
                theme::TEXT_MUTED,
            );
            ui.horizontal(|ui| {
                if ui.button(t("onboarding.safety.back")).clicked() {
                    self.confirming = false;
                }
                if ui.add(danger(&t("onboarding.safety.yes"))).clicked() {
                    send(
                        tx,
                        "safety.acknowledge",
                        json!({"version": SAFETY_TEXT_VERSION, "accepted": true}),
                    );
                    self.confirming = false;
                    self.step = 2;
                }
            });
        } else {
            text(ui, &t("onboarding.safety.without"), 12.0, theme::TEXT_MUTED);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        self.checked.iter().all(|c| *c),
                        danger(&t("onboarding.safety.accept")),
                    )
                    .clicked()
                {
                    self.confirming = true;
                }
                if ui.button(t("onboarding.skipSafety")).clicked() {
                    self.step = 2;
                }
            });
        }
    }

    fn devices(&mut self, ui: &mut egui::Ui, tx: &Sender<Command>, snapshot: &Snapshot) {
        Self::title(ui, &t("onboarding.welcome.devicesTitle"));
        text(
            ui,
            &t("onboarding.welcome.devicesText"),
            14.0,
            theme::TEXT_MUTED,
        );
        ui.add_space(8.0);
        if snapshot.devices.is_empty() {
            text(
                ui,
                "No devices found yet. You can add hardware later; freeRGB keeps looking.",
                13.0,
                theme::TEXT_SUBTLE,
            );
        }
        for d in &snapshot.devices {
            theme_card(ui, |ui| {
                ui.label(
                    egui::RichText::new(d["name"].as_str().unwrap_or("Device"))
                        .font(theme::semibold(14.0)),
                );
                text(
                    ui,
                    d["id"].as_str().unwrap_or_default(),
                    12.0,
                    theme::TEXT_SUBTLE,
                );
            });
        }
        ui.add_space(8.0);
        if ui.button(t("onboarding.continue")).clicked() {
            send(tx, "modules.setup.complete", Value::Null);
            self.step = 3;
        }
    }

    fn fans(&mut self, ui: &mut egui::Ui) {
        Self::title(ui, &t("onboarding.fans.title"));
        text(ui, "Identify each motherboard fan header and mark pumps under Cooling → Channel bindings once setup is done. Until then freeRGB leaves your fans alone.", 14.0, theme::TEXT_MUTED);
        ui.add_space(8.0);
        if ui.button(t("onboarding.continue")).clicked() {
            self.step = 4;
        }
    }

    fn summary(&mut self, ui: &mut egui::Ui, tx: &Sender<Command>, acknowledged: bool) {
        Self::title(ui, &t("onboarding.summary.title"));
        text(
            ui,
            &if acknowledged {
                t("onboarding.summary.serviceText")
            } else {
                t("onboarding.summary.safetyText")
            },
            14.0,
            theme::TEXT_MUTED,
        );
        ui.add_space(8.0);
        if ui.button(t("onboarding.summary.open")).clicked() {
            send(tx, "onboarding.complete", Value::Null);
            self.done = true;
        }
    }
}

fn danger(label: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(theme::BAD))
        .fill(theme::BAD.gamma_multiply(0.15))
}

fn theme_card(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(theme::SURFACE)
        .stroke(egui::Stroke::new(1.0_f32, theme::BORDER))
        .rounding(egui::Rounding::same(theme::RADIUS_CARD))
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui);
        });
    ui.add_space(6.0);
}
