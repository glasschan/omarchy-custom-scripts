//! Install and uninstall pairing, ported from snapshot_original,
//! restore_original and cleanup_state_dir in lib/common.sh.
//!
//! The contract is strict: a snapshot is taken the first time a file is
//! changed, never overwritten afterwards, and the uninstall restores the file
//! to the exact bytes that were there before the first install. A file that
//! did not exist before the install must not exist after the uninstall.

use std::path::Path;

use crate::log::{detail, info};
use crate::Result;

/// Record the pre-install state of a file under the state directory.
///
/// An existing snapshot is never replaced: repeating the install must keep
/// pointing at the original state, not at the state produced by the previous
/// run.
pub fn snapshot_original(state_dir: &Path, file: &Path, name: &str) -> Result<()> {
    let snapshot = state_dir.join(name);
    let absent_marker = state_dir.join(format!("{name}.absent"));

    if snapshot.exists() || absent_marker.exists() {
        detail(&format!("已有 {name} 原狀快照，保留最原始版本"));
        return Ok(());
    }

    std::fs::create_dir_all(state_dir)?;
    if file.exists() {
        std::fs::copy(file, &snapshot)?;
        detail(&format!("已記錄 {} 原狀", file.display()));
    } else {
        std::fs::File::create(&absent_marker)?;
        detail(&format!("已記錄 {} 原本不存在", file.display()));
    }
    Ok(())
}

/// Restore what snapshot_original recorded.
///
/// No snapshot means the install never touched the file, so this is a no-op.
pub fn restore_original(state_dir: &Path, file: &Path, name: &str) -> Result<()> {
    let snapshot = state_dir.join(name);
    let absent_marker = state_dir.join(format!("{name}.absent"));

    if snapshot.exists() {
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&snapshot, file)?;
        info(&format!("已還原 {} 原狀", file.display()));
    } else if absent_marker.exists() {
        std::fs::remove_file(file).ok();
        info(&format!(
            "已移除 {}（原本不存在，不留空殼）",
            file.display()
        ));
    } else {
        info(&format!("{} 安裝時未被修改，跳過還原", file.display()));
    }
    Ok(())
}

/// Remove the snapshot directory once the state has been restored.
///
/// The parent directory is removed too, but only when it is empty, so other
/// modules keep their snapshots.
pub fn cleanup_state_dir(state_dir: &Path) -> Result<()> {
    if state_dir.exists() {
        std::fs::remove_dir_all(state_dir)?;
        if let Some(parent) = state_dir.parent() {
            let _ = std::fs::remove_dir(parent);
        }
    }
    Ok(())
}
