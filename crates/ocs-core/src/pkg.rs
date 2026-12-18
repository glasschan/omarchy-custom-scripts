//! Package management, ported from install_package in lib/common.sh.

use crate::cmd;
use crate::log::{detail, error, info, warn};
use crate::Result;

/// How a privileged step should ask for authorization.
///
/// The bash scripts always ran paru / yay / sudo pacman, which means a
/// password prompt on the terminal. A GUI has no terminal, so it asks polkit
/// instead and lets the desktop draw the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Privilege {
    /// Terminal: paru, then yay, then sudo pacman.
    Terminal,
    /// Desktop: pkexec pacman, falling back to the terminal chain.
    Desktop,
}

/// Is the package installed according to pacman?
pub fn check_package(package: &str) -> bool {
    cmd::succeeded("pacman", &["-Q", package])
}

/// Install a package, returning whether the install succeeded.
pub fn install_package(package: &str, privilege: Privilege) -> bool {
    if check_package(package) {
        info(&format!("{package} 已安裝，跳過"));
        return true;
    }

    info(&format!("正在安裝 {package}..."));

    if privilege == Privilege::Desktop && cmd::exists("pkexec") {
        if cmd::succeeded("pkexec", &["pacman", "-S", "--noconfirm", package]) {
            return true;
        }
        warn("pkexec 安裝失敗，改用終端方式");
    }

    for helper in ["paru", "yay"] {
        if cmd::exists(helper) {
            if cmd::succeeded(helper, &["-S", "--noconfirm", package]) {
                return true;
            }
            warn(&format!("{helper} 安裝 {package} 失敗"));
        }
    }

    if cmd::succeeded("sudo", &["pacman", "-S", "--noconfirm", package]) {
        return true;
    }

    error(&format!("安裝 {package} 失敗"));
    detail(&format!("請手動執行: sudo pacman -S --noconfirm {package}"));
    false
}

/// Report a missing external tool without pretending the step succeeded.
pub fn require_tool(tool: &str, hint: &str) -> Result<()> {
    if cmd::exists(tool) {
        return Ok(());
    }
    Err(crate::Error::msg(format!("找不到 {tool}，{hint}")))
}
