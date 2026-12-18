//! Console output.
//!
//! Two things can read the output: the terminal, and the GUI. The GUI runs
//! the setup steps on a worker thread and shows their output in a log pane, so
//! every message is also pushed to a channel when a sink is installed.

use std::io::IsTerminal;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Mutex;

pub const RED: &str = "\x1b[0;31m";
pub const GREEN: &str = "\x1b[0;32m";
pub const YELLOW: &str = "\x1b[1;33m";
pub const BLUE: &str = "\x1b[0;34m";
pub const CYAN: &str = "\x1b[0;36m";
pub const NC: &str = "\x1b[0m";

const RULE: &str = "========================================";

static COLOR: AtomicBool = AtomicBool::new(false);
static SINK: Mutex<Option<Sender<String>>> = Mutex::new(None);

/// Enable or disable ANSI colors. Colors are off unless the caller turns them
/// on, so redirected output stays free of escape sequences.
pub fn set_color(enabled: bool) {
    COLOR.store(enabled, Ordering::Relaxed);
}

pub fn color_enabled() -> bool {
    COLOR.load(Ordering::Relaxed)
}

/// True when standard output is a terminal, so colors are useful.
pub fn stdout_is_terminal() -> bool {
    std::io::stdout().is_terminal()
}

/// Send every message to a channel as well as to the terminal.
pub fn set_sink(sender: Sender<String>) {
    if let Ok(mut guard) = SINK.lock() {
        *guard = Some(sender);
    }
}

/// Stop sending messages to the channel.
pub fn clear_sink() {
    if let Ok(mut guard) = SINK.lock() {
        *guard = None;
    }
}

fn paint(code: &'static str) -> &'static str {
    if color_enabled() {
        code
    } else {
        ""
    }
}

fn emit(tag: &str, color: &'static str, message: &str, to_stderr: bool) {
    let plain = format!("[{tag}] {message}");
    if let Ok(guard) = SINK.lock() {
        if let Some(sender) = guard.as_ref() {
            let _ = sender.send(plain);
        }
    }
    if to_stderr {
        eprintln!("{}[{}]{} {}", paint(color), tag, paint(NC), message);
    } else {
        println!("{}[{}]{} {}", paint(color), tag, paint(NC), message);
    }
}

pub fn info(message: &str) {
    emit("INFO", GREEN, message, false);
}

pub fn warn(message: &str) {
    emit("WARN", YELLOW, message, false);
}

/// Errors go to stderr. The bash version printed them to stdout, which meant a
/// failing run looked like a successful one to anything reading the pipe.
pub fn error(message: &str) {
    emit("ERROR", RED, message, true);
}

pub fn detail(message: &str) {
    emit("DETAIL", BLUE, message, false);
}

pub fn header(title: &str) {
    if let Ok(guard) = SINK.lock() {
        if let Some(sender) = guard.as_ref() {
            let _ = sender.send(format!("=== {title} ==="));
        }
    }
    println!("{}", paint(CYAN));
    println!("{}{}{}", paint(CYAN), RULE, paint(NC));
    println!("{}{}{}", paint(CYAN), title, paint(NC));
    println!("{}{}{}", paint(CYAN), RULE, paint(NC));
}
