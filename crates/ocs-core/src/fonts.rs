//! Fonts, GTK settings and the fontconfig override.
//!
//! Ported from setup-fonts.sh. The generated fontconfig file is byte for byte
//! the file the bash script wrote, including the qual="first" rules that keep
//! fontconfig from hijacking named family lookups.

use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

use crate::cmd;
use crate::log::{detail, info, warn, CYAN, GREEN, NC, RED, YELLOW};
use crate::paths;
use crate::snapshot::{cleanup_state_dir, restore_original, snapshot_original};
use crate::Result;

pub const DEFAULT_FONT_NAME: &str = "MiSans VF";
pub const DEFAULT_FONT_SIZE: &str = "10";
pub const FONT_FAMILY_MISANS: &str = "MiSans VF";
pub const FONT_FAMILY_OPPOSANS: &str = "OPPO Sans 4.0";

const MISANS_URL: &str = "https://hyperos.mi.com/font-download/MiSans.zip";
const OPPOSANS_URL: &str =
    "https://openfs.oppomobile.com/open/oop/202412/05/0f155015fff7700fbbcef7fa2aad78dc.zip";

const GTK_FONT_KEYS: [&str; 3] = [
    "org.gnome.desktop.interface font-name",
    "org.gnome.desktop.interface document-font-name",
    "org.gnome.desktop.wm.preferences titlebar-font",
];

/// The fontconfig override, with $FONT_NAME substituted at write time.
const FONTCONFIG_TEMPLATE: &str = r##"<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <description>Generic sans / system-ui families point at $FONT_NAME (Electron, Chromium, web pages)</description>

  <!-- 50-omarchy.conf 將 generic sans-serif assign 做 Liberation Sans（binding=strong），
       本檔經 50-user.conf 喺佢之後載入；見到嘅第一個 family 係 Liberation Sans。
       stock fontconfig 就較少改寫，保留 sans-serif 作後備。 -->
  <match target="pattern">
    <test name="family" qual="first"><string>Liberation Sans</string></test>
    <edit name="family" mode="prepend_first" binding="strong"><string>$FONT_NAME</string></edit>
  </match>

  <match target="pattern">
    <test name="family" qual="first"><string>sans-serif</string></test>
    <edit name="family" mode="prepend_first" binding="strong"><string>$FONT_NAME</string></edit>
  </match>

  <match target="pattern">
    <test name="family" qual="first"><string>system-ui</string></test>
    <edit name="family" mode="prepend_first" binding="strong"><string>$FONT_NAME</string></edit>
  </match>

  <match target="pattern">
    <test name="family" qual="first"><string>ui-sans-serif</string></test>
    <edit name="family" mode="prepend_first" binding="strong"><string>$FONT_NAME</string></edit>
  </match>

  <match target="pattern">
    <test name="family" qual="first"><string>-apple-system</string></test>
    <edit name="family" mode="prepend_first" binding="strong"><string>$FONT_NAME</string></edit>
  </match>

  <match target="pattern">
    <test name="family" qual="first"><string>BlinkMacSystemFont</string></test>
    <edit name="family" mode="prepend_first" binding="strong"><string>$FONT_NAME</string></edit>
  </match>

  <!-- Han-script fallback 查詢（fontique / Rune 用 charset sample 今 = 0x4eca）：
       指定字體冇中文字時 fallback 去 GUI 字體；唔影響指定 family 查詢。 -->
  <match target="pattern">
    <test name="charset" qual="any"><charset><int>0x4eca</int></charset></test>
    <edit name="family" mode="prepend" binding="strong"><string>$FONT_NAME</string></edit>
  </match>

  <!-- $FONT_NAME 冇嘅字形（Nerd Font 圖示、emoji 等）補 fallback；monospace 唔郁，
       terminal 繼續用 JetBrainsMono Nerd Font。 -->
  <alias binding="same">
    <family>$FONT_NAME</family>
    <accept>
      <family>Noto Sans CJK HK</family>
      <family>Noto Sans CJK TC</family>
      <family>Noto Sans CJK SC</family>
      <family>Noto Sans CJK JP</family>
      <family>JetBrainsMono Nerd Font</family>
      <family>Noto Color Emoji</family>
    </accept>
  </alias>
</fontconfig>
"##;

/// Options that select what gets installed and which family the GUI uses.
#[derive(Debug, Clone)]
pub struct Options {
    /// Requested font ids: misans and/or opposans.
    pub fonts: Vec<String>,
    /// True once the user named the fonts explicitly.
    pub fonts_specified: bool,
    /// The GUI font choice: empty, misans, opposans or none.
    pub gui_font: String,
    /// The family in effect for this run.
    pub font_name: String,
    /// The size in effect for this run.
    pub font_size: String,
    /// The FONT_NAME environment value, when the user set one.
    pub env_font_name: Option<String>,
    /// The FONT_SIZE environment value, when the user set one.
    pub env_font_size: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        let env_font_name = std::env::var("FONT_NAME").ok().filter(|v| !v.is_empty());
        let env_font_size = std::env::var("FONT_SIZE").ok().filter(|v| !v.is_empty());
        let font_name = env_font_name
            .clone()
            .unwrap_or_else(|| DEFAULT_FONT_NAME.to_string());
        let font_size = env_font_size
            .clone()
            .unwrap_or_else(|| DEFAULT_FONT_SIZE.to_string());

        Options {
            fonts: Vec::new(),
            fonts_specified: false,
            gui_font: String::new(),
            font_name,
            font_size,
            env_font_name,
            env_font_size,
        }
    }
}

fn font_dir() -> PathBuf {
    paths::font_dir()
}

fn fontconfig_file() -> PathBuf {
    paths::fontconfig_dir().join("fonts.conf")
}

fn state_dir() -> PathBuf {
    paths::module_state_dir("setup-fonts")
}

/// The GTK interface font as it is set right now.
pub fn gtk_font_value() -> String {
    gsettings_get("org.gnome.desktop.interface font-name")
        .map(|value| value.replace('\'', ""))
        .unwrap_or_default()
}

/// The fontconfig file this module owns.
pub fn fontconfig_path() -> PathBuf {
    fontconfig_file()
}

fn installed_fonts_file() -> PathBuf {
    state_dir().join("installed-fonts")
}

/// The fontconfig file the current family would produce.
pub fn fontconfig_config(font_name: &str) -> String {
    FONTCONFIG_TEMPLATE.replace("$FONT_NAME", font_name)
}

/// Is the family present in the font cache? The bash version matched a
/// substring of fc-list output, so the check stays a substring match.
pub fn check_font_installed(family: &str) -> bool {
    let Some(list) = cmd::capture("fc-list", &[]) else {
        return false;
    };
    list.to_lowercase().contains(&family.to_lowercase())
}

pub fn gsettings_get(key: &str) -> Option<String> {
    let mut parts = key.split(' ');
    let schema = parts.next()?;
    let name = parts.next()?;
    cmd::capture("gsettings", &["get", schema, name]).map(|v| v.trim().to_string())
}

fn gsettings_set(key: &str, value: &str) -> bool {
    let mut parts = key.split(' ');
    let schema = parts.next().unwrap_or_default();
    let name = parts.next().unwrap_or_default();
    cmd::succeeded("gsettings", &["set", schema, name, value])
}

/// Is the GTK interface font already the expected one?
pub fn check_gtk_font(expected: &str) -> bool {
    match gsettings_get("org.gnome.desktop.interface font-name") {
        Some(current) => current.replace('\'', "") == expected,
        None => false,
    }
}

fn record_installed_font(name: &str) -> Result<()> {
    let dir = state_dir();
    std::fs::create_dir_all(&dir)?;
    let record = installed_fonts_file();

    let mut names: Vec<String> = std::fs::read_to_string(&record)
        .unwrap_or_default()
        .lines()
        .map(|line| line.to_string())
        .collect();
    if !names.iter().any(|line| line == name) {
        names.push(name.to_string());
    }
    let mut body = names.join("\n");
    if !body.is_empty() {
        body.push('\n');
    }
    std::fs::write(&record, body)?;
    Ok(())
}

fn install_local_font(id: &str) -> bool {
    let (file_name, _) = match id {
        "misans" => ("MiSansVF.ttf", ()),
        "opposans" => ("OPPO Sans 4.0.ttf", ()),
        _ => return false,
    };

    let source = paths::bundled_fonts_dir().join(file_name);
    if !source.is_file() {
        return false;
    }

    let dir = font_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return false;
    }
    let target = dir.join(file_name);
    if target.exists() {
        detail(&format!("字體已存在，保留原檔: {}", target.display()));
    } else {
        if std::fs::copy(&source, &target).is_err() {
            return false;
        }
        let _ = record_installed_font(file_name);
    }
    detail(&format!("已安裝內建字體: {}", target.display()));
    true
}

/// Find a file with any of the given names in a directory tree.
fn find_named(root: &Path, names: &[&str]) -> Option<PathBuf> {
    let entries = std::fs::read_dir(root).ok()?;
    let mut directories = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            directories.push(path);
        } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if names.contains(&name) {
                return Some(path);
            }
        }
    }
    for directory in directories {
        if let Some(found) = find_named(&directory, names) {
            return Some(found);
        }
    }
    None
}

fn download_font(url: &str, file_names: &[&str], label: &str) -> bool {
    info(&format!("下載 {label} 字體..."));

    let temp_dir = std::env::temp_dir().join(format!("ocs-font-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    if std::fs::create_dir_all(&temp_dir).is_err() {
        warn(&format!("下載 {label} 失敗"));
        return false;
    }

    let zip = temp_dir.join("font.zip");
    let downloaded = cmd::run("curl", &["-L", "-o", &zip.to_string_lossy(), url])
        .map(|status| status.success())
        .unwrap_or(false);
    if !downloaded {
        let _ = std::fs::remove_dir_all(&temp_dir);
        warn(&format!("下載 {label} 失敗"));
        return false;
    }

    info(&format!("解壓 {label}..."));
    let unzipped = cmd::run(
        "unzip",
        &[
            "-q",
            &zip.to_string_lossy(),
            "-d",
            &temp_dir.to_string_lossy(),
        ],
    )
    .map(|status| status.success())
    .unwrap_or(false);
    if !unzipped {
        let _ = std::fs::remove_dir_all(&temp_dir);
        warn(&format!("解壓 {label} 失敗"));
        return false;
    }

    let Some(found) = find_named(&temp_dir, file_names) else {
        let _ = std::fs::remove_dir_all(&temp_dir);
        warn(&format!("找不到 {}", file_names.join(" / ")));
        return false;
    };

    let Some(base) = found.file_name().and_then(|n| n.to_str()) else {
        let _ = std::fs::remove_dir_all(&temp_dir);
        return false;
    };

    let dir = font_dir();
    let _ = std::fs::create_dir_all(&dir);
    let target = dir.join(base);
    if target.exists() {
        detail(&format!("字體已存在，保留原檔: {}", target.display()));
    } else {
        if std::fs::copy(&found, &target).is_err() {
            let _ = std::fs::remove_dir_all(&temp_dir);
            return false;
        }
        let _ = record_installed_font(base);
    }
    let _ = std::fs::remove_dir_all(&temp_dir);

    detail(&format!("已安裝: {}", target.display()));
    info(&format!("{label} 安裝完成"));
    true
}

fn update_font_cache() {
    info("更新字體快取...");
    cmd::run("fc-cache", &["-fv", &font_dir().to_string_lossy()]);
    info("字體快取更新完成");
}

/// Install the requested fonts, falling back to a download when the bundled
/// copy is missing.
pub fn auto_download_fonts(options: &Options) {
    let mut need_update = false;

    let selected: Vec<String> = if options.fonts.is_empty() {
        vec!["misans".to_string(), "opposans".to_string()]
    } else {
        options.fonts.clone()
    };

    for id in &selected {
        match id.as_str() {
            "misans" => {
                if check_font_installed("MiSans") {
                    info("MiSans 已安裝，跳過下載");
                } else if install_local_font("misans") {
                    need_update = true;
                } else {
                    download_font(MISANS_URL, &["MiSansVF.ttf", "MiSans-VF.ttf"], "MiSans");
                    need_update = true;
                }
            }
            "opposans" => {
                if check_font_installed("OPPO Sans") {
                    info("OPPO Sans 已安裝，跳過下載");
                } else if install_local_font("opposans") {
                    need_update = true;
                } else {
                    download_font(
                        OPPOSANS_URL,
                        &["OPPO Sans 4.0.ttf", "OPPOSans40.ttf"],
                        "OPPO Sans",
                    );
                    need_update = true;
                }
            }
            _ => {}
        }
    }

    if need_update {
        update_font_cache();
    }
}

fn is_tty() -> bool {
    std::io::stdin().is_terminal()
}

fn read_line(prompt: &str) -> String {
    print!("{prompt}");
    let _ = std::io::stdout().flush();
    let mut buffer = String::new();
    match std::io::stdin().lock().read_line(&mut buffer) {
        Ok(0) | Err(_) => String::new(),
        Ok(_) => buffer.trim_end_matches(['\n', '\r']).to_string(),
    }
}

fn prompt_font_family() -> String {
    let mut misans_note = String::new();
    let mut oppo_note = String::new();
    if !check_font_installed(DEFAULT_FONT_NAME) {
        misans_note = "（未安裝）".to_string();
    }
    if !check_font_installed(FONT_FAMILY_OPPOSANS) {
        oppo_note = "（未安裝）".to_string();
    }
    println!("偵測到嘅字體 family（fc-list）:");
    println!("  1) {DEFAULT_FONT_NAME}（預設）{misans_note}");
    println!("  2) {FONT_FAMILY_OPPOSANS}{oppo_note}");
    println!("  3) 其他（自行輸入 family 名稱）");

    loop {
        let choice = read_line("請選擇字體 family [1]: ");
        match choice.as_str() {
            "" | "1" => return DEFAULT_FONT_NAME.to_string(),
            "2" => return FONT_FAMILY_OPPOSANS.to_string(),
            "3" => {
                let typed = read_line(&format!("輸入 family 名稱 [{DEFAULT_FONT_NAME}]: "));
                return if typed.is_empty() {
                    DEFAULT_FONT_NAME.to_string()
                } else {
                    typed
                };
            }
            other => {
                if other.chars().all(|c| c.is_ascii_digit()) && !other.is_empty() {
                    warn(&format!("無效選項: {other}"));
                    continue;
                }
                return other.to_string();
            }
        }
    }
}

fn prompt_font_size() -> String {
    loop {
        let input = read_line(&format!("請輸入字體大小 (6-20) [{DEFAULT_FONT_SIZE}]: "));
        let input = if input.is_empty() {
            DEFAULT_FONT_SIZE.to_string()
        } else {
            input
        };
        if let Ok(value) = input.parse::<u32>() {
            if (6..=20).contains(&value) {
                return input;
            }
        }
        warn("字體大小要係 6 至 20 之間嘅整數");
    }
}

/// Decide which family and size this run uses.
///
/// Environment variables win, then an interactive prompt on a terminal, then
/// the defaults. A family that is not installed falls back to MiSans VF and
/// then to the system sans, and an empty family means no fontconfig file is
/// written at all.
pub fn choose_font_config(options: &mut Options) {
    let interactive = is_tty() && !options.fonts_specified && options.gui_font.is_empty();

    if !options.gui_font.is_empty() && options.gui_font != "none" {
        detail(&format!("使用 --gui-font: {}", options.font_name));
    } else if options.env_font_name.is_some() {
        detail(&format!("使用 FONT_NAME 環境變數: {}", options.font_name));
    } else if interactive {
        options.font_name = prompt_font_family();
    } else {
        options.font_name = DEFAULT_FONT_NAME.to_string();
    }

    if options.env_font_size.is_some() {
        detail(&format!("使用 FONT_SIZE 環境變數: {}", options.font_size));
    } else if interactive {
        options.font_size = prompt_font_size();
    } else {
        options.font_size = DEFAULT_FONT_SIZE.to_string();
    }

    if !interactive && options.env_font_name.is_none() && options.env_font_size.is_none() {
        info(&format!(
            "非互動模式，使用預設字體 {DEFAULT_FONT_NAME} {DEFAULT_FONT_SIZE}"
        ));
    }

    if !options.font_name.is_empty() && !check_font_installed(&options.font_name) {
        warn(&format!("{} 字體未安裝", options.font_name));
        if check_font_installed(DEFAULT_FONT_NAME) {
            options.font_name = DEFAULT_FONT_NAME.to_string();
            info(&format!("已改用 {}", options.font_name));
        } else {
            warn("MiSans VF 未安裝，改用系統 Sans");
            options.font_name = String::new();
        }
    }
}

fn snapshot_gtk_fonts() -> Result<()> {
    let dir = state_dir();
    let snapshot = dir.join("gtk-fonts");
    if snapshot.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(&dir)?;
    let mut body = String::new();
    for key in GTK_FONT_KEYS {
        let value = gsettings_get(key).unwrap_or_default();
        body.push_str(&format!("{key}|{value}\n"));
    }
    std::fs::write(&snapshot, body)?;
    detail("已記錄 GTK 字體原狀");
    Ok(())
}

/// Set the three GTK font keys.
pub fn setup_fonts(options: &mut Options) -> Result<()> {
    info("檢查字體設定...");

    auto_download_fonts(options);
    choose_font_config(options);

    let family = if options.font_name.is_empty() {
        "Sans".to_string()
    } else {
        options.font_name.clone()
    };
    let font_setting = format!("{family} {}", options.font_size);
    let font_bold = format!("{family} Bold {}", options.font_size);

    if check_gtk_font(&font_setting) {
        info(&format!("GTK 字體已設定為 {font_setting}，跳過"));
        return Ok(());
    }

    snapshot_gtk_fonts()?;
    info(&format!("設定 GTK 字體為 {font_setting}..."));
    gsettings_set("org.gnome.desktop.interface font-name", &font_setting);
    gsettings_set(
        "org.gnome.desktop.interface document-font-name",
        &font_setting,
    );
    gsettings_set("org.gnome.desktop.wm.preferences titlebar-font", &font_bold);

    if let Some(value) = gsettings_get("org.gnome.desktop.interface font-name") {
        detail(&format!("Interface font: {value}"));
    }
    if let Some(value) = gsettings_get("org.gnome.desktop.interface document-font-name") {
        detail(&format!("Document font: {value}"));
    }
    if let Some(value) = gsettings_get("org.gnome.desktop.wm.preferences titlebar-font") {
        detail(&format!("Titlebar font: {value}"));
    }

    info("GTK 字體設定完成");
    Ok(())
}

/// Write the fontconfig override.
pub fn setup_fontconfig(options: &Options) -> Result<()> {
    info("檢查 Electron / Chromium 字體設定...");

    if options.font_name.is_empty() {
        warn("字體未安裝，跳過 Electron / Chromium 字體設定");
        return Ok(());
    }

    let target = fontconfig_file();
    let wanted = fontconfig_config(&options.font_name);

    if target.exists() {
        if let Ok(current) = std::fs::read_to_string(&target) {
            if current == wanted {
                info(&format!("fontconfig 已指向 {}，跳過", options.font_name));
                return Ok(());
            }
        }
    }

    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    snapshot_original(&state_dir(), &target, "fonts.conf")?;
    crate::write_atomic(&target, &wanted)?;

    cmd::run("fc-cache", &["-f"]);
    detail(&format!("已寫入: {}", target.display()));
    if let Some(family) = cmd::capture("fc-match", &["--format=%{family}", "sans-serif"]) {
        detail(&format!("sans-serif → {}", family.trim()));
    }
    info("fontconfig 設定完成（重開 app 先見到效果）");
    Ok(())
}

/// Restore the GTK font keys from the snapshot.
pub fn reset_fonts() -> Result<()> {
    let snapshot = state_dir().join("gtk-fonts");
    if !snapshot.exists() {
        info("無安裝時 GTK 字體快照，-i 冇改過，跳過還原");
        return Ok(());
    }

    info("還原 GTK 字體設定...");
    let body = std::fs::read_to_string(&snapshot).unwrap_or_default();
    for line in body.lines() {
        let Some((pair, value)) = line.split_once('|') else {
            continue;
        };
        if value.is_empty() {
            continue;
        }
        let mut parts = pair.split(' ');
        let schema = parts.next().unwrap_or_default();
        let name = parts.next().unwrap_or_default();
        cmd::run("gsettings", &["set", schema, name, value]);
    }
    info("GTK 字體已還原");
    Ok(())
}

/// Restore the fontconfig file from the snapshot.
pub fn reset_fontconfig() -> Result<()> {
    info("還原 Electron / Chromium 字體設定...");
    restore_original(&state_dir(), &fontconfig_file(), "fonts.conf")?;
    cmd::run("fc-cache", &["-f"]);
    info("fontconfig 已還原");
    Ok(())
}

/// Remove only the font files this module copied in.
pub fn reset_font_files() -> Result<()> {
    let record = installed_fonts_file();
    if !record.exists() {
        info("無本腳本安裝嘅字體檔記錄，跳過移除");
        return Ok(());
    }

    info("移除本腳本安裝嘅字體檔...");
    let body = std::fs::read_to_string(&record).unwrap_or_default();
    let dir = font_dir();
    for line in body.lines() {
        if line.is_empty() {
            continue;
        }
        // Only the basename is honoured, so a tampered record cannot point
        // outside the font directory.
        let name = line.rsplit('/').next().unwrap_or(line);
        let target = dir.join(name);
        if target.exists() {
            std::fs::remove_file(&target).ok();
            detail(&format!("已移除: {}", target.display()));
        }
    }
    cmd::run("fc-cache", &["-f", &dir.to_string_lossy()]);
    info("字體檔已移除（字體資料夾保留）");
    Ok(())
}

/// Print the current state.
pub fn show_status(options: &Options) {
    println!("{}字體設定狀態:{}", CYAN, NC);

    if check_font_installed("MiSans") {
        println!("  {}✓{} MiSans VF 字體已安裝", GREEN, NC);
    } else {
        println!("  {}✗{} MiSans VF 字體未安裝", RED, NC);
    }

    if check_font_installed("OPPO Sans") {
        println!("  {}✓{} OPPO Sans 4.0 字體已安裝", GREEN, NC);
    } else {
        println!("  {}✗{} OPPO Sans 4.0 字體未安裝", RED, NC);
    }

    let current = gsettings_get("org.gnome.desktop.interface font-name")
        .map(|v| v.replace('\'', ""))
        .unwrap_or_default();
    let family = if options.font_name.is_empty() {
        "Sans".to_string()
    } else {
        options.font_name.clone()
    };
    let expected = format!("{family} {}", options.font_size);

    println!(
        "  目前 GTK 字體: {}",
        if current.is_empty() {
            "未設定".to_string()
        } else {
            current.clone()
        }
    );
    let sans = cmd::capture("fc-match", &["--format=%{family}", "sans-serif"])
        .map(|v| v.trim().to_string())
        .unwrap_or_default();
    println!("  Electron/Chromium (sans-serif): {sans}");

    if current == expected {
        println!("  {}✓{} GTK 字體已設定為 {expected}", GREEN, NC);
    } else {
        println!(
            "  {}!{} GTK 字體未設定為 {expected}，重跑 -i 套用",
            YELLOW, NC
        );
    }

    let wanted = fontconfig_config(&options.font_name);
    let current_conf = std::fs::read_to_string(fontconfig_file()).unwrap_or_default();
    if current_conf == wanted {
        println!("  {}✓{} fonts.conf 已指向 {}", GREEN, NC, options.font_name);
    } else {
        println!(
            "  {}!{} fonts.conf 未設定，或者 {} 已經改咗，重跑 -i 套用",
            YELLOW, NC, options.font_name
        );
    }
}

/// Install everything this module owns.
pub fn install(options: &mut Options) -> Result<()> {
    info("開始設定字體...");

    if options.fonts_specified && (options.gui_font.is_empty() || options.gui_font == "none") {
        auto_download_fonts(options);
        info("字體安裝完成（未改 GUI 字體設定）");
        return Ok(());
    }

    setup_fonts(options)?;
    setup_fontconfig(options)?;
    info("字體設定完成！");
    detail("Chromium scale factor 設定已搬到 setup-chromium-scale.sh");
    Ok(())
}

/// Restore everything this module changed.
pub fn uninstall() -> Result<()> {
    info("開始還原字體設定...");
    reset_fonts()?;
    reset_fontconfig()?;
    reset_font_files()?;
    cleanup_state_dir(&state_dir())?;
    info("字體設定已還原！");
    Ok(())
}
