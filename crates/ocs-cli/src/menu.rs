//! The interactive menu.
//!
//! The bash toolkit opened a numbered menu when `setup-all.sh` was run
//! without an argument. The Rust CLI keeps that flow: `ocs` with no
//! subcommand shows the menu on a terminal. When there is no terminal to
//! answer the prompt on it prints the module list and stops, rather than
//! waiting for input that will never arrive.

use std::io::{BufRead, IsTerminal, Write};
use std::process::ExitCode;

use ocs_core::fonts;
use ocs_core::input;
use ocs_core::log::{error, header, info, BLUE, GREEN, NC};
use ocs_core::modules;

use crate::{run_module, Action};

/// What a menu number stands for.
enum Choice {
    /// Install or uninstall one module.
    Module(&'static str, Action),
    /// Install or uninstall every module.
    All(Action),
    /// Show the status of every module.
    Status,
}

/// The entries in the order they are numbered: the install entries first,
/// then the uninstall entries in the same order, then the global actions.
fn choices() -> Vec<Choice> {
    let mut entries: Vec<Choice> = Vec::new();
    for module in modules::MODULES {
        entries.push(Choice::Module(module.id, Action::Install));
    }
    for module in modules::MODULES {
        entries.push(Choice::Module(module.id, Action::Uninstall));
    }
    entries.push(Choice::All(Action::Install));
    entries.push(Choice::All(Action::Uninstall));
    entries.push(Choice::Status);
    entries
}

/// Print the menu. The numbering matches the entries the choices are built
/// in, so the number in front of a line is the number the reader types.
fn show_menu() {
    header("Omarchy 自訂設定工具箱");
    println!();

    let mut last_category = "";
    for (index, module) in modules::MODULES.iter().enumerate() {
        if module.category != last_category {
            println!();
            println!("{}▼ {}{}", BLUE, module.category, NC);
            last_category = module.category;
        }
        println!("  {}{}{}. {}", GREEN, index + 1, NC, module.description);
    }

    println!();
    println!("{}▼ 還原設定{}", BLUE, NC);
    let offset = modules::MODULES.len();
    for (index, module) in modules::MODULES.iter().enumerate() {
        println!(
            "  {}{}{}. 還原 {}",
            GREEN,
            offset + index + 1,
            NC,
            module.description
        );
    }

    println!();
    println!("{}▼ 全域動作{}", BLUE, NC);
    let global = offset * 2 + 1;
    println!("  {}{}{}. 安裝所有設定", GREEN, global, NC);
    println!("  {}{}{}. 還原所有設定", GREEN, global + 1, NC);
    println!("  {}{}{}. 顯示所有設定狀態", GREEN, global + 2, NC);
    println!("  {}0{}. 離開", GREEN, NC);
    println!();
}

/// Read one line. None means the input ended, which ends the menu.
fn read_line(prompt: &str) -> Option<String> {
    print!("{prompt}");
    let _ = std::io::stdout().flush();
    let mut buffer = String::new();
    match std::io::stdin().lock().read_line(&mut buffer) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(buffer.trim().to_string()),
    }
}

/// Run the menu until the reader leaves or the input ends.
pub fn run() -> ExitCode {
    if !std::io::stdin().is_terminal() {
        // Nobody can answer the prompt. Showing the modules is more useful
        // than waiting for a line that will never come.
        crate::print_module_list();
        return ExitCode::SUCCESS;
    }

    let entries = choices();
    loop {
        show_menu();

        let Some(choice) = read_line(&format!("請選擇 [0-{}]: ", entries.len())) else {
            println!();
            return ExitCode::SUCCESS;
        };

        if choice == "0" {
            info("再見！");
            return ExitCode::SUCCESS;
        }

        let index = match choice.parse::<usize>() {
            Ok(number) if number >= 1 && number <= entries.len() => number,
            _ => {
                error(&format!("無效選項: {choice}"));
                continue;
            }
        };

        match &entries[index - 1] {
            Choice::Module(id, action) => {
                let mut font_options = fonts::Options::default();
                if let Err(message) = run_module(
                    id,
                    *action,
                    &mut font_options,
                    &input::Options::default(),
                    false,
                ) {
                    error(&message);
                }
            }
            Choice::All(Action::Install) => {
                let mut font_options = fonts::Options::default();
                let _ = crate::install_all(&mut font_options, &input::Options::default());
            }
            Choice::All(Action::Uninstall) => {
                let mut font_options = fonts::Options::default();
                let _ = crate::uninstall_all(&mut font_options, &input::Options::default());
            }
            Choice::All(_) => {}
            Choice::Status => {
                crate::show_all_status(&fonts::Options::default(), &input::Options::default());
            }
        }

        if read_line("按 Enter 繼續...").is_none() {
            println!();
            return ExitCode::SUCCESS;
        }
        println!();
    }
}
