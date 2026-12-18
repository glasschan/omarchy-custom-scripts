//! Well-known locations. Every path is derived from HOME so the toolkit
//! follows the user whose session it runs in, exactly like the bash scripts.

use std::path::PathBuf;

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub fn config_dir() -> PathBuf {
    home().join(".config")
}

pub fn local_share() -> PathBuf {
    home().join(".local/share")
}

/// Root of the snapshot tree shared with the bash scripts.
pub fn state_root() -> PathBuf {
    home().join(".local/state/omarchy-custom-scripts")
}

/// Snapshot directory for one script-equivalent module.
pub fn module_state_dir(module: &str) -> PathBuf {
    state_root().join(module)
}

pub fn font_dir() -> PathBuf {
    local_share().join("fonts")
}

pub fn rime_dir() -> PathBuf {
    local_share().join("fcitx5/rime")
}

pub fn fcitx5_dir() -> PathBuf {
    config_dir().join("fcitx5")
}

pub fn hypr_dir() -> PathBuf {
    config_dir().join("hypr")
}

pub fn fontconfig_dir() -> PathBuf {
    config_dir().join("fontconfig")
}

/// Directory holding the bundled font files.
///
/// The fonts are shipped next to the executable instead of being compiled into
/// it: the two files are 20 MB and 22 MB, and the CLI never needs them loaded.
/// Lookup order is the explicit override, then the AppImage layout, then the
/// source checkout.
pub fn bundled_fonts_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("OCS_FONTS_DIR") {
        return PathBuf::from(dir);
    }

    if let Ok(exe) = std::env::current_exe() {
        let mut candidates = Vec::new();
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("fonts"));
            candidates.push(dir.join("../share/ocs/fonts"));
            candidates.push(dir.join("../lib/ocs/fonts"));
        }
        // Walk up looking for a source checkout: <repo>/fonts.
        let mut current = exe.parent();
        while let Some(dir) = current {
            candidates.push(dir.join("fonts"));
            current = dir.parent();
        }
        for candidate in candidates {
            if candidate.join("MiSansVF.ttf").is_file() {
                return candidate;
            }
        }
    }

    PathBuf::from("fonts")
}
