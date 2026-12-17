//! Keyboard and touchpad tuning for Hyprland.
//!
//! Ported from setup-macos-input.sh. The Lua block is written verbatim into
//! ~/.config/hypr/input.lua between marker comments, and the uninstall removes
//! only that span.

use std::path::PathBuf;

use crate::cmd;
use crate::log::{detail, info, warn};
use crate::marker::{has_block, strip_block, StripOutcome};
use crate::paths;
use crate::snapshot::{cleanup_state_dir, restore_original, snapshot_original};
use crate::Result;

pub const BEGIN_MARKER: &str = "-- BEGIN macOS input settings (setup-macos-input.sh)";
pub const END_MARKER: &str = "-- END macOS input settings (setup-macos-input.sh)";

/// The block appended to input.lua, byte for byte the heredoc of the bash
/// script. The leading newline separates it from whatever was there before.
const LUA_BLOCK: &str = r##"
-- BEGIN macOS input settings (setup-macos-input.sh)
-- 鍵盤 / 觸控板微調。
-- kb_options 覆蓋 v4 預設：v4 新加 shift:both_capslock_cancel 會令 rime
-- 「單獨撳右 Shift 切中英文」失效（XKB 層干擾 alone-Shift 偵測），
-- v3 用 compose:caps 冇問題，故還原 v3 值。
-- (v4 預設 terminal 捲動規則已含 Alacritty|kitty|foot 1.5 / ghostty 0.2，
--  無需在此重複設定)。
hl.config({
  input = {
    -- 還原 v3 鍵盤選項：移除 v4 嘅 shift:both_capslock_cancel（會破壞 rime 右 Shift 切換）
    kb_options = "compose:caps",

    -- 鍵盤重複速度
    repeat_rate = 60,
    repeat_delay = 200,

    -- 滑鼠設定
    natural_scroll = true,

    -- 登入時 NumLock 預設開啟
    numlock_by_default = true,

    touchpad = {
      -- 觸控板設定
      natural_scroll = true,
      tap_to_click = true,
      clickfinger_behavior = true,
      disable_while_typing = true,
      scroll_factor = 0.7,
    },
  },
})
-- END macOS input settings (setup-macos-input.sh)
"##;

fn input_lua() -> PathBuf {
    paths::hypr_dir().join("input.lua")
}

fn state_dir() -> PathBuf {
    paths::module_state_dir("setup-macos-input")
}

/// Is the block already in the config?
pub fn check_macos_input() -> bool {
    has_block(&input_lua(), BEGIN_MARKER)
}

/// Reload Hyprland and report what it actually applied.
fn reload_and_verify() {
    let errors = cmd::capture("hyprctl", &["configerrors"]).unwrap_or_default();
    if !errors.trim().is_empty() {
        warn("Hyprland 設定有錯誤:");
        for line in errors.lines() {
            println!("  {line}");
        }
    } else {
        detail("hyprctl configerrors: 無錯誤");
    }

    info("實際生效值:");
    const KEYS: [&str; 10] = [
        "input:kb_options",
        "input:repeat_rate",
        "input:repeat_delay",
        "input:natural_scroll",
        "input:numlock_by_default",
        "input:touchpad:natural_scroll",
        "input:touchpad:tap_to_click",
        "input:touchpad:clickfinger_behavior",
        "input:touchpad:disable_while_typing",
        "input:touchpad:scroll_factor",
    ];
    for key in KEYS {
        let Some(output) = cmd::capture("hyprctl", &["getoption", key]) else {
            continue;
        };
        let first = output.lines().next().unwrap_or("").trim();
        // hyprctl prints "keyword: value"; strip the prefix.
        let value = match first.split_once(':') {
            Some((_, rest)) => rest.trim(),
            None => first,
        };
        if !value.is_empty() {
            println!("  {:<42} {}", key, value);
        }
    }
}

/// Write the block into input.lua.
pub fn setup_macos_input(force: bool) -> Result<()> {
    info("檢查鍵盤 / 觸控板設定...");

    if !force && check_macos_input() {
        info("鍵盤 / 觸控板設定已套用，跳過");
        return Ok(());
    }

    info("設定鍵盤 / 觸控板...");
    let target = input_lua();
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if !target.exists() {
        warn(&format!(
            "找不到 {}（似乎唔係 Omarchy v4），會建立新檔",
            target.display()
        ));
    }

    // Record the original before the first change, so the uninstall can put
    // it back exactly as it was.
    snapshot_original(&state_dir(), &target, "input-lua")?;

    // A forced run replaces the block; the removal is bounded, so content the
    // user appended after the block survives.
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

    detail("input.lua 區塊已加入:");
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

    info("鍵盤 / 觸控板設定完成");

    if cmd::exists("hyprctl") {
        cmd::run("hyprctl", &["reload"]);
        reload_and_verify();
    }
    Ok(())
}

/// Remove the block and restore the original file.
pub fn uninstall() -> Result<()> {
    info("開始還原鍵盤 / 觸控板設定...");

    let target = input_lua();
    match strip_block(&target, BEGIN_MARKER, END_MARKER)? {
        StripOutcome::Truncated => {
            warn(&format!(
                "找不到結束標記，已刪至檔尾；請檢查 {}",
                target.display()
            ));
        }
        StripOutcome::NotFound | StripOutcome::Removed => {}
    }
    restore_original(&state_dir(), &target, "input-lua")?;
    cleanup_state_dir(&state_dir())?;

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

    info("鍵盤 / 觸控板設定已還原！");
    Ok(())
}

/// Print the current state.
pub fn show_status() {
    let target = input_lua();
    if check_macos_input() {
        info("鍵盤 / 觸控板設定已套用");
    } else if target.exists() {
        info("鍵盤 / 觸控板設定未套用");
    } else {
        info(&format!("找不到 {}", target.display()));
    }
}
