//! The Omarchy theme, read live from the desktop's palette.
//!
//! Omarchy writes the active palette to
//! ~/.local/state/omarchy/current/theme/colors.toml. The window follows it,
//! so the app looks like part of the desktop instead of a foreign tool.

use std::path::PathBuf;

use egui::Color32;

/// The palette, as the desktop defines it.
#[derive(Debug, Clone)]
pub struct Theme {
    pub dark: bool,
    pub background: Color32,
    pub darker_background: Color32,
    pub lighter_background: Color32,
    pub foreground: Color32,
    pub dark_foreground: Color32,
    pub accent: Color32,
    pub muted: Color32,
    pub selection: Color32,
    pub red: Color32,
    pub green: Color32,
    pub yellow: Color32,
    pub blue: Color32,
    pub magenta: Color32,
    pub cyan: Color32,
}

impl Theme {
    /// The fill of a card.
    ///
    /// A card is lighter than the panel, but darker than the widgets that
    /// sit on it: a slider rail is painted with the same colour as an
    /// inactive widget, so a card in that colour would swallow the rail.
    pub fn card_background(&self) -> Color32 {
        self.lighter_background.gamma_multiply(0.62)
    }
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            dark: true,
            background: Color32::from_rgb(0x01, 0x02, 0x05),
            darker_background: Color32::from_rgb(0x01, 0x01, 0x03),
            lighter_background: Color32::from_rgb(0x1a, 0x1b, 0x1e),
            foreground: Color32::from_rgb(0xdb, 0xc9, 0x8f),
            dark_foreground: Color32::from_rgb(0xa4, 0x97, 0x6b),
            accent: Color32::from_rgb(0x6a, 0x87, 0x5e),
            muted: Color32::from_rgb(0x5c, 0x5f, 0x65),
            selection: Color32::from_rgb(0x3a, 0x3e, 0x2e),
            red: Color32::from_rgb(0xa9, 0x8e, 0x68),
            green: Color32::from_rgb(0xc7, 0xc3, 0x89),
            yellow: Color32::from_rgb(0xff, 0xef, 0xa9),
            blue: Color32::from_rgb(0x6a, 0x87, 0x5e),
            magenta: Color32::from_rgb(0xd0, 0x9d, 0x73),
            cyan: Color32::from_rgb(0xd0, 0xe0, 0x97),
        }
    }
}

/// Where Omarchy keeps the active palette.
pub fn theme_file() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"));
    home.join(".local/state/omarchy/current/theme/colors.toml")
}

/// Parse a colour written as a hex string.
fn parse_color(value: &str) -> Option<Color32> {
    let hex = value.trim().trim_matches('"').trim_matches('\'');
    let hex = hex.strip_prefix('#')?;
    match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some(Color32::from_rgb(r, g, b))
        }
        8 => {
            let a = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let r = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let g = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let b = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some(Color32::from_rgba_unmultiplied(r, g, b, a))
        }
        _ => None,
    }
}

/// Read the palette. A missing or broken file leaves the defaults in place.
pub fn load() -> Theme {
    let mut theme = Theme::default();
    let Ok(content) = std::fs::read_to_string(theme_file()) else {
        return theme;
    };

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();

        if key == "mode" {
            theme.dark = value.trim_matches('"') != "light";
            continue;
        }

        let Some(color) = parse_color(value) else {
            continue;
        };
        match key {
            "background" => theme.background = color,
            "dark_background" | "darker_background" => theme.darker_background = color,
            "lighter_background" => theme.lighter_background = color,
            "foreground" => theme.foreground = color,
            "dark_foreground" => theme.dark_foreground = color,
            "accent" => theme.accent = color,
            "muted" => theme.muted = color,
            "selection" => theme.selection = color,
            "red" => theme.red = color,
            "green" => theme.green = color,
            "yellow" => theme.yellow = color,
            "blue" => theme.blue = color,
            "magenta" => theme.magenta = color,
            "cyan" => theme.cyan = color,
            _ => {}
        }
    }
    theme
}

/// The moment the palette file last changed, used to notice a theme switch.
pub fn theme_mtime() -> Option<std::time::SystemTime> {
    std::fs::metadata(theme_file())
        .ok()
        .and_then(|meta| meta.modified().ok())
}

/// Apply the palette to the window.
pub fn apply(theme: &Theme, ctx: &egui::Context) {
    ctx.set_theme(if theme.dark {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });

    let mut visuals = if theme.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = theme.background;
    visuals.window_fill = theme.background;
    visuals.extreme_bg_color = theme.darker_background;
    visuals.faint_bg_color = theme.lighter_background;
    visuals.override_text_color = Some(theme.foreground);
    visuals.weak_text_color = Some(theme.muted);
    visuals.hyperlink_color = theme.accent;
    visuals.selection.bg_fill = theme.selection;
    visuals.selection.stroke = egui::Stroke::new(1.0, theme.accent);
    visuals.error_fg_color = theme.red;
    visuals.warn_fg_color = theme.yellow;

    visuals.widgets.noninteractive.bg_fill = theme.background;
    visuals.widgets.noninteractive.weak_bg_fill = theme.background;
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, theme.dark_foreground);
    visuals.widgets.inactive.bg_fill = theme.lighter_background;
    visuals.widgets.inactive.weak_bg_fill = theme.lighter_background;
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, theme.foreground);
    visuals.widgets.hovered.bg_fill = theme.selection;
    visuals.widgets.hovered.weak_bg_fill = theme.selection;
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, theme.foreground);
    visuals.widgets.active.bg_fill = theme.accent;
    visuals.widgets.active.weak_bg_fill = theme.accent;
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, theme.background);
    visuals.widgets.open.bg_fill = theme.selection;
    visuals.widgets.open.weak_bg_fill = theme.selection;

    ctx.set_visuals(visuals);
}
