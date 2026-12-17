//! Structured status, shared by the CLI and the GUI.
//!
//! The bash scripts printed status as they went. The GUI needs the same
//! information as data, so the status lives here once and both front-ends
//! render it.

use crate::cmd;
use crate::fonts;
use crate::input;
use crate::keybindings;
use crate::macos_input;
use crate::modules::ModuleSpec;
use crate::pkg::check_package;

/// How a status line should be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Ok,
    Warn,
    Fail,
    Info,
}

/// One line of status.
#[derive(Debug, Clone)]
pub struct StatusItem {
    pub label: String,
    pub state: State,
    pub detail: Option<String>,
}

impl StatusItem {
    pub fn ok(label: impl Into<String>) -> Self {
        StatusItem {
            label: label.into(),
            state: State::Ok,
            detail: None,
        }
    }
    pub fn warn(label: impl Into<String>) -> Self {
        StatusItem {
            label: label.into(),
            state: State::Warn,
            detail: None,
        }
    }
    pub fn fail(label: impl Into<String>) -> Self {
        StatusItem {
            label: label.into(),
            state: State::Fail,
            detail: None,
        }
    }
    pub fn info(label: impl Into<String>) -> Self {
        StatusItem {
            label: label.into(),
            state: State::Info,
            detail: None,
        }
    }
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// The status of every module.
#[derive(Debug, Clone)]
pub struct ModuleStatus {
    pub module: &'static str,
    pub title: &'static str,
    pub items: Vec<StatusItem>,
}

/// Status of the fonts module.
pub fn fonts_status(options: &fonts::Options) -> Vec<StatusItem> {
    let mut items = Vec::new();

    if fonts::check_font_installed("MiSans") {
        items.push(StatusItem::ok("MiSans VF 字體已安裝"));
    } else {
        items.push(StatusItem::fail("MiSans VF 字體未安裝"));
    }
    if fonts::check_font_installed("OPPO Sans") {
        items.push(StatusItem::ok("OPPO Sans 4.0 字體已安裝"));
    } else {
        items.push(StatusItem::fail("OPPO Sans 4.0 字體未安裝"));
    }

    let current = fonts::gtk_font_value();
    let family = if options.font_name.is_empty() {
        "Sans".to_string()
    } else {
        options.font_name.clone()
    };
    let expected = format!("{family} {}", options.font_size);
    items.push(
        StatusItem::info(format!(
            "目前 GTK 字體: {}",
            if current.is_empty() {
                "未設定".to_string()
            } else {
                current.clone()
            }
        ))
        .with_detail(expected.clone()),
    );
    if current == expected {
        items.push(StatusItem::ok(format!("GTK 字體已設定為 {expected}")));
    } else {
        items.push(StatusItem::warn(format!(
            "GTK 字體未設定為 {expected}，重跑 -i 套用"
        )));
    }

    let sans = cmd::capture("fc-match", &["--format=%{family}", "sans-serif"])
        .map(|value| value.trim().to_string())
        .unwrap_or_default();
    items.push(StatusItem::info("Electron/Chromium (sans-serif)").with_detail(sans));

    let wanted = fonts::fontconfig_config(&options.font_name);
    let current_conf = std::fs::read_to_string(fonts::fontconfig_path()).unwrap_or_default();
    if current_conf == wanted {
        items.push(StatusItem::ok(format!(
            "fonts.conf 已指向 {}",
            options.font_name
        )));
    } else {
        items.push(StatusItem::warn(format!(
            "fonts.conf 未設定，或者 {} 已經改咗，重跑 -i 套用",
            options.font_name
        )));
    }

    items
}

/// Status of the Chromium module.
pub fn chromium_status() -> Vec<StatusItem> {
    let mut items = Vec::new();
    if crate::chromium::check_chromium_scale() {
        items.push(StatusItem::ok("Chromium scale factor 已設定為 1"));
    } else if crate::chromium::flags_path().exists() {
        items.push(StatusItem::warn("Chromium scale factor 未設定為 1"));
    } else {
        items.push(StatusItem::fail("Chromium flags 檔案未建立"));
    }
    items
}

/// Status of the input method module.
pub fn input_status(options: &input::Options) -> Vec<StatusItem> {
    let mut items = Vec::new();

    if check_package("fcitx5-rime") {
        items.push(StatusItem::ok("fcitx5-rime 已安裝"));
    } else {
        items.push(StatusItem::fail("fcitx5-rime 未安裝"));
    }

    if crate::input::rime_dir_path()
        .join("scj6.schema.yaml")
        .exists()
    {
        items.push(StatusItem::ok("rime-scj 方案已安裝"));
    } else {
        items.push(StatusItem::warn("rime-scj 方案未安裝"));
    }

    if input::check_scj6_custom() {
        items.push(StatusItem::ok("scj6.custom.yaml 已設定"));
    } else {
        items.push(StatusItem::warn("scj6.custom.yaml 未設定"));
    }

    let schemas = if options.schemas.is_empty() {
        vec!["scj6".to_string()]
    } else {
        options.schemas.clone()
    };
    if input::check_default_custom(&schemas, &options.shift_side) {
        items.push(StatusItem::ok("default.custom.yaml 已設定"));
    } else {
        items.push(StatusItem::warn("default.custom.yaml 未設定"));
    }

    if input::check_fcitx5_profile() {
        items.push(StatusItem::ok("fcitx5 profile 已移除 keyboard-us"));
    } else {
        items.push(StatusItem::warn("fcitx5 profile 仍有 keyboard-* 輸入法"));
    }

    if input::check_fcitx5_alttrigger() {
        items.push(StatusItem::warn("fcitx5 AltTriggerKeys 仍綁定 Shift_L"));
    } else {
        items.push(StatusItem::ok("fcitx5 AltTriggerKeys 未綁定 Shift_L"));
    }

    items
}

/// Status of the keyboard and touchpad module.
pub fn macos_input_status() -> Vec<StatusItem> {
    if macos_input::check_macos_input() {
        vec![StatusItem::ok("鍵盤 / 觸控板設定已套用")]
    } else {
        vec![StatusItem::warn("鍵盤 / 觸控板設定未套用")]
    }
}

/// Status of the floating window module.
pub fn window_float_status() -> Vec<StatusItem> {
    if crate::window_float::is_installed() {
        vec![StatusItem::ok("floating 視窗規則已設定")]
    } else {
        vec![StatusItem::warn("floating 視窗規則未設定")]
    }
}

/// Status of the keybindings module.
pub fn keybindings_status() -> Vec<StatusItem> {
    if keybindings::is_installed() {
        vec![StatusItem::ok("剪貼簿管理員快捷鍵已設定")]
    } else {
        vec![StatusItem::warn("剪貼簿管理員快捷鍵未設定")]
    }
}

/// Status of one module.
pub fn module_status(
    module: &ModuleSpec,
    fonts_options: &fonts::Options,
    input_options: &input::Options,
) -> ModuleStatus {
    let items = match module.id {
        "fonts" => fonts_status(fonts_options),
        "chromium" => chromium_status(),
        "input" => input_status(input_options),
        "macos-input" => macos_input_status(),
        "keybindings" => keybindings_status(),
        "window-float" => window_float_status(),
        _ => Vec::new(),
    };

    ModuleStatus {
        module: module.id,
        title: module.title,
        items,
    }
}
