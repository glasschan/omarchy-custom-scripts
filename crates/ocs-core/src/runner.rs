//! One place that knows how to install, uninstall and report every module.
//!
//! The CLI and the GUI both go through here, so neither can drift from the
//! other.

use crate::chromium;
use crate::fonts;
use crate::input;
use crate::keybindings;
use crate::log;
use crate::macos_input;
use crate::modules::{self, ModuleSpec};
use crate::pkg::Privilege;
use crate::Result;

/// What to do with a module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Install,
    Uninstall,
    Status,
    Download,
}

/// Run one action against one module.
pub fn run(
    module_id: &str,
    action: Action,
    font_options: &mut fonts::Options,
    input_options: &input::Options,
    force: bool,
    privilege: Privilege,
) -> Result<()> {
    match module_id {
        "fonts" => match action {
            Action::Download => {
                fonts::auto_download_fonts(font_options);
                Ok(())
            }
            Action::Install => fonts::install(font_options),
            Action::Uninstall => fonts::uninstall(),
            Action::Status => {
                fonts::show_status(font_options);
                Ok(())
            }
        },
        "chromium" => match action {
            Action::Download => Ok(()),
            Action::Install => chromium::setup_chromium(),
            Action::Uninstall => chromium::reset_chromium(),
            Action::Status => {
                chromium::show_status();
                Ok(())
            }
        },
        "input" => match action {
            Action::Download => Ok(()),
            Action::Install => input::install(input_options, privilege),
            Action::Uninstall => input::uninstall(),
            Action::Status => {
                input::show_status(input_options);
                Ok(())
            }
        },
        "macos-input" => match action {
            Action::Download => Ok(()),
            Action::Install => macos_input::setup_macos_input(force),
            Action::Uninstall => macos_input::uninstall(),
            Action::Status => {
                macos_input::show_status();
                Ok(())
            }
        },
        "window-float" => match action {
            Action::Download => Ok(()),
            Action::Install => crate::window_float::setup_window_float(),
            Action::Uninstall => crate::window_float::uninstall(),
            Action::Status => {
                crate::window_float::show_status();
                Ok(())
            }
        },
        "keybindings" => match action {
            Action::Download => Ok(()),
            Action::Install => keybindings::setup_hypr_keybindings(force),
            Action::Uninstall => keybindings::uninstall(),
            Action::Status => {
                keybindings::show_status();
                Ok(())
            }
        },
        other => Err(crate::Error::msg(format!("未知模組: {other}"))),
    }
}

/// Install every module, keeping going when one fails.
///
/// Returns the modules that failed.
pub fn install_all(
    font_options: &mut fonts::Options,
    input_options: &input::Options,
    privilege: Privilege,
) -> Vec<&'static str> {
    log::header("安裝所有設定");
    let mut failed = Vec::new();

    for module in modules::MODULES {
        if !crate::discovery::module_applies_here(module) {
            log::info(&format!("略過 {}（Device 唔適用本機）", module.id));
            continue;
        }
        log::info("");
        if let Err(message) = run(
            module.id,
            Action::Install,
            font_options,
            input_options,
            false,
            privilege,
        ) {
            log::error(&format!("{} 失敗: {message}", module.id));
            failed.push(module.id);
        }
    }

    if failed.is_empty() {
        log::header("所有設定安裝完成！");
        log::info("請重新登入以確保所有設定生效。");
    } else {
        log::header(&format!(
            "{} 個腳本失敗：{}",
            failed.len(),
            failed.join(" ")
        ));
    }
    failed
}

/// Uninstall every module, keeping going when one fails.
pub fn uninstall_all(
    font_options: &mut fonts::Options,
    input_options: &input::Options,
) -> Vec<&'static str> {
    log::header("還原所有設定");
    let mut failed = Vec::new();

    for module in modules::MODULES {
        log::info("");
        if let Err(message) = run(
            module.id,
            Action::Uninstall,
            font_options,
            input_options,
            false,
            Privilege::Terminal,
        ) {
            log::error(&format!("{} 失敗: {message}", module.id));
            failed.push(module.id);
        }
    }

    if failed.is_empty() {
        log::header("所有設定已還原！");
    } else {
        log::header(&format!(
            "{} 個腳本失敗：{}",
            failed.len(),
            failed.join(" ")
        ));
    }
    failed
}

/// Show the status of every module.
pub fn show_all_status(font_options: &fonts::Options, input_options: &input::Options) {
    log::header("設定狀態");
    for module in modules::MODULES {
        let report = crate::status::module_status(module, font_options, input_options);
        log::info(&format!("{}:", report.title));
        for item in &report.items {
            let mark = match item.state {
                crate::status::State::Ok => "✓",
                crate::status::State::Warn => "!",
                crate::status::State::Fail => "✗",
                crate::status::State::Info => "·",
            };
            log::info(&format!("  {mark} {}", item.label));
        }
        log::info("");
    }
}

/// The modules a machine should install, in menu order.
pub fn applicable_modules() -> Vec<&'static ModuleSpec> {
    modules::MODULES
        .iter()
        .filter(|module| crate::discovery::module_applies_here(module))
        .collect()
}
