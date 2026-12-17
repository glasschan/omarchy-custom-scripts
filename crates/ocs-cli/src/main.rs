//! Command line front-end.
//!
//! The command shape follows the bash scripts it replaces: one command per
//! setup module, with -i to install, -u to uninstall and -s to show status.

use std::process::ExitCode;

use clap::{Parser, Subcommand};

mod menu;

use ocs_core::discovery::{current_device, module_applies_here};
use ocs_core::fonts;
use ocs_core::input;
use ocs_core::log::{self, error, header, info};
use ocs_core::modules;
use ocs_core::pkg::Privilege;
use ocs_core::status;

/// What to do with a module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Install,
    Uninstall,
    Status,
    Download,
}

#[derive(Parser, Debug)]
#[command(
    name = "ocs",
    version,
    about = "Omarchy 自訂設定工具箱",
    long_about = "由 Rust 重寫嘅 Omarchy 自訂設定工具：字體、Chromium 縮放、fcitx5-rime 輸入法、鍵盤觸控板、快捷鍵。"
)]
struct Cli {
    /// The subcommand. Without one the interactive menu opens, which is what
    /// the bash setup-all.sh did when it was run with no argument.
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// 字體 + GTK / fontconfig 設定
    Fonts(FontsArgs),
    /// Chromium / Electron scale factor
    Chromium(ActionArgs),
    /// Fcitx5 + Rime 輸入法
    Input(InputArgs),
    /// 鍵盤 / 觸控板微調
    #[command(name = "macos-input")]
    MacosInput(ForceArgs),
    /// 圖形介面以 floating 視窗開啟
    #[command(name = "window-float")]
    WindowFloat(ActionArgs),
    /// 剪貼簿管理員快捷鍵
    Keybindings(ForceArgs),
    /// 所有設定一次過處理
    All(ActionArgs),
    /// 列出所有設定模組
    List,
}

#[derive(clap::Args, Debug)]
struct ActionArgs {
    /// 安裝 / 套用設定
    #[arg(short = 'i', long = "install")]
    install: bool,
    /// 還原 / 移除設定
    #[arg(short = 'u', long = "uninstall")]
    uninstall: bool,
    /// 顯示目前狀態
    #[arg(short = 's', long = "status")]
    status: bool,
}

#[derive(clap::Args, Debug)]
struct ForceArgs {
    #[command(flatten)]
    action: ActionArgs,
    /// 強制重寫區塊（忽略已安裝檢查）
    #[arg(short = 'f', long = "force")]
    force: bool,
}

#[derive(clap::Args, Debug)]
struct FontsArgs {
    #[command(flatten)]
    action: ActionArgs,
    /// 只下載字體，不改 GUI 設定
    #[arg(short = 'd', long = "download")]
    download: bool,
    /// 指定安裝字體，逗號分隔 (misans,opposans)
    #[arg(long = "fonts", value_name = "LIST")]
    fonts: Option<String>,
    /// 設定預設中文 GUI 字體 (misans|opposans|none)
    #[arg(long = "gui-font", value_name = "ID")]
    gui_font: Option<String>,
}

#[derive(clap::Args, Debug)]
struct InputArgs {
    #[command(flatten)]
    action: ActionArgs,
    /// 指定 RIME 方案，逗號或空格分隔
    #[arg(long = "schemas", value_name = "LIST")]
    schemas: Option<String>,
    /// 中英切換用邊邊 Shift (left|right)
    #[arg(long = "shift", value_name = "SIDE")]
    shift: Option<String>,
    /// 開啟 fcitx5 圖形設定工具
    #[arg(short = 'c', long = "config")]
    config: bool,
}

/// The action flags follow the bash scripts: the last one on the command line
/// wins, so a caller can override an earlier flag.
fn resolve_action(fallback: Action) -> Action {
    let mut action = fallback;
    for flag in std::env::args().skip(1) {
        match flag.as_str() {
            "-i" | "--install" => action = Action::Install,
            "-u" | "--uninstall" => action = Action::Uninstall,
            "-s" | "--status" => action = Action::Status,
            "-d" | "--download" => action = Action::Download,
            _ => {}
        }
    }
    action
}

fn build_font_options(args: &FontsArgs) -> fonts::Options {
    let mut options = fonts::Options::default();

    if let Some(raw) = &args.fonts {
        let mut selected = Vec::new();
        for id in raw.split([' ', ',']) {
            let id = id.trim();
            if id.is_empty() {
                continue;
            }
            match id {
                "misans" | "opposans" => {
                    if !selected.iter().any(|value: &String| value == id) {
                        selected.push(id.to_string());
                    }
                }
                _ => log::warn(&format!("忽略未知字體: {id} (可用: misans, opposans)")),
            }
        }
        options.fonts = selected;
        options.fonts_specified = true;
    }

    if let Some(value) = &args.gui_font {
        options.gui_font = value.clone();
        match value.as_str() {
            "misans" => options.font_name = fonts::FONT_FAMILY_MISANS.to_string(),
            "opposans" => options.font_name = fonts::FONT_FAMILY_OPPOSANS.to_string(),
            "none" | "" => {}
            other => {
                log::warn(&format!(
                    "忽略無效 --gui-font 值: {other} (可用: misans, opposans, none)"
                ));
                options.gui_font = String::new();
            }
        }
    }

    options
}

fn build_input_options(args: &InputArgs) -> input::Options {
    let mut options = input::Options::default();
    if let Some(raw) = &args.schemas {
        input::parse_schemas_arg(raw, &mut options);
    }
    if let Some(raw) = &args.shift {
        input::parse_shift_arg(raw, &mut options);
    }
    options
}

fn print_status(
    module: &modules::ModuleSpec,
    font_options: &fonts::Options,
    input_options: &input::Options,
) {
    let report = status::module_status(module, font_options, input_options);
    header(&format!("{} 狀態", module.title));
    for item in &report.items {
        let mark = match item.state {
            status::State::Ok => "✓",
            status::State::Warn => "!",
            status::State::Fail => "✗",
            status::State::Info => "·",
        };
        println!("  {mark} {}", item.label);
        if let Some(detail) = &item.detail {
            println!("      {detail}");
        }
    }
    println!();
}

fn run_module(
    id: &str,
    action: Action,
    font_options: &mut fonts::Options,
    input_options: &input::Options,
    force: bool,
) -> Result<(), String> {
    // One implementation, shared with the GUI.
    ocs_core::runner::run(
        id,
        to_runner_action(action),
        font_options,
        input_options,
        force,
        Privilege::Terminal,
    )
    .map_err(|error| error.to_string())
}

/// Translate the CLI action into the shared one.
fn to_runner_action(action: Action) -> ocs_core::runner::Action {
    match action {
        Action::Install => ocs_core::runner::Action::Install,
        Action::Uninstall => ocs_core::runner::Action::Uninstall,
        Action::Status => ocs_core::runner::Action::Status,
        Action::Download => ocs_core::runner::Action::Download,
    }
}

fn install_all(font_options: &mut fonts::Options, input_options: &input::Options) -> ExitCode {
    header("安裝所有設定");
    let mut failed: Vec<&str> = Vec::new();

    for module in modules::MODULES {
        if !module_applies_here(module) {
            info(&format!(
                "略過 {} (Device 唔適用本機: {})",
                module.id,
                match current_device() {
                    modules::Device::Laptop => "laptop",
                    modules::Device::Desktop => "desktop",
                    modules::Device::Both => "both",
                }
            ));
            continue;
        }
        println!();
        if let Err(message) = run_module(
            module.id,
            Action::Install,
            font_options,
            input_options,
            false,
        ) {
            error(&format!("{} 失敗: {message}", module.id));
            failed.push(module.id);
        }
    }

    println!();
    if !failed.is_empty() {
        header(&format!(
            "{} 個腳本失敗：{}",
            failed.len(),
            failed.join(" ")
        ));
        println!();
        println!("請檢查上述錯誤輸出，修正後重新執行剩餘設定。");
        return ExitCode::FAILURE;
    }

    header("所有設定安裝完成！");
    println!();
    println!("請重新登入以確保所有設定生效。");
    ExitCode::SUCCESS
}

fn uninstall_all(font_options: &mut fonts::Options, input_options: &input::Options) -> ExitCode {
    header("還原所有設定");
    let mut failed: Vec<&str> = Vec::new();

    for module in modules::MODULES {
        println!();
        if let Err(message) = run_module(
            module.id,
            Action::Uninstall,
            font_options,
            input_options,
            false,
        ) {
            error(&format!("{} 失敗: {message}", module.id));
            failed.push(module.id);
        }
    }

    println!();
    if !failed.is_empty() {
        header(&format!(
            "{} 個腳本失敗：{}",
            failed.len(),
            failed.join(" ")
        ));
        return ExitCode::FAILURE;
    }

    header("所有設定已還原！");
    ExitCode::SUCCESS
}

fn show_all_status(font_options: &fonts::Options, input_options: &input::Options) {
    header("設定狀態");
    println!();
    for module in modules::MODULES {
        print_status(module, font_options, input_options);
    }
}

/// Print every module, grouped by category.
pub(crate) fn print_module_list() {
    header("可用設定模組");
    println!();
    for category in modules::categories_in_order() {
        let group: Vec<&modules::ModuleSpec> = modules::MODULES
            .iter()
            .filter(|module| module.category == category)
            .collect();
        if group.is_empty() {
            continue;
        }
        println!("▼ {category}");
        for module in group {
            println!("  {:<14} {}", module.id, module.description);
            // What the module changes, so the list is a reference and not
            // only a list of names.
            for change in module.changes {
                println!("                 · {change}");
            }
        }
        println!();
    }
}

/// Rust ignores SIGPIPE, so a closed pipe turns into a panic the moment
/// a line is printed. `ocs list | head` should just stop, the way every other
/// command line tool does.
fn restore_default_sigpipe() {
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

fn main() -> ExitCode {
    restore_default_sigpipe();
    log::set_color(log::stdout_is_terminal());

    let cli = Cli::parse();

    let Some(command) = cli.command else {
        return menu::run();
    };

    match command {
        Command::List => {
            print_module_list();
            ExitCode::SUCCESS
        }
        Command::Fonts(args) => {
            let action = resolve_action(Action::Install);
            let mut font_options = build_font_options(&args);
            if action == Action::Download {
                fonts::auto_download_fonts(&font_options);
                return ExitCode::SUCCESS;
            }
            match run_module(
                "fonts",
                action,
                &mut font_options,
                &input::Options::default(),
                false,
            ) {
                Ok(()) => ExitCode::SUCCESS,
                Err(message) => {
                    error(&message);
                    ExitCode::FAILURE
                }
            }
        }
        Command::Chromium(_args) => {
            let action = resolve_action(Action::Install);
            let mut font_options = fonts::Options::default();
            match run_module(
                "chromium",
                action,
                &mut font_options,
                &input::Options::default(),
                false,
            ) {
                Ok(()) => ExitCode::SUCCESS,
                Err(message) => {
                    error(&message);
                    ExitCode::FAILURE
                }
            }
        }
        Command::Input(args) => {
            let action = resolve_action(Action::Install);
            let input_options = build_input_options(&args);
            if args.config {
                return match input::open_config_tool() {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(err) => {
                        error(&err.to_string());
                        ExitCode::FAILURE
                    }
                };
            }
            let mut font_options = fonts::Options::default();
            match run_module("input", action, &mut font_options, &input_options, false) {
                Ok(()) => ExitCode::SUCCESS,
                Err(message) => {
                    error(&message);
                    ExitCode::FAILURE
                }
            }
        }
        Command::MacosInput(args) => {
            let action = resolve_action(Action::Install);
            let mut font_options = fonts::Options::default();
            match run_module(
                "macos-input",
                action,
                &mut font_options,
                &input::Options::default(),
                args.force,
            ) {
                Ok(()) => ExitCode::SUCCESS,
                Err(message) => {
                    error(&message);
                    ExitCode::FAILURE
                }
            }
        }
        Command::WindowFloat(_args) => {
            let action = resolve_action(Action::Install);
            let mut font_options = fonts::Options::default();
            match run_module(
                "window-float",
                action,
                &mut font_options,
                &input::Options::default(),
                false,
            ) {
                Ok(()) => ExitCode::SUCCESS,
                Err(message) => {
                    error(&message);
                    ExitCode::FAILURE
                }
            }
        }
        Command::Keybindings(args) => {
            let action = resolve_action(Action::Install);
            let mut font_options = fonts::Options::default();
            match run_module(
                "keybindings",
                action,
                &mut font_options,
                &input::Options::default(),
                args.force,
            ) {
                Ok(()) => ExitCode::SUCCESS,
                Err(message) => {
                    error(&message);
                    ExitCode::FAILURE
                }
            }
        }
        Command::All(_args) => {
            let action = resolve_action(Action::Install);
            let mut font_options = fonts::Options::default();
            let input_options = input::Options::default();
            match action {
                Action::Install => install_all(&mut font_options, &input_options),
                Action::Uninstall => uninstall_all(&mut font_options, &input_options),
                Action::Status => {
                    show_all_status(&font_options, &input_options);
                    ExitCode::SUCCESS
                }
                Action::Download => {
                    fonts::auto_download_fonts(&font_options);
                    ExitCode::SUCCESS
                }
            }
        }
    }
}
