//! The floating window rule for the graphical front-end.
//!
//! A tiled window takes a slot in the workspace and pushes everything else
//! around. The toolkit's own window is a dialog-sized tool, so it floats and
//! centres instead. Hyprland applies the rule from the user config, which
//! lives in ~/.config/hypr/hyprland.lua.

use std::path::PathBuf;

use crate::cmd;
use crate::log::{detail, info, warn};
use crate::marker::{has_block, strip_block, StripOutcome};
use crate::paths;
use crate::snapshot::{cleanup_state_dir, restore_original, snapshot_original};
use crate::Result;

/// The Wayland app id of the window. Hyprland matches window rules on it.
pub const APP_ID: &str = "omarchy-custom-settings";

pub const BEGIN_MARKER: &str = "-- BEGIN floating window (setup-window-float)";
pub const END_MARKER: &str = "-- END floating window (setup-window-float)";

const LUA_BLOCK: &str = r##"
-- BEGIN floating window (setup-window-float)
-- OCS 圖形介面（ocs-gui / AppImage）以 floating 視窗開啟：
-- 唔佔用 workspace 嘅 tile 版位，亦唔會推走其他視窗。
o.window("^omarchy-custom-settings$", { float = true, center = true })
-- END floating window (setup-window-float)
"##;

fn hyprland_lua() -> PathBuf {
    paths::hypr_dir().join("hyprland.lua")
}

fn state_dir() -> PathBuf {
    paths::module_state_dir("setup-window-float")
}

/// Is the rule already in the config?
pub fn is_installed() -> bool {
    has_block(&hyprland_lua(), BEGIN_MARKER)
}

/// Write the rule into the Hyprland config.
pub fn setup_window_float() -> Result<()> {
    info("檢查 floating 視窗規則...");

    if is_installed() {
        info("floating 視窗規則已設定，跳過");
        return Ok(());
    }

    info("設定 floating 視窗規則...");
    let target = hyprland_lua();
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if !target.exists() {
        warn(&format!(
            "找不到 {}（似乎唔係 Omarchy v4），會建立新檔",
            target.display()
        ));
    }

    snapshot_original(&state_dir(), &target, "hyprland-lua")?;

    let mut content = std::fs::read_to_string(&target).unwrap_or_default();
    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    content.push_str(LUA_BLOCK);
    crate::write_atomic(&target, &content)?;

    detail("hyprland.lua 區塊已加入:");
    for line in LUA_BLOCK.lines() {
        detail(&format!("  {line}"));
    }

    info("floating 視窗規則完成");

    if cmd::exists("hyprctl") {
        cmd::run("hyprctl", &["reload"]);
        let errors = cmd::capture("hyprctl", &["configerrors"]).unwrap_or_default();
        if errors.trim().is_empty() {
            detail("hyprctl configerrors: 無錯誤");
        } else {
            warn("Hyprland 設定有錯誤:");
            for line in errors.lines() {
                println!("  {line}");
            }
        }
    }
    Ok(())
}

/// Remove the rule and restore the config.
pub fn uninstall() -> Result<()> {
    info("開始還原 floating 視窗規則...");

    let target = hyprland_lua();
    match strip_block(&target, BEGIN_MARKER, END_MARKER)? {
        StripOutcome::Truncated => {
            warn(&format!(
                "找不到結束標記，已刪至檔尾；請檢查 {}",
                target.display()
            ));
        }
        StripOutcome::NotFound | StripOutcome::Removed => {}
    }
    restore_original(&state_dir(), &target, "hyprland-lua")?;
    cleanup_state_dir(&state_dir())?;

    if cmd::exists("hyprctl") {
        cmd::run("hyprctl", &["reload"]);
    }
    info("floating 視窗規則已還原！");
    Ok(())
}

/// Print the current state.
pub fn show_status() {
    if is_installed() {
        info("floating 視窗規則已設定");
    } else {
        info("floating 視窗規則未設定");
    }
}
