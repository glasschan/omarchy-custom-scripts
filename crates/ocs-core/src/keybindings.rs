//! The clipboard manager shortcut for Hyprland.
//!
//! Ported from setup-keybindings.sh. Screenshot, recording and OCR stay with
//! OmaSwiss; only the clipboard binding is written here.

use std::path::PathBuf;

use crate::cmd;
use crate::log::{detail, info, warn};
use crate::marker::{has_block, strip_block, StripOutcome};
use crate::paths;
use crate::snapshot::{cleanup_state_dir, restore_original, snapshot_original};
use crate::Result;

pub const BEGIN_MARKER: &str = "-- BEGIN custom keybindings (setup-keybindings.sh)";
pub const END_MARKER: &str = "-- END custom keybindings (setup-keybindings.sh)";

const LUA_BLOCK: &str = r##"
-- BEGIN custom keybindings (setup-keybindings.sh)
-- Clipboard manager (Omarchy v4 內建剪貼簿，取代 v3 walker + elephant；
-- 另有 Omarchy 預設 SUPER+CTRL+V)
o.bind("CTRL + grave", "Clipboard manager", "omarchy-shell shell toggle omarchy.clipboard")
-- END custom keybindings (setup-keybindings.sh)
"##;

fn bindings_lua() -> PathBuf {
    paths::hypr_dir().join("bindings.lua")
}

fn state_dir() -> PathBuf {
    paths::module_state_dir("setup-keybindings")
}

/// Is the block already in the config?
pub fn is_installed() -> bool {
    has_block(&bindings_lua(), BEGIN_MARKER)
}

/// Reload Hyprland and report any config errors.
fn reload_and_verify() {
    if !cmd::exists("hyprctl") {
        return;
    }

    info("重新載入 Hyprland 設定...");
    if cmd::succeeded("hyprctl", &["reload"]) {
        info("Hyprland 設定已重新載入");
    } else {
        warn("無法重新載入 Hyprland，請重新登入");
    }

    let errors = cmd::capture("hyprctl", &["configerrors"]).unwrap_or_default();
    if !errors.trim().is_empty() {
        warn("Hyprland 設定有錯誤:");
        for line in errors.lines() {
            println!("  {line}");
        }
    } else {
        detail("hyprctl configerrors: 無錯誤");
    }
}

/// Append the block to bindings.lua.
pub fn setup_hypr_keybindings(force: bool) -> Result<()> {
    info("附加自訂快捷鍵到 ~/.config/hypr/bindings.lua...");

    if is_installed() && !force {
        info("自訂快捷鍵已附加，跳過");
        return Ok(());
    }

    let target = bindings_lua();
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if !target.exists() {
        warn(&format!(
            "找不到 {}（似乎唔係 Omarchy v4），會建立新檔",
            target.display()
        ));
    }

    snapshot_original(&state_dir(), &target, "bindings-lua")?;

    // A forced run rewrites the block from scratch.
    match strip_block(&target, BEGIN_MARKER, END_MARKER)? {
        StripOutcome::Truncated => {
            warn(&format!(
                "找不到結束標記，已刪至檔尾；請檢查 {}",
                target.display()
            ));
        }
        StripOutcome::NotFound | StripOutcome::Removed => {}
    }

    let mut content = std::fs::read_to_string(&target).unwrap_or_default();
    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    content.push_str(LUA_BLOCK);
    crate::write_atomic(&target, &content)?;

    detail("bindings.lua 區塊已加入:");
    if let Ok(current) = std::fs::read_to_string(&target) {
        let mut inside = false;
        for line in current.lines() {
            if line.contains(BEGIN_MARKER) {
                inside = true;
            }
            if inside {
                detail(&format!("  {line}"));
            }
            if line.contains(END_MARKER) {
                break;
            }
        }
    }

    info("自訂快捷鍵已附加");
    reload_and_verify();
    Ok(())
}

/// Remove the block and restore the original file.
pub fn uninstall() -> Result<()> {
    info("開始還原自訂快捷鍵...");

    let target = bindings_lua();
    match strip_block(&target, BEGIN_MARKER, END_MARKER)? {
        StripOutcome::Truncated => {
            warn(&format!(
                "找不到結束標記，已刪至檔尾；請檢查 {}",
                target.display()
            ));
        }
        StripOutcome::NotFound | StripOutcome::Removed => {}
    }
    restore_original(&state_dir(), &target, "bindings-lua")?;
    cleanup_state_dir(&state_dir())?;

    reload_and_verify();
    info("自訂快捷鍵已還原！");
    Ok(())
}

/// Print the current state.
pub fn show_status() {
    if is_installed() {
        info("剪貼簿管理員快捷鍵已設定");
    } else {
        info("剪貼簿管理員快捷鍵未設定");
    }
}
