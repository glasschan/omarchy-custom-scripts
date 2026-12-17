//! The graphical front-end.
//!
//! One window: the modules on the left, the selected module's options and
//! status in the middle, and the output of the last run at the bottom. The
//! setup steps run on a worker thread, so the window never freezes while a
//! package downloads or Rime rebuilds.
//!
//! The window is built out of a few pieces that are used everywhere: a card
//! for a block of content, a filled button for the action that matters, and
//! a navigation row that shows the state of a module at a glance. They all
//! take their colours from the desktop palette, so the window looks like
//! part of Omarchy instead of a foreign tool.

mod fonts;
mod theme;

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;

use ocs_core::fonts as core_fonts;
use ocs_core::input as core_input;
use ocs_core::log;
use ocs_core::modules;
use ocs_core::pkg::Privilege;
use ocs_core::runner::{self, Action};
use ocs_core::status::{self, State, StatusItem};

/// Marker the worker thread sends when it is done.
const DONE: &str = "__ocs_done__";

/// The font choices offered in the window.
///
/// The first two name a family that ships with the toolkit. The third one is
/// a free-text family: the reader types the name of a font that is already
/// installed, which is what the bash prompt offered as "其他".
const FONT_CHOICES: [&str; 3] = [
    "MiSans VF",
    "OPPO Sans 4.0",
    "自訂…（自己輸入 family 名稱）",
];

/// The index of the free-text choice in FONT_CHOICES.
const CUSTOM_FONT_CHOICE: usize = 2;

/// The modules that have options of their own.
const MODULES_WITH_OPTIONS: [&str; 4] = ["fonts", "input", "macos-input", "keybindings"];

/// A titled block of content, on a slightly lighter panel.
fn card(theme: &theme::Theme, ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(theme.card_background())
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(14, 10))
        .stroke(egui::Stroke::new(1.0, theme.darker_background))
        .show(ui, |ui| {
            // Every card is the same width, so the column of them reads as
            // one column.
            ui.set_min_width(ui.available_width());
            ui.label(
                egui::RichText::new(title)
                    .strong()
                    .color(theme.foreground)
                    .size(14.0),
            );
            ui.add_space(6.0);
            body(ui);
        });
}

/// The button that does the thing the window is for.
fn primary_button(theme: &theme::Theme, ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    let button = egui::Button::new(
        egui::RichText::new(text)
            .strong()
            .color(theme.darker_background),
    )
    .fill(theme.accent)
    .corner_radius(8.0)
    .min_size(egui::vec2(0.0, 30.0));

    ui.add_enabled(enabled, button).clicked()
}

struct OcsApp {
    selected: usize,
    font_choice: usize,
    font_size: u32,
    custom_font: String,
    fonts_only: bool,
    force: bool,
    input_options: core_input::Options,
    statuses: HashMap<&'static str, Vec<StatusItem>>,
    log_lines: Vec<String>,
    tx: Sender<String>,
    rx: Receiver<String>,
    busy: bool,
    theme: theme::Theme,
    theme_mtime: Option<SystemTime>,
    last_theme_poll: Instant,
}

impl OcsApp {
    fn new() -> Self {
        let (tx, rx) = channel();
        log::set_sink(tx.clone());

        let mut app = OcsApp {
            selected: 0,
            font_choice: 0,
            font_size: 10,
            custom_font: String::new(),
            fonts_only: false,
            force: false,
            input_options: core_input::Options::default(),
            statuses: HashMap::new(),
            log_lines: Vec::new(),
            tx,
            rx,
            busy: false,
            theme: theme::load(),
            theme_mtime: theme::theme_mtime(),
            last_theme_poll: Instant::now(),
        };
        app.refresh_status();
        app
    }

    /// The font options the window describes.
    fn build_font_options(&self) -> core_fonts::Options {
        // The core treats env_font_name and env_font_size as "the caller has
        // already decided, do not prompt and do not fall back". The window
        // has decided, so the choices travel that way: otherwise the core
        // would replace the size with its default and the slider would do
        // nothing.
        let mut options = core_fonts::Options {
            font_size: self.font_size.to_string(),
            env_font_name: None,
            env_font_size: Some(self.font_size.to_string()),
            ..Default::default()
        };

        if self.fonts_only {
            options.fonts = vec!["misans".to_string(), "opposans".to_string()];
            options.fonts_specified = true;
            options.gui_font = "none".to_string();
            options.font_name = String::new();
        } else if self.font_choice == CUSTOM_FONT_CHOICE {
            // A family the reader typed in. An empty field means the
            // default family, the same way the bash prompt did.
            let typed = self.custom_font.trim();
            let family = if typed.is_empty() {
                core_fonts::DEFAULT_FONT_NAME.to_string()
            } else {
                typed.to_string()
            };
            options.font_name = family.clone();
            options.env_font_name = Some(family);
        } else if self.font_choice == 1 {
            options.font_name = core_fonts::FONT_FAMILY_OPPOSANS.to_string();
            options.gui_font = "opposans".to_string();
        } else {
            options.font_name = core_fonts::FONT_FAMILY_MISANS.to_string();
            options.gui_font = "misans".to_string();
        }
        options
    }

    /// Recompute the status of every module.
    fn refresh_status(&mut self) {
        let font_options = self.build_font_options();
        let input_options = self.input_options.clone();
        for module in modules::MODULES {
            let report = status::module_status(module, &font_options, &input_options);
            self.statuses.insert(module.id, report.items);
        }
    }

    /// Pick up the messages the worker thread produced.
    fn drain_log(&mut self) {
        let mut finished = false;
        while let Ok(line) = self.rx.try_recv() {
            if line == DONE {
                finished = true;
                continue;
            }
            self.log_lines.push(line);
        }
        if self.log_lines.len() > 2000 {
            self.log_lines.drain(0..1000);
        }
        if finished {
            self.busy = false;
            self.refresh_status();
        }
    }

    /// Notice a theme switch without reading the disk every frame.
    fn poll_theme(&mut self, ctx: &egui::Context) {
        if self.last_theme_poll.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.last_theme_poll = Instant::now();

        let mtime = theme::theme_mtime();
        if mtime != self.theme_mtime {
            self.theme_mtime = mtime;
            self.theme = theme::load();
            ctx.request_repaint();
        }
    }

    /// Run an action on a worker thread.
    fn start(&mut self, action: Action, module_id: &'static str, all: bool) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.log_lines.clear();

        let tx = self.tx.clone();
        let font_options = self.build_font_options();
        let input_options = self.input_options.clone();
        let force = self.force;

        std::thread::spawn(move || {
            let mut font_options = font_options;
            if all {
                runner::install_all(&mut font_options, &input_options, Privilege::Desktop);
            } else if let Err(message) = runner::run(
                module_id,
                action,
                &mut font_options,
                &input_options,
                force,
                Privilege::Desktop,
            ) {
                log::error(&message.to_string());
            }
            let _ = tx.send(DONE.to_string());
        });
    }

    fn status_of(&self, id: &str) -> Vec<StatusItem> {
        self.statuses.get(id).cloned().unwrap_or_default()
    }

    /// The colour and the mark of a module's state.
    fn module_state(&self, id: &str) -> (egui::Color32, &'static str) {
        let items = self.status_of(id);
        if items.iter().any(|item| item.state == State::Fail) {
            (self.theme.red, "✗")
        } else if items.iter().any(|item| item.state == State::Warn) {
            (self.theme.yellow, "!")
        } else if items.is_empty() {
            (self.theme.muted, "·")
        } else {
            (self.theme.green, "✓")
        }
    }
}

impl eframe::App for OcsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.drain_log();
        self.poll_theme(&ctx);
        // egui only repaints when something changes, so the palette is put in
        // place on every frame rather than only when it changes.
        theme::apply(&self.theme, &ctx);

        // A copy, so the closures below can borrow the parts of the app they
        // need without fighting over the whole thing.
        let theme = self.theme.clone();
        let module = modules::MODULES[self.selected];

        // Header.
        egui::Panel::top("header").exact_size(66.0).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("Omarchy 自訂設定")
                            .size(22.0)
                            .strong()
                            .color(theme.foreground),
                    );
                    let device = match ocs_core::discovery::current_device() {
                        modules::Device::Laptop => "laptop",
                        modules::Device::Desktop => "desktop",
                        modules::Device::Both => "both",
                    };
                    ui.label(
                        egui::RichText::new(format!(
                            "{} 個模組 · {device}",
                            modules::MODULES.len()
                        ))
                        .small()
                        .color(theme.muted),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.busy {
                        ui.label(egui::RichText::new("執行中…").color(theme.yellow));
                    } else if primary_button(&theme, ui, "安裝所有設定", true) {
                        self.start(Action::Install, module.id, true);
                    }
                });
            });
        });

        // The module list: the state of every module, what it does, and the
        // way into it.
        egui::Panel::left("modules")
            .exact_size(264.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for category in modules::categories_in_order() {
                        let group: Vec<usize> = modules::MODULES
                            .iter()
                            .enumerate()
                            .filter(|(_, spec)| spec.category == category)
                            .map(|(index, _)| index)
                            .collect();
                        if group.is_empty() {
                            continue;
                        }

                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(category)
                                .small()
                                .strong()
                                .color(theme.muted),
                        );

                        for index in group {
                            let spec = modules::MODULES[index];
                            let (color, _mark) = self.module_state(spec.id);
                            let selected = self.selected == index;

                            let inner = egui::Frame::new()
                                .fill(if selected {
                                    theme.selection
                                } else {
                                    egui::Color32::TRANSPARENT
                                })
                                .corner_radius(8.0)
                                .inner_margin(egui::Margin::symmetric(8, 6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (dot, _) = ui.allocate_exact_size(
                                            egui::vec2(8.0, 8.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(dot.center(), 3.5, color);
                                        ui.label(egui::RichText::new(spec.title).strong().color(
                                            if selected {
                                                theme.foreground
                                            } else {
                                                theme.dark_foreground
                                            },
                                        ));
                                    });
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(spec.description)
                                                .small()
                                                .color(theme.muted),
                                        )
                                        .wrap(),
                                    );
                                });

                            // The whole row is the button, not only the title.
                            let response = ui.interact(
                                inner.response.rect,
                                ui.scope_id().with(("module", index)),
                                egui::Sense::click(),
                            );
                            if response.clicked() {
                                self.selected = index;
                                self.refresh_status();
                            }
                            ui.add_space(4.0);
                        }
                        ui.add_space(6.0);
                    }
                });
            });

        // The selected module, the actions and the log. They share the
        // middle of the window: egui keeps room for the side panels, but not
        // for a bottom one, so the height is worked out here.
        let mut pending: Option<Action> = None;
        egui::CentralPanel::default().show(ui, |ui| {
            // The log only takes room when there is something in it. An idle
            // window shows the whole module, and the log opens when a run
            // writes to it.
            let log_height = if self.log_lines.is_empty() {
                20.0
            } else {
                120.0
            };
            let content_height = (ui.available_height() - log_height - 56.0).max(160.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .max_height(content_height)
                .show(ui, |ui| {
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(module.title)
                            .size(26.0)
                            .strong()
                            .color(theme.foreground),
                    );
                    ui.label(egui::RichText::new(module.description).color(theme.dark_foreground));
                    ui.add_space(12.0);

                    // What the module changes. Somebody who just installed
                    // the toolkit has to be able to see this before running
                    // it.
                    card(&theme, ui, "會改動", |ui| {
                        for change in module.changes {
                            ui.horizontal(|ui| {
                                ui.colored_label(theme.muted, "·");
                                ui.label(
                                    egui::RichText::new(*change)
                                        .size(12.0)
                                        .color(theme.dark_foreground),
                                );
                            });
                        }
                    });
                    ui.add_space(10.0);

                    if MODULES_WITH_OPTIONS.contains(&module.id) {
                        card(&theme, ui, "選項", |ui| match module.id {
                            "fonts" => {
                                ui.label("預設中文 GUI 字體");
                                egui::ComboBox::from_id_salt("font_family")
                                    .selected_text(FONT_CHOICES[self.font_choice])
                                    .show_ui(ui, |ui| {
                                        for (index, label) in FONT_CHOICES.iter().enumerate() {
                                            ui.selectable_value(
                                                &mut self.font_choice,
                                                index,
                                                *label,
                                            );
                                        }
                                    });

                                if self.font_choice == CUSTOM_FONT_CHOICE {
                                    ui.horizontal(|ui| {
                                        ui.label("family 名稱");
                                        ui.add_sized(
                                            [240.0, 18.0],
                                            egui::TextEdit::singleline(&mut self.custom_font)
                                                .hint_text("已安裝嘅字體 family 名"),
                                        );
                                    });
                                }

                                ui.horizontal(|ui| {
                                    ui.label("字體大小");
                                    ui.add_sized(
                                        [240.0, 18.0],
                                        egui::Slider::new(&mut self.font_size, 6..=20)
                                            .suffix(" pt"),
                                    );
                                });

                                ui.checkbox(&mut self.fonts_only, "只安裝字體，不改 GUI 字體設定");
                            }
                            "input" => {
                                ui.label("RIME 方案");
                                egui::Grid::new("schemas").num_columns(2).show(ui, |ui| {
                                    for (id, _) in core_input::SCHEMA_REPOS {
                                        let mut selected = self
                                            .input_options
                                            .schemas
                                            .iter()
                                            .any(|value| value == id);
                                        if ui.checkbox(&mut selected, id).changed() {
                                            if selected {
                                                if !self
                                                    .input_options
                                                    .schemas
                                                    .iter()
                                                    .any(|value| value == id)
                                                {
                                                    self.input_options.schemas.push(id.to_string());
                                                }
                                            } else {
                                                self.input_options
                                                    .schemas
                                                    .retain(|value| value != id);
                                            }
                                        }
                                        ui.end_row();
                                    }
                                });

                                ui.horizontal(|ui| {
                                    ui.label("中英切換");
                                    ui.selectable_value(
                                        &mut self.input_options.shift_side,
                                        "left".to_string(),
                                        "左 Shift",
                                    );
                                    ui.selectable_value(
                                        &mut self.input_options.shift_side,
                                        "right".to_string(),
                                        "右 Shift",
                                    );
                                });
                            }
                            _ => {
                                ui.checkbox(&mut self.force, "強制重寫區塊（忽略已安裝檢查）");
                            }
                        });
                        ui.add_space(10.0);
                    }

                    card(&theme, ui, "目前狀態", |ui| {
                        let items = self.status_of(module.id);
                        if items.is_empty() {
                            ui.label(egui::RichText::new("未有狀態").color(theme.muted));
                        }
                        for item in &items {
                            let (mark, color) = match item.state {
                                State::Ok => ("✓", theme.green),
                                State::Warn => ("!", theme.yellow),
                                State::Fail => ("✗", theme.red),
                                State::Info => ("·", theme.muted),
                            };
                            ui.horizontal(|ui| {
                                ui.colored_label(color, mark);
                                ui.label(&item.label);
                            });
                            if let Some(detail) = &item.detail {
                                ui.weak(detail.as_str());
                            }
                        }
                    });
                    ui.add_space(12.0);
                });

            ui.separator();

            // The actions of the selected module. They are always in the
            // same place, whatever the module is.
            ui.horizontal(|ui| {
                if primary_button(&theme, ui, "安裝 / 套用", !self.busy) {
                    pending = Some(Action::Install);
                }
                if ui
                    .add_enabled(!self.busy, egui::Button::new("還原"))
                    .clicked()
                {
                    pending = Some(Action::Uninstall);
                }
                if ui
                    .add_enabled(!self.busy, egui::Button::new("重新整理狀態"))
                    .clicked()
                {
                    self.refresh_status();
                }
            });

            // The output of the last run.
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("執行紀錄")
                        .strong()
                        .color(theme.foreground),
                );
                if self.log_lines.is_empty() {
                    ui.label(egui::RichText::new("未有輸出").small().color(theme.muted));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("清除").clicked() {
                        self.log_lines.clear();
                    }
                });
            });

            if !self.log_lines.is_empty() {
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .max_height(log_height)
                    .show(ui, |ui| {
                        for line in &self.log_lines {
                            ui.monospace(line.as_str());
                        }
                    });
            }
        });

        if let Some(action) = pending {
            self.start(action, module.id, false);
        }
    }
}

fn app_creator() -> eframe::AppCreator<'static> {
    Box::new(|cc| {
        fonts::install(&cc.egui_ctx);
        Ok(Box::new(OcsApp::new()) as Box<dyn eframe::App>)
    })
}

fn main() -> eframe::Result<()> {
    log::set_color(false);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1040.0, 720.0])
            .with_min_inner_size([840.0, 560.0])
            .with_title("Omarchy 自訂設定")
            .with_app_id(ocs_core::window_float::APP_ID),
        ..Default::default()
    };

    // Vulkan first, because it is what the desktop uses; OpenGL as the
    // fallback for a machine without a Vulkan driver.
    let mut wgpu_options = options.clone();
    wgpu_options.renderer = eframe::Renderer::Wgpu;
    match eframe::run_native("Omarchy 自訂設定", wgpu_options, app_creator()) {
        Ok(()) => Ok(()),
        Err(wgpu_error) => {
            eprintln!("Vulkan 初始化失敗，改用 OpenGL：{wgpu_error}");
            let mut glow_options = options;
            glow_options.renderer = eframe::Renderer::Glow;
            eframe::run_native("Omarchy 自訂設定", glow_options, app_creator())
        }
    }
}
