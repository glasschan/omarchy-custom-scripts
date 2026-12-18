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

/// How long to wait after an option changes before recomputing status.
///
/// The status check shells out to `fc-list`, `gsettings` and `pacman`; running
/// it on every drag tick of the font-size slider would make the window stutter.
const STATUS_DEBOUNCE: Duration = Duration::from_millis(250);

/// What kind of action a button performs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    /// The one accent-filled action on the screen.
    Primary,
    /// An accent outline, used for the window-wide install action.
    Outline,
    /// Neutral secondary action.
    Secondary,
    /// An action that removes or reverts settings.
    Danger,
    /// A compact, quiet text action such as clearing the log.
    Quiet,
}

/// A titled block of content, on a slightly lighter panel.
fn card(theme: &theme::Theme, ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(theme.card_background())
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(14, 10))
        .stroke(egui::Stroke::new(1.0, theme.border()))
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

/// A labelled group inside an options card.
fn field_label(ui: &mut egui::Ui, theme: &theme::Theme, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .size(12.0)
            .color(theme.text_muted()),
    );
}

/// Draw one button with consistent height, hover, pressed, disabled and
/// keyboard-focus states.
///
/// The stock egui button takes its hover fill from the palette's selection
/// colour, which clashes with the accent-filled primary action. Painting it
/// here keeps every button in one visual system and gives the destructive
/// action a readable danger treatment in every palette.
fn action_button(
    theme: &theme::Theme,
    ui: &mut egui::Ui,
    text: &str,
    kind: ButtonKind,
    enabled: bool,
) -> bool {
    let active = enabled && ui.is_enabled();
    let (font_size, height, pad_x) = match kind {
        ButtonKind::Quiet => (12.0, 24.0, 8.0),
        _ => (13.5, 30.0, 12.0),
    };
    let font = egui::FontId::proportional(font_size);
    let measured = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), theme.foreground);
    let size = egui::vec2((measured.size().x + pad_x * 2.0).ceil(), height);
    let sense = if active {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);

    let hovered = active && response.hovered();
    let pressed = active && response.is_pointer_button_down_on();
    let radius: u8 = 8;

    let (fill, stroke_color, text_color) = match kind {
        ButtonKind::Primary => {
            if !active {
                (
                    theme
                        .background
                        .lerp_to_gamma(theme.lighter_background, 0.75),
                    theme.border(),
                    theme.text_muted(),
                )
            } else {
                let fill = if pressed {
                    theme.accent.lerp_to_gamma(theme.background, 0.15)
                } else if hovered {
                    theme.accent.lerp_to_gamma(theme.foreground, 0.12)
                } else {
                    theme.accent
                };
                (fill, fill, theme.on_fill(fill))
            }
        }
        ButtonKind::Outline => {
            if !active {
                (
                    egui::Color32::TRANSPARENT,
                    theme.border(),
                    theme.text_muted(),
                )
            } else if pressed {
                let fill = theme.background.lerp_to_gamma(theme.accent, 0.24);
                (fill, theme.accent, theme.on_fill(fill))
            } else if hovered {
                let fill = theme.background.lerp_to_gamma(theme.accent, 0.14);
                (
                    fill,
                    theme.accent,
                    theme.readable_on(theme.accent, fill, 4.5),
                )
            } else {
                (
                    egui::Color32::TRANSPARENT,
                    theme.accent,
                    theme.readable_on(theme.accent, theme.background, 4.5),
                )
            }
        }
        ButtonKind::Secondary => {
            if !active {
                (
                    theme
                        .background
                        .lerp_to_gamma(theme.lighter_background, 0.5),
                    theme.border(),
                    theme.text_muted(),
                )
            } else if hovered || pressed {
                (theme.selection, theme.accent, theme.foreground)
            } else {
                (
                    theme.lighter_background,
                    theme.control_stroke(),
                    theme.foreground,
                )
            }
        }
        ButtonKind::Danger => {
            if !active {
                (
                    theme
                        .background
                        .lerp_to_gamma(theme.lighter_background, 0.5),
                    theme.border(),
                    theme.text_muted(),
                )
            } else {
                let fill = if pressed {
                    theme.background.lerp_to_gamma(theme.red, 0.22)
                } else if hovered {
                    theme.background.lerp_to_gamma(theme.red, 0.14)
                } else {
                    theme.lighter_background
                };
                (
                    fill,
                    theme.readable_on(theme.red, fill, 3.0),
                    theme.readable_on(theme.red, fill, 4.5),
                )
            }
        }
        ButtonKind::Quiet => {
            if !active {
                (
                    egui::Color32::TRANSPARENT,
                    egui::Color32::TRANSPARENT,
                    theme.text_muted(),
                )
            } else if hovered || pressed {
                (
                    theme.lighter_background,
                    egui::Color32::TRANSPARENT,
                    theme.foreground,
                )
            } else {
                (
                    egui::Color32::TRANSPARENT,
                    egui::Color32::TRANSPARENT,
                    theme.text_muted(),
                )
            }
        }
    };

    let painter = ui.painter().with_clip_rect(rect);
    if fill.a() > 0 {
        painter.rect_filled(rect, radius, fill);
    }
    if stroke_color.a() > 0 {
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, stroke_color),
            egui::StrokeKind::Inside,
        );
    }
    let galley = painter.layout_no_wrap(text.to_owned(), font, text_color);
    let pos = egui::pos2(
        rect.center().x - galley.size().x / 2.0,
        rect.center().y - galley.size().y / 2.0,
    );
    painter.galley(pos, galley, text_color);
    if active && response.has_focus() {
        painter.rect_stroke(
            rect.expand(2.0),
            radius + 2,
            egui::Stroke::new(1.5, theme.foreground),
            egui::StrokeKind::Inside,
        );
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, active, text));
    active && response.clicked()
}

/// The palette colour for a status state, before the contrast check.
fn state_color(theme: &theme::Theme, state: State) -> egui::Color32 {
    match state {
        State::Ok => theme.green,
        State::Warn => theme.yellow,
        State::Fail => theme.red,
        State::Info => theme.muted,
    }
}

/// The short description used in the sidebar tooltip and accessibility name.
fn state_label(state: State) -> &'static str {
    match state {
        State::Ok => "正常",
        State::Warn => "有警告",
        State::Fail => "有錯誤",
        State::Info => "未有狀態",
    }
}

/// Draw a state mark as a shape instead of a font glyph, so the state does
/// not depend on the font chain having the symbol and does not depend on
/// colour alone.
fn state_mark(ui: &mut egui::Ui, state: State, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    let center = rect.center();
    let stroke = egui::Stroke::new(1.5, color);
    match state {
        State::Ok => {
            painter.add(egui::Shape::line(
                vec![
                    center + egui::vec2(-3.5, 0.0),
                    center + egui::vec2(-1.0, 2.6),
                    center + egui::vec2(3.6, -2.8),
                ],
                stroke,
            ));
        }
        State::Fail => {
            painter.line_segment(
                [
                    center + egui::vec2(-3.2, -3.2),
                    center + egui::vec2(3.2, 3.2),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    center + egui::vec2(3.2, -3.2),
                    center + egui::vec2(-3.2, 3.2),
                ],
                stroke,
            );
        }
        State::Warn => {
            painter.line_segment(
                [
                    center + egui::vec2(0.0, -4.0),
                    center + egui::vec2(0.0, 0.6),
                ],
                stroke,
            );
            painter.circle_filled(center + egui::vec2(0.0, 3.6), 1.1, color);
        }
        State::Info => {
            painter.circle_filled(center, 2.0, color);
        }
    }
}

/// The verdict of the last run, derived from its log tags.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RunOutcome {
    Done,
    Warning,
    Failed,
}

/// What a confirmation modal is asking about.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Confirm {
    InstallAll,
    Uninstall,
}

fn classify_log(lines: &[String]) -> RunOutcome {
    if lines.iter().any(|line| line.starts_with("[ERROR]")) {
        RunOutcome::Failed
    } else if lines.iter().any(|line| line.starts_with("[WARN]")) {
        RunOutcome::Warning
    } else {
        RunOutcome::Done
    }
}

fn outcome_label(outcome: RunOutcome) -> &'static str {
    match outcome {
        RunOutcome::Done => "完成",
        RunOutcome::Warning => "完成（有警告）",
        RunOutcome::Failed => "有錯誤",
    }
}

fn log_line_color(theme: &theme::Theme, line: &str, base: egui::Color32) -> egui::Color32 {
    if line.starts_with("[ERROR]") {
        theme.readable_on(theme.red, base, 4.5)
    } else if line.starts_with("[WARN]") {
        theme.readable_on(theme.yellow, base, 4.5)
    } else if line.starts_with("[DETAIL]") {
        theme.readable_on(theme.text_muted(), base, 4.5)
    } else if line.starts_with("===") {
        theme.readable_on(theme.accent, base, 4.5)
    } else {
        theme.readable_on(theme.text_secondary(), base, 4.5)
    }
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
    running: Option<&'static str>,
    last_run: Option<RunOutcome>,
    confirm: Option<Confirm>,
    status_dirty_at: Option<Instant>,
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
            running: None,
            last_run: None,
            confirm: None,
            status_dirty_at: None,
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
            self.running = None;
            self.last_run = Some(classify_log(&self.log_lines));
            self.refresh_status();
        }
    }

    /// Recompute status once the reader stops changing options.
    fn handle_status_dirty(&mut self, ctx: &egui::Context) {
        let Some(since) = self.status_dirty_at else {
            return;
        };
        let elapsed = since.elapsed();
        if elapsed >= STATUS_DEBOUNCE {
            self.status_dirty_at = None;
            self.refresh_status();
        } else {
            ctx.request_repaint_after(STATUS_DEBOUNCE - elapsed);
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
        self.last_run = None;
        self.status_dirty_at = None;
        self.log_lines.clear();
        let label = if all {
            "所有設定"
        } else {
            modules::find(module_id)
                .map(|module| module.title)
                .unwrap_or(module_id)
        };
        self.running = Some(label);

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

    /// The worst state among a module's status items.
    fn module_overall_state(&self, id: &str) -> State {
        let items = self.statuses.get(id).map(Vec::as_slice).unwrap_or(&[]);
        if items.iter().any(|item| item.state == State::Fail) {
            State::Fail
        } else if items.iter().any(|item| item.state == State::Warn) {
            State::Warn
        } else if items.is_empty() {
            State::Info
        } else {
            State::Ok
        }
    }
}

impl eframe::App for OcsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.drain_log();
        self.poll_theme(&ctx);
        self.handle_status_dirty(&ctx);
        if self.busy {
            // egui's reactive loop only paints when something asks it to.
            // Without this the worker's log lines and the DONE marker can
            // sit unread until the pointer moves.
            ctx.request_repaint_after(Duration::from_millis(80));
        }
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
                        modules::Device::Laptop => "手提電腦",
                        modules::Device::Desktop => "桌面電腦",
                        modules::Device::Both => "兩者",
                    };
                    ui.label(
                        egui::RichText::new(format!(
                            "{} 個模組 · {device}",
                            modules::MODULES.len()
                        ))
                        .size(12.0)
                        .color(theme.text_muted()),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action_button(&theme, ui, "安裝所有設定", ButtonKind::Outline, !self.busy)
                    {
                        self.confirm = Some(Confirm::InstallAll);
                    }
                    if let Some(name) = self.running {
                        let color = theme.readable_on(theme.yellow, theme.background, 4.5);
                        ui.label(
                            egui::RichText::new(format!("執行中：{name}…"))
                                .size(12.5)
                                .color(color),
                        );
                        ui.add(egui::Spinner::new().size(12.0).color(color));
                    }
                });
            });
        });

        // The module list: the state of every module, what it does, and the
        // way into it.
        egui::Panel::left("modules")
            .exact_size(264.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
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

                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new(category)
                                    .size(11.5)
                                    .strong()
                                    .color(theme.text_muted()),
                            );
                            ui.add_space(2.0);

                            for index in group {
                                let spec = modules::MODULES[index];
                                let state = self.module_overall_state(spec.id);
                                let selected = self.selected == index;

                                // The clickable widget has to be registered after the
                                // labels: labels carry hover sense and would otherwise
                                // sit above this row and swallow clicks over the text.
                                let row_id = ui.make_persistent_id(("module", index));
                                let previous = ui.ctx().read_response(row_id);
                                let previous_hovered =
                                    previous.as_ref().is_some_and(|response| response.hovered());
                                let fill = if selected {
                                    theme.selection
                                } else if previous_hovered {
                                    theme.hover_background()
                                } else {
                                    egui::Color32::TRANSPARENT
                                };
                                let inner = egui::Frame::new()
                                    .fill(fill)
                                    .corner_radius(8.0)
                                    .inner_margin(egui::Margin::symmetric(8, 6))
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            let base = if selected {
                                                theme.selection
                                            } else {
                                                theme.background
                                            };
                                            let color = theme.readable_on(
                                                state_color(&theme, state),
                                                base,
                                                3.0,
                                            );
                                            state_mark(ui, state, color);
                                            ui.label(
                                                egui::RichText::new(spec.title)
                                                    .size(14.0)
                                                    .strong()
                                                    .color(theme.foreground),
                                            );
                                        });
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(spec.description)
                                                    .size(12.0)
                                                    .color(theme.text_secondary()),
                                            )
                                            .wrap(),
                                        );
                                    });
                                let rect = inner.response.rect;
                                let response = ui.interact(rect, row_id, egui::Sense::click());
                                let response = response
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(format!("狀態：{}", state_label(state)));
                                response.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::accesskit::Role::Button,
                                        true,
                                        selected,
                                        format!("{}，{}", spec.title, state_label(state)),
                                    )
                                });
                                if response.has_focus() {
                                    ui.painter().rect_stroke(
                                        rect,
                                        8.0,
                                        egui::Stroke::new(1.5, theme.accent),
                                        egui::StrokeKind::Inside,
                                    );
                                }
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

        let mut pending: Option<Action> = None;
        let mut pending_all = false;

        // The actions and the run log. Pinning this panel to the bottom
        // means the primary action does not jump when the module changes.
        egui::Panel::bottom("footer")
            .frame(
                egui::Frame::new()
                    .fill(theme.background)
                    .inner_margin(egui::Margin::symmetric(8, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if action_button(
                        &theme,
                        ui,
                        &format!("安裝「{}」", module.title),
                        ButtonKind::Primary,
                        !self.busy,
                    ) {
                        pending = Some(Action::Install);
                    }
                    if action_button(&theme, ui, "還原", ButtonKind::Danger, !self.busy) {
                        self.confirm = Some(Confirm::Uninstall);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if action_button(&theme, ui, "重新整理狀態", ButtonKind::Secondary, true)
                        {
                            self.refresh_status();
                        }
                    });
                });
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("執行紀錄")
                            .size(13.0)
                            .strong()
                            .color(theme.foreground),
                    );
                    if let Some(outcome) = self.last_run {
                        let outcome_state = match outcome {
                            RunOutcome::Done => State::Ok,
                            RunOutcome::Warning => State::Warn,
                            RunOutcome::Failed => State::Fail,
                        };
                        let color = theme.readable_on(
                            state_color(&theme, outcome_state),
                            theme.background,
                            4.5,
                        );
                        state_mark(ui, outcome_state, color);
                        ui.label(
                            egui::RichText::new(outcome_label(outcome))
                                .size(12.0)
                                .color(color),
                        );
                    }
                    if self.log_lines.is_empty() {
                        ui.label(
                            egui::RichText::new("未有輸出")
                                .size(12.0)
                                .color(theme.text_muted()),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if action_button(
                            &theme,
                            ui,
                            "清除",
                            ButtonKind::Quiet,
                            !self.log_lines.is_empty(),
                        ) {
                            self.log_lines.clear();
                            self.last_run = None;
                        }
                    });
                });

                if !self.log_lines.is_empty() {
                    ui.add_space(4.0);
                    let log_bg = theme.log_background();
                    egui::Frame::new()
                        .fill(log_bg)
                        .stroke(egui::Stroke::new(1.0, theme.border()))
                        .corner_radius(8.0)
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            egui::ScrollArea::vertical()
                                .stick_to_bottom(true)
                                .max_height(120.0)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    for line in &self.log_lines {
                                        let color = log_line_color(&theme, line, log_bg);
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(line)
                                                    .monospace()
                                                    .size(12.0)
                                                    .color(color),
                                            )
                                            .selectable(true)
                                            .wrap(),
                                        );
                                    }
                                });
                        });
                }
            });

        // The selected module's detail. The action bar and log live in their
        // own bottom panel, so the primary action stays in the same place
        // whatever the length of the module content.
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(module.title)
                            .size(26.0)
                            .strong()
                            .color(theme.foreground),
                    );
                    ui.label(
                        egui::RichText::new(module.description)
                            .size(13.5)
                            .color(theme.text_secondary()),
                    );
                    ui.add_space(12.0);

                    // What the module changes. Somebody who just installed
                    // the toolkit has to be able to see this before running
                    // it. Fonts-only skips the fontconfig and gsettings rows.
                    let changes: &[&str] =
                        if module.id == "fonts" && self.fonts_only && module.changes.len() >= 2 {
                            &module.changes[..2]
                        } else {
                            module.changes
                        };
                    card(&theme, ui, "會改動", |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                        for change in changes {
                            ui.horizontal_wrapped(|ui| {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(10.0, 14.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(
                                    egui::pos2(rect.left() + 3.0, rect.center().y),
                                    1.5,
                                    theme.text_muted(),
                                );
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(*change)
                                            .size(12.5)
                                            .color(theme.text_secondary()),
                                    )
                                    .wrap(),
                                );
                            });
                        }
                    });
                    ui.add_space(10.0);

                    if MODULES_WITH_OPTIONS.contains(&module.id) {
                        let before_font_choice = self.font_choice;
                        let before_font_size = self.font_size;
                        let before_custom_font = self.custom_font.clone();
                        let before_fonts_only = self.fonts_only;
                        let before_schemas = self.input_options.schemas.clone();
                        let before_shift = self.input_options.shift_side.clone();

                        card(&theme, ui, "選項", |ui| {
                            ui.add_enabled_ui(!self.busy, |ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                match module.id {
                                    "fonts" => {
                                        field_label(ui, &theme, "預設中文 GUI 字體");
                                        egui::ComboBox::from_id_salt("font_family")
                                            .width(240.0)
                                            .selected_text(FONT_CHOICES[self.font_choice])
                                            .show_ui(ui, |ui| {
                                                for (index, label) in
                                                    FONT_CHOICES.iter().enumerate()
                                                {
                                                    ui.selectable_value(
                                                        &mut self.font_choice,
                                                        index,
                                                        *label,
                                                    );
                                                }
                                            });

                                        if self.font_choice == CUSTOM_FONT_CHOICE {
                                            ui.horizontal(|ui| {
                                                field_label(ui, &theme, "family 名稱");
                                                ui.add_sized(
                                                    [240.0, 22.0],
                                                    egui::TextEdit::singleline(
                                                        &mut self.custom_font,
                                                    )
                                                    .hint_text(
                                                        egui::RichText::new(
                                                            "已安裝嘅字體 family 名",
                                                        )
                                                        .size(12.0),
                                                    ),
                                                );
                                            });
                                        }

                                        ui.horizontal(|ui| {
                                            field_label(ui, &theme, "字體大小");
                                            ui.add_sized(
                                                [240.0, 22.0],
                                                egui::Slider::new(&mut self.font_size, 6..=20)
                                                    .suffix(" pt"),
                                            );
                                        });

                                        ui.checkbox(
                                            &mut self.fonts_only,
                                            egui::RichText::new("只安裝字體，不改 GUI 字體設定")
                                                .size(13.0),
                                        );
                                    }
                                    "input" => {
                                        field_label(ui, &theme, "RIME 方案");
                                        egui::Grid::new("schemas")
                                            .num_columns(2)
                                            .spacing([24.0, 4.0])
                                            .show(ui, |ui| {
                                                for row in core_input::SCHEMA_REPOS.chunks(2) {
                                                    for (id, _) in row {
                                                        let mut selected = self
                                                            .input_options
                                                            .schemas
                                                            .iter()
                                                            .any(|value| value == id);
                                                        if ui
                                                            .checkbox(
                                                                &mut selected,
                                                                egui::RichText::new(*id).size(12.5),
                                                            )
                                                            .changed()
                                                        {
                                                            if selected {
                                                                if !self
                                                                    .input_options
                                                                    .schemas
                                                                    .iter()
                                                                    .any(|value| value == id)
                                                                {
                                                                    self.input_options
                                                                        .schemas
                                                                        .push(id.to_string());
                                                                }
                                                            } else {
                                                                self.input_options
                                                                    .schemas
                                                                    .retain(|value| value != id);
                                                            }
                                                        }
                                                    }
                                                    ui.end_row();
                                                }
                                            });

                                        ui.add_space(2.0);
                                        ui.horizontal(|ui| {
                                            field_label(ui, &theme, "中英切換");
                                            egui::Frame::new()
                                                .fill(theme.background)
                                                .stroke(egui::Stroke::new(
                                                    1.0,
                                                    theme.control_stroke(),
                                                ))
                                                .corner_radius(8.0)
                                                .inner_margin(egui::Margin::symmetric(3, 2))
                                                .show(ui, |ui| {
                                                    ui.spacing_mut().item_spacing.x = 2.0;
                                                    ui.selectable_value(
                                                        &mut self.input_options.shift_side,
                                                        "left".to_string(),
                                                        egui::RichText::new("左 Shift").size(12.5),
                                                    );
                                                    ui.selectable_value(
                                                        &mut self.input_options.shift_side,
                                                        "right".to_string(),
                                                        egui::RichText::new("右 Shift").size(12.5),
                                                    );
                                                });
                                        });
                                    }
                                    _ => {
                                        ui.checkbox(
                                            &mut self.force,
                                            egui::RichText::new("強制重寫區塊（忽略已安裝檢查）")
                                                .size(13.0),
                                        );
                                    }
                                }
                            });
                        });
                        let changed = self.font_choice != before_font_choice
                            || self.font_size != before_font_size
                            || self.custom_font != before_custom_font
                            || self.fonts_only != before_fonts_only
                            || self.input_options.schemas != before_schemas
                            || self.input_options.shift_side != before_shift;
                        if changed {
                            self.status_dirty_at = Some(Instant::now());
                            ui.ctx().request_repaint_after(STATUS_DEBOUNCE);
                        }
                        ui.add_space(10.0);
                    }

                    card(&theme, ui, "目前狀態", |ui| {
                        let mut items = self.status_of(module.id);
                        // Fonts-only never touches fontconfig or gsettings, so
                        // those checks would describe a state this run will not
                        // produce.
                        if module.id == "fonts" && self.fonts_only && items.len() >= 2 {
                            items.truncate(2);
                        }
                        if items.is_empty() {
                            ui.label(
                                egui::RichText::new("未有狀態")
                                    .size(12.5)
                                    .color(theme.text_muted()),
                            );
                        }
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                        let base = theme.card_background();
                        for item in &items {
                            let color =
                                theme.readable_on(state_color(&theme, item.state), base, 3.0);
                            ui.horizontal_wrapped(|ui| {
                                state_mark(ui, item.state, color);
                                let label_color = if item.state == State::Info {
                                    theme.text_secondary()
                                } else {
                                    theme.foreground
                                };
                                ui.label(
                                    egui::RichText::new(&item.label)
                                        .size(13.0)
                                        .color(label_color),
                                );
                                if let Some(detail) = &item.detail {
                                    ui.label(
                                        egui::RichText::new(format!("→ {detail}"))
                                            .size(12.0)
                                            .color(theme.text_muted()),
                                    );
                                }
                            });
                        }
                    });
                    ui.add_space(12.0);
                });
        });

        // Destructive and window-wide actions ask once before starting.
        if let Some(confirm) = self.confirm {
            let mut choice: Option<bool> = None;
            let modal = egui::Modal::new(egui::Id::unique("ocs-gui confirm_action"))
                .frame(
                    egui::Frame::new()
                        .fill(theme.background)
                        .stroke(egui::Stroke::new(1.0, theme.border()))
                        .corner_radius(12.0)
                        .inner_margin(egui::Margin::same(18)),
                )
                .show(&ctx, |ui| {
                    ui.set_min_width(360.0);
                    ui.set_max_width(360.0);
                    let (title, body) = match confirm {
                        Confirm::InstallAll => (
                            "安裝所有設定？".to_string(),
                            format!("會依次套用全部 {} 個模組嘅設定。", modules::MODULES.len()),
                        ),
                        Confirm::Uninstall => (
                            format!("還原「{}」？", module.title),
                            "會移除呢個模組加咗嘅設定，並還原安裝前嘅檔案。".to_string(),
                        ),
                    };
                    ui.label(
                        egui::RichText::new(title)
                            .size(17.0)
                            .strong()
                            .color(theme.foreground),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(body)
                            .size(13.0)
                            .color(theme.text_secondary()),
                    );
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if action_button(&theme, ui, "取消", ButtonKind::Secondary, true) {
                            choice = Some(false);
                        }
                        match confirm {
                            Confirm::InstallAll => {
                                if action_button(
                                    &theme,
                                    ui,
                                    "安裝所有設定",
                                    ButtonKind::Primary,
                                    true,
                                ) {
                                    choice = Some(true);
                                }
                            }
                            Confirm::Uninstall => {
                                if action_button(&theme, ui, "還原", ButtonKind::Danger, true) {
                                    choice = Some(true);
                                }
                            }
                        }
                    });
                });
            if choice.is_none() && modal.should_close() {
                choice = Some(false);
            }
            match choice {
                Some(true) => {
                    self.confirm = None;
                    match confirm {
                        Confirm::InstallAll => {
                            pending = Some(Action::Install);
                            pending_all = true;
                        }
                        Confirm::Uninstall => {
                            pending = Some(Action::Uninstall);
                        }
                    }
                }
                Some(false) => self.confirm = None,
                None => {}
            }
        }

        if let Some(action) = pending {
            self.start(action, module.id, pending_all);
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
