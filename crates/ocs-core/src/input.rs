//! Fcitx5 with the Rime input method.
//!
//! Ported from setup-input.sh. The profile, the Rime custom YAML files and
//! the fcitx5 config keep the exact formats the bash script wrote, so a
//! machine set up by either implementation reads the same.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

use crate::cmd;
use crate::log::{detail, info, warn};
use crate::paths;
use crate::pkg::{check_package, install_package, Privilege};
use crate::snapshot::{cleanup_state_dir, restore_original, snapshot_original};
use crate::Result;

/// Rime schema id to the GitHub repository that ships it.
pub const SCHEMA_REPOS: [(&str, &str); 7] = [
    ("scj6", "rime/rime-scj"),
    ("cangjie5", "rime/rime-cangjie"),
    ("quick5", "rime/rime-quick"),
    ("bopomofo", "rime/rime-bopomofo"),
    ("luna_pinyin", "rime/rime-pinyin"),
    ("jyutping", "rime/rime-jyutping"),
    ("boshiamy", "yorkxin/rime-boshiamy"),
];

pub const DEFAULT_SHIFT_SIDE: &str = "right";

/// Options that select the schemas and the shift side.
#[derive(Debug, Clone)]
pub struct Options {
    /// Selected Rime schemas.
    pub schemas: Vec<String>,
    /// Which shift key toggles Chinese and English: left or right.
    pub shift_side: String,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            schemas: Vec::new(),
            shift_side: DEFAULT_SHIFT_SIDE.to_string(),
        }
    }
}

fn rime_dir() -> PathBuf {
    paths::rime_dir()
}

fn fcitx5_profile() -> PathBuf {
    paths::fcitx5_dir().join("profile")
}

fn fcitx5_config() -> PathBuf {
    paths::fcitx5_dir().join("config")
}

fn state_dir() -> PathBuf {
    paths::module_state_dir("setup-input")
}

/// The Rime schema directory.
pub fn rime_dir_path() -> PathBuf {
    rime_dir()
}

fn rime_files_record() -> PathBuf {
    state_dir().join("installed-rime-files")
}

/// Parse a schema list, dropping unknown ids.
pub fn parse_schemas_arg(raw: &str, options: &mut Options) {
    let mut schemas = Vec::new();
    for id in raw.split([' ', ',']) {
        let id = id.trim();
        if id.is_empty() {
            continue;
        }
        if SCHEMA_REPOS.iter().any(|(name, _)| *name == id) {
            if !schemas.iter().any(|s: &String| s == id) {
                schemas.push(id.to_string());
            }
        } else {
            warn(&format!("忽略未知輸入方案: {id}"));
        }
    }
    options.schemas = schemas;
}

/// Parse the shift side. An invalid value keeps the previous one.
pub fn parse_shift_arg(raw: &str, options: &mut Options) {
    match raw {
        "left" => options.shift_side = "left".to_string(),
        "right" => options.shift_side = "right".to_string(),
        other => warn(&format!("忽略無效 shift 值: {other} (可用: left, right)")),
    }
}

/// Is the scj6 custom patch in place?
pub fn check_scj6_custom() -> bool {
    match std::fs::read_to_string(rime_dir().join("scj6.custom.yaml")) {
        Ok(content) => content.contains("ascii_mode") && content.contains("reset: 1"),
        Err(_) => false,
    }
}

/// Is default.custom.yaml in place for the given schemas and shift side?
pub fn check_default_custom(schemas: &[String], shift_side: &str) -> bool {
    let Ok(content) = std::fs::read_to_string(rime_dir().join("default.custom.yaml")) else {
        return false;
    };
    if !content.contains("switcher") || !content.contains("ascii_composer") {
        return false;
    }
    if shift_side == "left" {
        if !content.contains("Shift_L: commit_code") || !content.contains("Shift_R: noop") {
            return false;
        }
    } else if !content.contains("Shift_L: noop") || !content.contains("Shift_R: commit_code") {
        return false;
    }
    schemas
        .iter()
        .all(|schema| content.contains(&format!("schema: {schema}")))
}

/// The input methods listed in the profile, with their layout.
fn profile_items(path: &Path) -> Vec<(String, String)> {
    let Ok(content) = std::fs::read_to_string(path) else {
        return Vec::new();
    };

    let mut items = Vec::new();
    let mut section = String::new();
    let mut name = String::new();
    let mut layout = String::new();

    for line in content.lines() {
        if line.starts_with('[') {
            if !name.is_empty() && section.starts_with("[Groups/0/Items") {
                items.push((name.clone(), layout.clone()));
            }
            name.clear();
            layout.clear();
            section = line.to_string();
            continue;
        }
        if section.starts_with("[Groups/0/Items") {
            if let Some(value) = line.strip_prefix("Name=") {
                name = value.to_string();
            } else if let Some(value) = line.strip_prefix("Layout=") {
                layout = value.to_string();
            }
        }
    }
    if !name.is_empty() && section.starts_with("[Groups/0/Items") {
        items.push((name, layout));
    }
    items
}

/// Is the profile already rime only, with English removed?
///
/// fcitx5 rewrites the profile while it runs, so this compares meaning rather
/// than bytes.
pub fn check_fcitx5_profile() -> bool {
    let path = fcitx5_profile();
    let Ok(content) = std::fs::read_to_string(&path) else {
        return false;
    };
    if !content.lines().any(|line| line == "DefaultIM=rime") {
        return false;
    }
    let items = profile_items(&path);
    if !items.iter().any(|(name, _)| name == "rime") {
        return false;
    }
    !items
        .iter()
        .any(|(name, _)| name == "keyboard" || name.starts_with("keyboard-"))
}

/// Is Shift_L bound in the AltTriggerKeys section?
pub fn check_fcitx5_alttrigger() -> bool {
    let Ok(content) = std::fs::read_to_string(fcitx5_config()) else {
        return false;
    };
    let lines: Vec<&str> = content.lines().collect();
    let Some(index) = lines
        .iter()
        .position(|line| line.trim_end() == "[Hotkey/AltTriggerKeys]")
    else {
        return false;
    };
    match lines.get(index + 1) {
        Some(next) => next.contains("Shift_L"),
        None => false,
    }
}

/// Write scj6.custom.yaml.
pub fn setup_scj6_custom() -> Result<()> {
    info("檢查 scj6.custom.yaml...");

    if check_scj6_custom() {
        info("scj6.custom.yaml 已設定，跳過");
        return Ok(());
    }

    info("建立 scj6.custom.yaml...");
    std::fs::create_dir_all(rime_dir())?;

    let target = rime_dir().join("scj6.custom.yaml");
    snapshot_original(&state_dir(), &target, "scj6-custom")?;

    const CONTENT: &str = "patch:
  switches:
    - name: ascii_mode
      reset: 1
      states: [ 中文, 西文 ]
";
    crate::write_atomic(&target, CONTENT)?;

    detail("scj6.custom.yaml 內容:");
    detail("  patch:");
    detail("    switches:");
    detail("      - name: ascii_mode");
    detail("        reset: 1");
    detail("        states: [ 中文, 西文 ]");

    info("scj6.custom.yaml 建立完成");
    Ok(())
}

/// Write default.custom.yaml for the selected schemas and shift side.
pub fn setup_default_custom(schemas: &[String], shift_side: &str) -> Result<()> {
    let schemas: Vec<String> = if schemas.is_empty() {
        vec!["scj6".to_string()]
    } else {
        schemas.to_vec()
    };

    if check_default_custom(&schemas, shift_side) {
        info("default.custom.yaml 已設定，跳過");
        return Ok(());
    }

    info(&format!(
        "建立 default.custom.yaml (中英切換: {shift_side} Shift)..."
    ));
    std::fs::create_dir_all(rime_dir())?;

    let target = rime_dir().join("default.custom.yaml");
    snapshot_original(&state_dir(), &target, "default-custom")?;

    let (shift_l, shift_r) = if shift_side == "left" {
        ("commit_code", "noop")
    } else {
        ("noop", "commit_code")
    };

    let mut content = String::from(
        "patch:
  schema_list:
",
    );
    for schema in &schemas {
        content.push_str(&format!(
            "    - schema: {schema}
"
        ));
    }
    content.push_str(
        "  menu:
    page_size: 5
  switcher:
    hotkeys:
      - F4
  ascii_composer:
    switch_key:
",
    );
    content.push_str(&format!(
        "      Shift_L: {shift_l}
"
    ));
    content.push_str(&format!(
        "      Shift_R: {shift_r}
"
    ));
    content.push_str(
        "      Control_L: noop
",
    );
    content.push_str(
        "      Control_R: noop
",
    );
    content.push_str(
        "      Caps_Lock: noop
",
    );
    content.push_str(
        "      Eisu_toggle: noop
",
    );

    crate::write_atomic(&target, &content)?;

    detail("default.custom.yaml 內容:");
    for line in content.lines() {
        detail(&format!("  {line}"));
    }

    info("default.custom.yaml 建立完成");
    Ok(())
}

/// Remove the Shift_L binding from the AltTriggerKeys section.
pub fn setup_fcitx5_alttrigger() -> Result<()> {
    info("檢查 fcitx5 AltTriggerKeys 設定...");

    if !check_fcitx5_alttrigger() {
        info("fcitx5 AltTriggerKeys 未綁定 Shift_L，跳過");
        return Ok(());
    }

    info("移除 fcitx5 AltTriggerKeys 的 Shift_L 綁定...");
    let target = fcitx5_config();
    snapshot_original(&state_dir(), &target, "config")?;

    let content = std::fs::read_to_string(&target)?;
    let mut output: Vec<String> = Vec::new();
    let mut inside = false;
    for line in content.lines() {
        if line.trim_end() == "[Hotkey/AltTriggerKeys]" {
            inside = true;
            output.push(line.to_string());
            continue;
        }
        if inside && line.starts_with('[') {
            inside = false;
        }
        if inside && line == "0=Shift_L" {
            continue;
        }
        output.push(line.to_string());
    }
    let mut body = output.join("\n");
    if !body.is_empty() {
        body.push('\n');
    }
    crate::write_atomic(&target, &body)?;

    info("fcitx5 AltTriggerKeys Shift_L 已移除");
    Ok(())
}

/// Rewrite the fcitx5 profile so that English is no longer a separate input
/// method.
pub fn setup_fcitx5_profile() -> Result<()> {
    info("檢查 fcitx5 profile...");

    if check_fcitx5_profile() {
        info("fcitx5 profile 已設定（冇 keyboard-us），跳過");
        return Ok(());
    }

    info("設定 fcitx5 profile（移除 keyboard-us）...");

    // fcitx5 writes its in-memory profile back to disk when it exits, so the
    // service has to be stopped before the file is written. The install flow
    // restarts it afterwards.
    if cmd::succeeded(
        "systemctl",
        &["--user", "is-active", "--quiet", "omarchy-fcitx5.service"],
    ) {
        cmd::run("systemctl", &["--user", "stop", "omarchy-fcitx5.service"]);
    } else if cmd::succeeded("pgrep", &["-x", "fcitx5"]) {
        cmd::run("killall", &["fcitx5"]);
        std::thread::sleep(std::time::Duration::from_secs(1));
    }

    let target = fcitx5_profile();
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    snapshot_original(&state_dir(), &target, "profile")?;

    // Keep the user's own input methods, drop every keyboard-* one, and put
    // rime first.
    let mut names: Vec<String> = Vec::new();
    let mut layouts: Vec<String> = Vec::new();
    for (name, layout) in profile_items(&target) {
        if name.is_empty() || name == "rime" {
            continue;
        }
        if name == "keyboard" || name.starts_with("keyboard-") {
            continue;
        }
        names.push(name);
        layouts.push(layout);
    }

    let mut content = String::new();
    content.push_str("[Groups/0]\n");
    content.push_str("# Group Name\n");
    content.push_str("Name=Default\n");
    content.push_str("# Layout\n");
    content.push_str("Default Layout=us\n");
    content.push_str("# Default Input Method\n");
    content.push_str("DefaultIM=rime\n");
    content.push('\n');
    content.push_str("[Groups/0/Items/0]\n");
    content.push_str("# Name\n");
    content.push_str("Name=rime\n");
    content.push_str("# Layout\n");
    content.push_str("Layout=\n");
    for (index, name) in names.iter().enumerate() {
        content.push('\n');
        content.push_str(&format!("[Groups/0/Items/{}]\n", index + 1));
        content.push_str("# Name\n");
        content.push_str(&format!("Name={name}\n"));
        content.push_str("# Layout\n");
        content.push_str(&format!("Layout={}\n", layouts[index]));
    }
    content.push('\n');
    content.push_str("[GroupOrder]\n");
    content.push_str("0=Default\n");

    crate::write_atomic(&target, &content)?;

    detail("已移除 keyboard-us；英文照樣經 rime 嘅 ascii_mode 打（右 Shift 切换）");
    Ok(())
}

/// Collect YAML files up to two levels deep, sorted by path.
fn find_yaml_files(root: &Path, depth: usize) -> Vec<PathBuf> {
    let mut found = Vec::new();
    if depth == 0 {
        return found;
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return found;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            found.extend(find_yaml_files(&path, depth - 1));
        } else if path.extension().and_then(|e| e.to_str()) == Some("yaml") {
            found.push(path);
        }
    }
    found
}

/// Download and install one Rime schema.
pub fn install_schema(id: &str) -> bool {
    let Some((_, repo)) = SCHEMA_REPOS.iter().find(|(name, _)| *name == id) else {
        warn(&format!("未知輸入方案: {id}"));
        return false;
    };

    let target_dir = rime_dir();
    if target_dir.join(format!("{id}.schema.yaml")).exists() {
        info(&format!("{id} 已安裝，跳過"));
        return true;
    }

    info(&format!("下載並安裝 {id} ({repo})..."));
    let _ = std::fs::create_dir_all(&target_dir);

    let temp_dir = std::env::temp_dir().join(format!("ocs-rime-{id}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);

    let url = format!("https://github.com/{repo}.git");
    let cloned = cmd::run(
        "git",
        &["clone", "--depth", "1", &url, &temp_dir.to_string_lossy()],
    )
    .map(|status| status.success())
    .unwrap_or(false);
    if !cloned {
        let _ = std::fs::remove_dir_all(&temp_dir);
        warn(&format!("{id} 下載失敗"));
        return false;
    }

    let record = rime_files_record();
    let mut recorded: Vec<String> = std::fs::read_to_string(&record)
        .unwrap_or_default()
        .lines()
        .map(|line| line.to_string())
        .collect();

    for source in find_yaml_files(&temp_dir, 2) {
        let Some(base) = source.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let destination = target_dir.join(base);
        if destination.exists() {
            continue;
        }
        if recorded.iter().any(|line| line == base) {
            continue;
        }
        let _ = std::fs::create_dir_all(state_dir());
        recorded.push(base.to_string());
        let mut body = recorded.join("\n");
        body.push('\n');
        let _ = std::fs::write(&record, body);
        let _ = std::fs::copy(&source, &destination);
    }

    let _ = std::fs::remove_dir_all(&temp_dir);

    if target_dir.join(format!("{id}.schema.yaml")).exists() {
        info(&format!("{id} 安裝完成"));
        return true;
    }
    warn(&format!(
        "{id} 安裝失敗: {} 不存在",
        target_dir.join(format!("{id}.schema.yaml")).display()
    ));
    false
}

/// Remove the YAML files this module copied in, leaving user data alone.
pub fn remove_rime_files() -> Result<()> {
    info("移除本腳本安裝嘅 RIME 檔案...");

    let record = rime_files_record();
    if !record.exists() {
        warn(&format!(
            "冇 RIME 安裝記錄（{}），唔會移除任何檔案",
            record.display()
        ));
        return Ok(());
    }

    let body = std::fs::read_to_string(&record).unwrap_or_default();
    let dir = rime_dir();
    for line in body.lines() {
        if line.is_empty() {
            continue;
        }
        // Only plain file names are honoured.
        if line.contains('/') {
            continue;
        }
        let target = dir.join(line);
        if target.exists() {
            std::fs::remove_file(&target).ok();
            detail(&format!("已移除 {}", target.display()));
        }
    }
    info("RIME 檔案已移除");
    Ok(())
}

/// Restart fcitx5, through systemd on v4 and directly on older systems.
pub fn restart_fcitx5() {
    if cmd::succeeded("systemctl", &["--user", "cat", "omarchy-fcitx5.service"]) {
        info("重新啟動 omarchy-fcitx5.service...");
        cmd::run(
            "systemctl",
            &["--user", "restart", "omarchy-fcitx5.service"],
        );
    } else {
        if cmd::succeeded("pgrep", &["-x", "fcitx5"]) {
            cmd::run("killall", &["fcitx5"]);
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        cmd::run("fcitx5", &["-d"]);
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

/// Rebuild the Rime deployment and wait for it to appear.
pub fn redeploy_rime(schemas: &[String]) -> bool {
    let dir = rime_dir();
    let _ = std::fs::remove_dir_all(dir.join("build"));

    restart_fcitx5();

    let effective: Vec<String> = if schemas.is_empty() {
        vec!["scj6".to_string()]
    } else {
        schemas.to_vec()
    };

    for _ in 0..10 {
        let ready = effective
            .iter()
            .all(|schema| dir.join(format!("build/{schema}.schema.yaml")).exists());
        if ready {
            info(&format!("Rime 部署完成 ({})", effective.join(", ")));
            return true;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }

    warn("等待 Rime 部署超時，請手動重啟 fcitx5");
    false
}

/// Open the graphical fcitx5 configuration tool.
pub fn open_config_tool() -> Result<()> {
    for tool in ["fcitx5-configtool", "fcitx5-config-qt"] {
        if cmd::exists(tool) {
            info(&format!("開啟 {tool}..."));
            // Dropping the handle leaves the tool running in the background,
            // so the install flow does not block on its window.
            let _child = std::process::Command::new(tool)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
            return Ok(());
        }
    }
    Err(crate::Error::msg(
        "找不到 fcitx5 設定工具，請先安裝 fcitx5-config-qt",
    ))
}

/// Install the input method.
pub fn install(options: &Options, privilege: Privilege) -> Result<()> {
    info("開始設定 fcitx5-rime + 快速倉頡...");

    let mut need_redeploy = false;
    let mut need_restart = false;

    if !check_package("fcitx5-rime") {
        install_package("fcitx5-rime", privilege);
        need_redeploy = true;
    }

    if !check_package("fcitx5-config-qt") {
        install_package("fcitx5-config-qt", privilege);
    }

    let mut schemas = options.schemas.clone();
    if schemas.is_empty() {
        schemas = vec!["scj6".to_string()];
    }

    let mut installed: Vec<String> = Vec::new();
    for schema in &schemas {
        if install_schema(schema) {
            installed.push(schema.clone());
            need_redeploy = true;
        } else {
            warn(&format!("{schema} 安裝失敗，唔加入方案列表"));
        }
    }
    let schemas = if installed.is_empty() {
        vec!["scj6".to_string()]
    } else {
        installed
    };

    // scj6 is special: it starts in English mode.
    if schemas.iter().any(|s| s == "scj6") && !check_scj6_custom() {
        setup_scj6_custom()?;
        need_redeploy = true;
    }

    if !check_default_custom(&schemas, &options.shift_side) {
        setup_default_custom(&schemas, &options.shift_side)?;
        need_redeploy = true;
    }

    if check_fcitx5_alttrigger() {
        setup_fcitx5_alttrigger()?;
        need_restart = true;
    }

    if !check_fcitx5_profile() {
        setup_fcitx5_profile()?;
        need_restart = true;
    }

    if need_redeploy {
        redeploy_rime(&schemas);
    } else if need_restart {
        restart_fcitx5();
    } else {
        info("所有設定已完成，無需重新部署");
    }

    info("");
    info("設定完成！");
    info(&format!("已啟用方案: {}", schemas.join(" ")));
    info("輸入法：");
    info("  - profile 已移除 keyboard-us（english 唔再佔一個輸入法位）");
    info("  - 英文照樣打：rime 內建 ascii_mode");
    info("快捷鍵：");
    info("  - F4: 切換輸入法方案");
    info(&format!(
        "  - {} Shift: 切換中英文（另一邊 Shift 不觸發）",
        options.shift_side
    ));
    info("");
    info("想用圖形介面改：fcitx5-configtool（或 ocs input --config）");

    // Only ask on an interactive terminal, so the batch install never blocks.
    if std::io::stdin().is_terminal() && cmd::exists("fcitx5-configtool") {
        print!("現在打開 fcitx5 設定工具？ (y/N): ");
        let _ = std::io::stdout().flush();
        let mut answer = String::new();
        let _ = std::io::stdin().read_line(&mut answer);
        if answer.trim() == "y" || answer.trim() == "Y" {
            open_config_tool()?;
        }
    }
    Ok(())
}

/// Restore everything this module changed.
pub fn uninstall() -> Result<()> {
    info("開始還原 fcitx5-rime 設定...");

    restore_original(&state_dir(), &fcitx5_config(), "config")?;
    restore_original(&state_dir(), &fcitx5_profile(), "profile")?;

    info("還原 scj6.custom.yaml...");
    restore_original(
        &state_dir(),
        &rime_dir().join("scj6.custom.yaml"),
        "scj6-custom",
    )?;

    info("還原 default.custom.yaml...");
    restore_original(
        &state_dir(),
        &rime_dir().join("default.custom.yaml"),
        "default-custom",
    )?;

    remove_rime_files()?;

    // The snapshot directory goes last, otherwise the restores above would
    // have nothing to read.
    cleanup_state_dir(&state_dir())?;

    info("fcitx5-rime 設定已還原！");
    info("注意: fcitx5 之後可能自行改寫 profile/config，屬正常，不影響本次還原結果");
    info("注意: fcitx5-rime 套件未被移除，如需移除請手動執行:");
    info("  sudo pacman -R fcitx5-rime fcitx5-config-qt");
    Ok(())
}

/// Print the current state.
pub fn show_status(options: &Options) {
    info("輸入法狀態：");

    if check_package("fcitx5-rime") {
        detail("fcitx5-rime 已安裝");
    } else {
        detail("fcitx5-rime 未安裝");
    }

    if rime_dir().join("scj6.schema.yaml").exists() {
        detail("rime-scj 方案已安裝");
    } else {
        detail("rime-scj 方案未安裝");
    }

    if check_scj6_custom() {
        detail("scj6.custom.yaml 已設定");
    } else {
        detail("scj6.custom.yaml 未設定");
    }

    let schemas = if options.schemas.is_empty() {
        vec!["scj6".to_string()]
    } else {
        options.schemas.clone()
    };
    if check_default_custom(&schemas, &options.shift_side) {
        detail("default.custom.yaml 已設定");
    } else {
        detail("default.custom.yaml 未設定");
    }

    if check_fcitx5_profile() {
        detail("fcitx5 profile 已移除 keyboard-us");
    } else {
        detail("fcitx5 profile 仍有 keyboard-* 輸入法");
    }

    if check_fcitx5_alttrigger() {
        detail("fcitx5 AltTriggerKeys 仍綁定 Shift_L");
    } else {
        detail("fcitx5 AltTriggerKeys 未綁定 Shift_L");
    }

    if let Some(current) = cmd::capture("fcitx5-remote", &["-n"]) {
        let current = current.trim();
        if !current.is_empty() {
            detail(&format!("目前輸入法: {current}"));
        }
    }
}
