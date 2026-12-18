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
    pub dark_background: Color32,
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

/// The WCAG relative luminance of a colour.
fn luminance(color: Color32) -> f32 {
    fn channel(value: u8) -> f32 {
        let s = value as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

/// The contrast ratio between two colours, from 1.0 to 21.0.
fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = luminance(a);
    let lb = luminance(b);
    let (lighter, darker) = if la >= lb { (la, lb) } else { (lb, la) };
    (lighter + 0.05) / (darker + 0.05)
}

/// Keep `preferred` if it is readable on `base`; otherwise move it toward
/// `fallback` just far enough to pass.
///
/// Omarchy palettes are written for terminals, where `muted` and
/// `dark_foreground` are allowed to be faint. In light themes they can drop
/// below 2:1 on the window background. Deriving the readable version at the
/// point of use keeps the palette's hue while making body copy obey the
/// contrast floor.
fn readable(preferred: Color32, base: Color32, fallback: Color32, min_ratio: f32) -> Color32 {
    if contrast_ratio(preferred, base) >= min_ratio {
        return preferred;
    }
    for step in 1..=40 {
        let t = step as f32 / 40.0;
        let blended = preferred.lerp_to_gamma(fallback, t);
        if contrast_ratio(blended, base) >= min_ratio {
            return blended;
        }
    }
    fallback
}

impl Theme {
    /// The fill of a card.
    ///
    /// A card sits between the panel and the widgets on top of it. In a
    /// dark palette that means lighter than the panel but darker than the
    /// widget fill (a slider rail uses the widget fill and would vanish on
    /// a card of the same colour); in a light palette it means a shade
    /// darker than the panel, matching `dark_background`.
    pub fn card_background(&self) -> Color32 {
        if self.dark {
            self.background.lerp_to_gamma(self.lighter_background, 0.45)
        } else {
            self.background.lerp_to_gamma(self.dark_background, 0.6)
        }
    }

    /// Secondary copy: descriptions, change lists, log details.
    pub fn text_secondary(&self) -> Color32 {
        readable(
            self.dark_foreground,
            self.card_background(),
            self.foreground,
            4.5,
        )
    }

    /// Metadata and hints: category labels, captions, disabled copy.
    pub fn text_muted(&self) -> Color32 {
        readable(self.muted, self.card_background(), self.foreground, 4.5)
    }

    /// A readable version of a semantic colour (red, yellow, green) on a
    /// given surface.
    pub fn readable_on(&self, color: Color32, base: Color32, min_ratio: f32) -> Color32 {
        readable(color, base, self.foreground, min_ratio)
    }

    /// A subtle outline for cards and separators.
    pub fn border(&self) -> Color32 {
        self.background.lerp_to_gamma(self.foreground, 0.12)
    }

    /// The outline of interactive controls (checkboxes, secondary buttons).
    pub fn control_stroke(&self) -> Color32 {
        self.background.lerp_to_gamma(self.foreground, 0.28)
    }

    /// The row background under the pointer, lighter than the panel but
    /// quieter than the selected row.
    pub fn hover_background(&self) -> Color32 {
        self.background.lerp_to_gamma(self.selection, 0.55)
    }

    /// The recessed log surface.
    pub fn log_background(&self) -> Color32 {
        self.darker_background
    }

    /// Text colour for an accent-filled surface (primary button).
    pub fn on_fill(&self, fill: Color32) -> Color32 {
        let mut best = self.foreground;
        let mut best_ratio = contrast_ratio(best, fill);
        for candidate in [self.background, self.darker_background] {
            let ratio = contrast_ratio(candidate, fill);
            if ratio > best_ratio {
                best = candidate;
                best_ratio = ratio;
            }
        }
        if best_ratio < 4.5 {
            for candidate in [Color32::BLACK, Color32::WHITE] {
                let ratio = contrast_ratio(candidate, fill);
                if ratio > best_ratio {
                    best = candidate;
                    best_ratio = ratio;
                }
            }
        }
        best
    }
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            dark: true,
            background: Color32::from_rgb(0x01, 0x02, 0x05),
            dark_background: Color32::from_rgb(0x0c, 0x0d, 0x12),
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
            "dark_background" => theme.dark_background = color,
            "darker_background" => theme.darker_background = color,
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
    visuals.extreme_bg_color = theme.log_background();
    visuals.faint_bg_color = theme.card_background();
    visuals.override_text_color = Some(theme.foreground);
    visuals.weak_text_color = Some(theme.text_muted());
    visuals.hyperlink_color = theme.accent;
    visuals.selection.bg_fill = theme.selection;
    visuals.selection.stroke = egui::Stroke::new(1.0, theme.accent);
    visuals.error_fg_color = theme.readable_on(theme.red, theme.background, 4.5);
    visuals.warn_fg_color = theme.readable_on(theme.yellow, theme.background, 4.5);

    visuals.widgets.noninteractive.bg_fill = theme.background;
    visuals.widgets.noninteractive.weak_bg_fill = theme.background;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, theme.border());
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, theme.text_secondary());
    visuals.widgets.inactive.bg_fill = theme.lighter_background;
    visuals.widgets.inactive.weak_bg_fill = theme.lighter_background;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, theme.control_stroke());
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, theme.foreground);
    visuals.widgets.hovered.bg_fill = theme.selection;
    visuals.widgets.hovered.weak_bg_fill = theme.selection;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, theme.accent);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, theme.foreground);
    visuals.widgets.active.bg_fill = theme.accent;
    visuals.widgets.active.weak_bg_fill = theme.accent;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, theme.accent);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, theme.on_fill(theme.accent));
    visuals.widgets.open.bg_fill = theme.selection;
    visuals.widgets.open.weak_bg_fill = theme.selection;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, theme.accent);

    ctx.set_visuals(visuals);
    // Non-floating scrollbars reserve their own gutter and stay visible, so
    // a clipped card never looks like the end of the page.
    ctx.all_styles_mut(|style| {
        // Start from egui's solid preset instead of flipping `floating` on
        // its floating preset: the floating preset uses foreground colour
        // with dormant opacity 0, which turns the handle into a bright bar
        // or hides it entirely.
        let mut scroll = egui::style::ScrollStyle::solid();
        scroll.bar_width = 8.0;
        scroll.bar_inner_margin = 4.0;
        scroll.bar_outer_margin = 2.0;
        scroll.dormant_handle_opacity = 0.9;
        scroll.active_handle_opacity = 0.95;
        scroll.interact_handle_opacity = 1.0;
        style.spacing.scroll = scroll;
    });
}
