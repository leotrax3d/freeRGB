//! freeRGB Setup: self-written installer and uninstaller in the app's design.
//!
//! Usage:
//!   freergb-setup                         install (payload must be attached)
//!   freergb-setup --uninstall             uninstall (used by the installed copy)
//!   freergb-setup --pack <dir> <out>      attach `<dir>` as payload, write `<out>`
//!   freergb-setup --silent [--dir <path>] install without window

#![cfg_attr(windows, windows_subsystem = "windows")]

mod payload;
mod platform;
mod theme;

use eframe::egui;
use platform::Options;
use std::path::PathBuf;
use std::sync::mpsc;

const LICENSE: &str = concat!(
    include_str!("../../../packaging/windows/disclaimer-de.txt"),
    "\n\n────────────────────────────────────────\n\n",
    include_str!("../../../LICENSE-MIT")
);

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg_after = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };

    if args.first().map(String::as_str) == Some("--pack") {
        let (Some(dir), Some(out)) = (args.get(1), args.get(2)) else {
            eprintln!("Aufruf: freergb-setup --pack <ordner> <ausgabe>");
            std::process::exit(2);
        };
        let stub = std::env::current_exe().expect("eigener Pfad");
        match payload::pack(&stub, dir.as_ref(), out.as_ref()) {
            Ok(n) => println!("{n} Dateien gepackt -> {out}"),
            Err(e) => {
                eprintln!("Fehler: {e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }

    let uninstall = args.iter().any(|a| a == "--uninstall");

    #[cfg(windows)]
    if !platform::is_elevated() {
        if platform::relaunch_elevated() {
            return Ok(());
        }
    }

    if args.iter().any(|a| a == "--silent") {
        let report = |_: f32, msg: String| println!("{msg}");
        let result = if uninstall {
            platform::installed_dir()
                .ok_or_else(|| std::io::Error::other("keine Installation gefunden"))
                .and_then(|d| platform::uninstall(&d, &report))
        } else {
            let opts = Options {
                dir: arg_after("--dir")
                    .map(PathBuf::from)
                    .unwrap_or_else(platform::default_dir),
                start_menu: true,
                desktop: false,
                autostart: true,
                launch: false,
            };
            platform::install(&opts, &report)
        };
        if let Err(e) = result {
            eprintln!("Fehler: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }

    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icons/freergb-64.png"))
            .ok();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(if uninstall {
            "freeRGB deinstallieren"
        } else {
            "freeRGB Setup"
        })
        .with_inner_size([640.0, 440.0])
        .with_resizable(false);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    eframe::run_native(
        "freeRGB Setup",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(Setup::new(uninstall)))
        }),
    )
}

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Welcome,
    License,
    Options,
    Working,
    Finished,
    Failed,
}

enum Msg {
    Progress(f32, String),
    Done(Result<(), String>),
}

struct Setup {
    uninstall: bool,
    page: Page,
    accepted: bool,
    opts: Options,
    dir_text: String,
    progress: f32,
    status: String,
    log: Vec<String>,
    error: String,
    rx: Option<mpsc::Receiver<Msg>>,
    has_payload: bool,
}

impl Setup {
    fn new(uninstall: bool) -> Self {
        let dir = if uninstall {
            platform::installed_dir().unwrap_or_else(platform::default_dir)
        } else {
            platform::default_dir()
        };
        let has_payload = std::env::current_exe()
            .ok()
            .and_then(|e| payload::read_index(&e).ok().flatten())
            .is_some();
        Self {
            uninstall,
            page: Page::Welcome,
            accepted: false,
            dir_text: dir.display().to_string(),
            opts: Options {
                dir,
                start_menu: true,
                desktop: true,
                autostart: true,
                launch: true,
            },
            progress: 0.0,
            status: String::new(),
            log: Vec::new(),
            error: String::new(),
            rx: None,
            has_payload,
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.opts.dir = PathBuf::from(self.dir_text.trim());
        let (tx, rx) = mpsc::channel();
        let opts = self.opts.clone();
        let uninstall = self.uninstall;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let report = |p: f32, m: String| {
                let _ = tx.send(Msg::Progress(p, m));
                ctx.request_repaint();
            };
            let result = if uninstall {
                platform::uninstall(&opts.dir, &report)
            } else {
                platform::install(&opts, &report)
            };
            let _ = tx.send(Msg::Done(result.map_err(|e| e.to_string())));
            ctx.request_repaint();
        });
        self.rx = Some(rx);
        self.page = Page::Working;
    }

    fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        while let Ok(msg) = rx.try_recv() {
            match msg {
                Msg::Progress(p, m) => {
                    self.progress = p;
                    self.status = m.clone();
                    self.log.push(m);
                }
                Msg::Done(Ok(())) => self.page = Page::Finished,
                Msg::Done(Err(e)) => {
                    self.error = e;
                    self.page = Page::Failed;
                }
            }
        }
    }

    fn steps(&self) -> &'static [(&'static str, Page)] {
        if self.uninstall {
            &[
                ("Start", Page::Welcome),
                ("Entfernen", Page::Working),
                ("Fertig", Page::Finished),
            ]
        } else {
            &[
                ("Willkommen", Page::Welcome),
                ("Lizenz", Page::License),
                ("Optionen", Page::Options),
                ("Installation", Page::Working),
                ("Fertig", Page::Finished),
            ]
        }
    }
}

impl eframe::App for Setup {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();

        // Left rail: logo + step list, like the app's navigation sidebar.
        egui::SidePanel::left("steps")
            .exact_width(170.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(ctx.style().visuals.extreme_bg_color)
                    .inner_margin(16.0_f32),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
                    ui.painter().circle_stroke(
                        rect.center(),
                        9.0_f32,
                        egui::Stroke::new(3.0_f32, theme::ACCENT),
                    );
                    ui.label(egui::RichText::new("freeRGB").size(20.0).strong());
                });
                ui.label(
                    egui::RichText::new(format!("Version {}", platform::VERSION))
                        .small()
                        .weak(),
                );
                ui.add_space(22.0);
                let current = if self.page == Page::Failed {
                    Page::Working
                } else {
                    self.page
                };
                let idx = self
                    .steps()
                    .iter()
                    .position(|(_, p)| *p == current)
                    .unwrap_or(0);
                for (i, (name, _)) in self.steps().iter().enumerate() {
                    let (dot, color) = if i < idx {
                        ("✓", theme::GOOD)
                    } else if i == idx {
                        ("●", theme::ACCENT)
                    } else {
                        ("○", ui.visuals().weak_text_color())
                    };
                    ui.horizontal(|ui| {
                        ui.colored_label(color, dot);
                        let text = egui::RichText::new(*name);
                        ui.label(if i == idx {
                            text.strong().color(egui::Color32::WHITE)
                        } else {
                            text.weak()
                        });
                    });
                    ui.add_space(6.0);
                }
            });

        // Bottom button bar.
        egui::TopBottomPanel::bottom("buttons")
            .frame(
                egui::Frame::none()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(14.0_f32),
            )
            .show(ctx, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.buttons(ui, ctx)
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(24.0_f32),
            )
            .show(ctx, |ui| self.body(ui));
    }
}

fn primary(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    let button = egui::Button::new(
        egui::RichText::new(text)
            .strong()
            .color(egui::Color32::WHITE),
    )
    .fill(if enabled {
        theme::ACCENT
    } else {
        theme::ACCENT.gamma_multiply(0.35)
    })
    .min_size(egui::vec2(110.0, 32.0));
    ui.add_enabled(enabled, button).clicked()
}

fn secondary(ui: &mut egui::Ui, text: &str) -> bool {
    ui.add(egui::Button::new(text).min_size(egui::vec2(90.0, 32.0)))
        .clicked()
}

fn heading(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.label(
        egui::RichText::new(title)
            .size(22.0)
            .strong()
            .color(egui::Color32::WHITE),
    );
    ui.add_space(4.0);
    ui.label(egui::RichText::new(sub).weak());
    ui.add_space(16.0);
}

impl Setup {
    fn buttons(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let close = |ctx: &egui::Context| ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        match self.page {
            Page::Welcome => {
                let label = if self.uninstall {
                    "Deinstallieren"
                } else {
                    "Weiter"
                };
                let ok = self.uninstall || self.has_payload;
                if primary(ui, label, ok) {
                    if self.uninstall {
                        self.start(ctx);
                    } else {
                        self.page = Page::License;
                    }
                }
                if secondary(ui, "Abbrechen") {
                    close(ctx);
                }
            }
            Page::License => {
                if primary(ui, "Weiter", self.accepted) {
                    self.page = Page::Options;
                }
                if secondary(ui, "Zurück") {
                    self.page = Page::Welcome;
                }
            }
            Page::Options => {
                if primary(ui, "Installieren", !self.dir_text.trim().is_empty()) {
                    self.start(ctx);
                }
                if secondary(ui, "Zurück") {
                    self.page = Page::License;
                }
            }
            Page::Working => {
                ui.add_enabled(
                    false,
                    egui::Button::new("Bitte warten …").min_size(egui::vec2(110.0, 32.0)),
                );
            }
            Page::Finished => {
                if primary(ui, "Schließen", true) {
                    if !self.uninstall && self.opts.launch {
                        platform::launch_app(&self.opts.dir);
                    }
                    close(ctx);
                }
            }
            Page::Failed => {
                if primary(ui, "Schließen", true) {
                    close(ctx);
                }
            }
        }
    }

    fn body(&mut self, ui: &mut egui::Ui) {
        match self.page {
            Page::Welcome if self.uninstall => {
                heading(
                    ui,
                    "freeRGB deinstallieren",
                    "freeRGB wird von diesem Computer entfernt.",
                );
                ui.label(format!("Installationsordner:\n{}", self.opts.dir.display()));
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Deine Profile und Einstellungen bleiben erhalten.").weak(),
                );
            }
            Page::Welcome => {
                heading(
                    ui,
                    "Willkommen bei freeRGB",
                    "Freie RGB-Steuerung für alle deine Geräte.",
                );
                ui.label("Dieser Assistent installiert freeRGB auf deinem Computer.");
                ui.add_space(8.0);
                ui.label("Schließe vorher alle laufenden freeRGB-Fenster. Klicke auf „Weiter“, um fortzufahren.");
                if !self.has_payload {
                    ui.add_space(14.0);
                    ui.colored_label(
                        theme::BAD,
                        "Dieses Setup enthält keine Programmdateien. Es muss mit --pack erzeugt werden.",
                    );
                }
            }
            Page::License => {
                heading(
                    ui,
                    "Lizenz und Hinweise",
                    "Bitte lies die folgenden Bedingungen.",
                );
                egui::Frame::none()
                    .fill(ui.visuals().extreme_bg_color)
                    .rounding(6.0_f32)
                    .inner_margin(10.0_f32)
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(200.0)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(egui::RichText::new(LICENSE).small().monospace());
                            });
                    });
                ui.add_space(10.0);
                ui.checkbox(&mut self.accepted, "Ich akzeptiere die Bedingungen");
            }
            Page::Options => {
                heading(
                    ui,
                    "Optionen",
                    "Wo und wie soll freeRGB installiert werden?",
                );
                ui.label("Installationsordner");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.dir_text).desired_width(330.0));
                    if ui.button("Standard").clicked() {
                        self.dir_text = platform::default_dir().display().to_string();
                    }
                });
                ui.add_space(12.0);
                ui.checkbox(&mut self.opts.start_menu, "Startmenü-Eintrag anlegen");
                ui.checkbox(&mut self.opts.desktop, "Desktop-Verknüpfung anlegen");
                ui.checkbox(&mut self.opts.autostart, "freeRGB beim Anmelden starten");
                ui.checkbox(
                    &mut self.opts.launch,
                    "freeRGB nach der Installation öffnen",
                );
            }
            Page::Working => {
                let title = if self.uninstall {
                    "Wird entfernt …"
                } else {
                    "Wird installiert …"
                };
                heading(ui, title, &self.status.clone());
                ui.add(
                    egui::ProgressBar::new(self.progress)
                        .fill(theme::ACCENT)
                        .show_percentage(),
                );
                ui.add_space(10.0);
                self.log_box(ui);
            }
            Page::Finished => {
                let (title, sub) = if self.uninstall {
                    (
                        "freeRGB wurde entfernt",
                        "Danke, dass du freeRGB benutzt hast.",
                    )
                } else {
                    ("Installation abgeschlossen", "freeRGB ist bereit.")
                };
                heading(ui, title, sub);
                ui.colored_label(theme::GOOD, "✓ Alles erledigt.");
                if !self.uninstall && platform::needs_udev_hint(&self.opts) {
                    ui.add_space(10.0);
                    ui.colored_label(
                        theme::WARN,
                        "Hinweis: Für USB-Gerätezugriff ohne root das Setup einmal mit sudo starten \
                         (installiert die udev-Regeln).",
                    );
                }
            }
            Page::Failed => {
                heading(
                    ui,
                    "Das hat nicht geklappt",
                    "Die Aktion wurde abgebrochen.",
                );
                ui.colored_label(theme::BAD, &self.error);
                ui.add_space(10.0);
                self.log_box(ui);
            }
        }
    }

    fn log_box(&self, ui: &mut egui::Ui) {
        egui::Frame::none()
            .fill(ui.visuals().extreme_bg_color)
            .rounding(6.0_f32)
            .inner_margin(8.0_f32)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(170.0)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for line in &self.log {
                            ui.label(egui::RichText::new(line).small().weak());
                        }
                    });
            });
    }
}
