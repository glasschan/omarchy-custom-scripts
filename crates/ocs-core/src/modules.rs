//! The registry of setup modules.
//!
//! The bash scripts discovered themselves by scanning the repository for
//! headers. The modules here are compiled in, so the registry is a plain list:
//! there is nothing to parse, nothing to go missing, and a module cannot be
//! added to the menu without also being added to the status and install
//! paths.
//!
//! Every module says what it does and what it touches. Somebody who just
//! installed the toolkit has to be able to read that and know what will
//! change on their machine, so it lives with the module and not in a
//! README somebody has to find.

/// Which kind of machine a module applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    Laptop,
    Desktop,
    Both,
}

/// One installable module.
#[derive(Debug, Clone, Copy)]
pub struct ModuleSpec {
    /// Command name: ocs <id>.
    pub id: &'static str,
    /// Short title for the GUI.
    pub title: &'static str,
    /// Menu group.
    pub category: &'static str,
    /// One line description: what the module does.
    pub description: &'static str,
    /// What the module changes, in the order it changes it: the files it
    /// writes, the settings it moves and the packages it installs.
    pub changes: &'static [&'static str],
    /// Which machines this module applies to.
    pub device: Device,
}

/// Every module, in install order.
pub const MODULES: &[ModuleSpec] = &[
    ModuleSpec {
        id: "fonts",
        title: "字體",
        category: "系統設定",
        description: "安裝中文字體，並將 GTK 同 fontconfig 嘅預設字體指向佢。",
        changes: &[
            "~/.local/share/fonts/MiSansVF.ttf（MiSans VF，可選）",
            "~/.local/share/fonts/OPPO Sans 4.0.ttf（可選）",
            "~/.config/fontconfig/fonts.conf（generic family 指向所選字體）",
            "gsettings org.gnome.desktop.interface font-name（GTK 介面字體）",
            "gsettings org.gnome.desktop.interface document-font-name（文件字體）",
            "gsettings org.gnome.desktop.wm.preferences titlebar-font（標題列字體）",
        ],
        device: Device::Both,
    },
    ModuleSpec {
        id: "chromium",
        title: "Chromium 縮放",
        category: "系統設定",
        description: "將 Chromium / Electron 嘅 device scale factor 設做 1。",
        changes: &[
            "~/.config/chromium-flags.conf（加 --force-device-scale-factor=1）",
            "你原本嘅其他 flags 會原樣保留",
        ],
        device: Device::Both,
    },
    ModuleSpec {
        id: "input",
        title: "輸入法",
        category: "輸入法",
        description: "裝 fcitx5 + Rime，設定中文輸入法同中英切換。",
        changes: &[
            "pacman：fcitx5-rime、fcitx5-config-qt（未裝先裝）",
            "~/.config/fcitx5/profile（淨係留 rime，英文行 rime 嘅 ascii_mode）",
            "~/.config/fcitx5/config（開啟 fcitx5 自動啟動）",
            "~/.local/share/fcitx5/rime/scj6.custom.yaml（快速倉頡設定）",
            "~/.local/share/fcitx5/rime/default.custom.yaml（方案清單同 Shift 切換）",
            "Rime 方案資料庫會下載落 ~/.local/share/fcitx5/rime/",
            "最後會重啟 fcitx5",
        ],
        device: Device::Both,
    },
    ModuleSpec {
        id: "macos-input",
        title: "鍵盤 / 觸控板",
        category: "鍵盤",
        description: "調整鍵盤重複速度、觸控板手勢同 NumLock。",
        changes: &[
            "~/.config/hypr/input.lua（加有 BEGIN / END 標記嘅區塊）",
            "kb_options = compose:caps（保住 rime 嘅單獨 Shift 偵測）",
            "repeat_rate = 60、repeat_delay = 200",
            "numlock_by_default = true",
            "touchpad：natural_scroll、tap_to_click、clickfinger_behavior、",
            "disable_while_typing、scroll_factor",
        ],
        device: Device::Both,
    },
    ModuleSpec {
        id: "window-float",
        title: "浮動視窗",
        category: "視窗",
        description: "令圖形介面以 floating 視窗開啟，唔佔你嘅 workspace 版位。",
        changes: &[
            "~/.config/hypr/hyprland.lua（加有 BEGIN / END 標記嘅區塊）",
            "o.window(\"^omarchy-custom-settings$\", { float = true, center = true })",
            "你喺區塊後面加嘅內容唔會有事",
        ],
        device: Device::Both,
    },
    ModuleSpec {
        id: "keybindings",
        title: "快捷鍵",
        category: "快捷鍵",
        description: "加剪貼簿管理員快捷鍵；截圖、錄影、OCR 留返畀 OmaSwiss。",
        changes: &[
            "~/.config/hypr/bindings.lua（加有 BEGIN / END 標記嘅區塊）",
            "CTRL + ` → 切換 Omarchy 剪貼簿管理員",
            "唔會覆寫你原本嘅快捷鍵",
        ],
        device: Device::Both,
    },
];

/// The order the categories appear in the menu.
pub const CATEGORY_ORDER: &[&str] = &[
    "系統設定",
    "輸入法",
    "鍵盤",
    "視窗",
    "快捷鍵",
    "容器工具",
    "修復工具",
    "Other",
];

/// Find a module by its command name.
pub fn find(id: &str) -> Option<&'static ModuleSpec> {
    MODULES.iter().find(|module| module.id == id)
}

/// The categories in menu order, with the ones that have no module dropped.
pub fn categories_in_order() -> Vec<&'static str> {
    let mut result: Vec<&'static str> = Vec::new();
    for category in CATEGORY_ORDER {
        if MODULES.iter().any(|module| module.category == *category) && !result.contains(category) {
            result.push(category);
        }
    }
    for module in MODULES {
        if !result.contains(&module.category) {
            result.push(module.category);
        }
    }
    result
}
