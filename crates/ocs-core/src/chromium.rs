//! Chromium and Electron device scale factor.
//!
//! Ported from setup-chromium-scale.sh.

use std::path::PathBuf;

use crate::cmd;
use crate::log::{detail, info};
use crate::paths;
use crate::snapshot::{cleanup_state_dir, restore_original, snapshot_original};
use crate::Result;

const SCALE_FLAG: &str = "--force-device-scale-factor=1";

/// The flag file written when nothing exists yet.
const DEFAULT_FLAGS: &str = "--ozone-platform=wayland
--force-device-scale-factor=1
--ozone-platform-hint=wayland
--enable-features=TouchpadOverscrollHistoryNavigation
";

fn flags_file() -> PathBuf {
    paths::config_dir().join("chromium-flags.conf")
}

fn state_dir() -> PathBuf {
    paths::module_state_dir("setup-chromium-scale")
}

/// The flag file this module owns.
pub fn flags_path() -> PathBuf {
    flags_file()
}

/// Is the scale factor already exactly 1? A value of 1.25 does not count.
pub fn check_chromium_scale() -> bool {
    match std::fs::read_to_string(flags_file()) {
        Ok(content) => content.lines().any(|line| line == SCALE_FLAG),
        Err(_) => false,
    }
}

/// Apply the scale factor, preserving every other flag.
pub fn setup_chromium() -> Result<()> {
    info("檢查 Chromium 設定...");

    if check_chromium_scale() {
        info("Chromium scale factor 已設定為 1，跳過");
        return Ok(());
    }

    info("設定 Chromium scale factor 為 1...");

    let target = flags_file();
    snapshot_original(&state_dir(), &target, "chromium-flags")?;

    let current = std::fs::read_to_string(&target).unwrap_or_default();
    if target.exists() {
        if current.lines().any(|line| {
            line.trim_start()
                .starts_with("--force-device-scale-factor=")
        }) {
            // Replace the old value in place; every other flag stays as it was.
            let updated: String = current
                .lines()
                .map(|line| {
                    if line
                        .trim_start()
                        .starts_with("--force-device-scale-factor=")
                    {
                        SCALE_FLAG
                    } else {
                        line
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            let updated = if current.ends_with('\n') {
                format!("{updated}\n")
            } else {
                updated
            };
            crate::write_atomic(&target, &updated)?;
            info(&format!("已將現有 scale flag 改成 {SCALE_FLAG}"));
        } else {
            // Append one line, adding the missing newline first so it does
            // not glue onto the previous flag.
            let mut updated = current.clone();
            if !updated.is_empty() && !updated.ends_with('\n') {
                updated.push('\n');
            }
            updated.push_str(SCALE_FLAG);
            updated.push('\n');
            crate::write_atomic(&target, &updated)?;
            info(&format!("已附加 {SCALE_FLAG}"));
        }
    } else {
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        crate::write_atomic(&target, DEFAULT_FLAGS)?;
        info(&format!("已建立 {} 同寫入預設 flags", target.display()));
    }

    detail(&format!("Chromium flags 檔案: {}", target.display()));
    detail("內容:");
    if let Ok(content) = std::fs::read_to_string(&target) {
        for line in content.lines() {
            detail(&format!("  {line}"));
        }
    }
    info("Chromium 設定完成");
    Ok(())
}

/// Restore the flag file from the snapshot.
pub fn reset_chromium() -> Result<()> {
    info("還原 Chromium 設定...");
    restore_original(&state_dir(), &flags_file(), "chromium-flags")?;
    cleanup_state_dir(&state_dir())?;
    info("Chromium 設定已還原！");
    Ok(())
}

/// Print the current state.
pub fn show_status() {
    let target = flags_file();
    if check_chromium_scale() {
        info("Chromium scale factor 已設定為 1");
    } else if target.exists() {
        info("Chromium scale factor 未設定為 1");
    } else {
        info("Chromium flags 檔案未建立");
    }
    if let Ok(content) = std::fs::read_to_string(&target) {
        detail(&format!("內容: {}", target.display()));
        for line in content.lines() {
            detail(&format!("  {line}"));
        }
    }
    let _ = cmd::exists("chromium");
}
