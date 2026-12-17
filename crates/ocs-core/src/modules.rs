//! The registry of setup modules.
//!
//! The bash scripts discovered themselves by scanning the repository for
//! headers. The modules here are compiled in, so the registry is a plain list:
//! there is nothing to parse, nothing to go missing, and a module cannot be
//! added to the menu without also being added to the status and install
//! paths.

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
    /// One line description.
    pub description: &'static str,
    /// Which machines this module applies to.
    pub device: Device,
}

/// Every module, in install order.
pub const MODULES: &[ModuleSpec] = &[
    ModuleSpec {
        id: "fonts",
        title: "字體",
        category: "系統設定",
        description: "安裝字體 + GTK / fontconfig 設定",
        device: Device::Both,
    },
    ModuleSpec {
        id: "chromium",
        title: "Chromium 縮放",
        category: "系統設定",
        description: "設定 Chromium / Electron scale factor（1）",
        device: Device::Both,
    },
    ModuleSpec {
        id: "input",
        title: "輸入法",
        category: "輸入法",
        description: "安裝 Fcitx5 + 快速倉頡",
        device: Device::Both,
    },
    ModuleSpec {
        id: "macos-input",
        title: "鍵盤 / 觸控板",
        category: "鍵盤",
        description: "鍵盤 / 觸控板微調設定",
        device: Device::Both,
    },
    ModuleSpec {
        id: "window-float",
        title: "浮動視窗",
        category: "視窗",
        description: "圖形介面以 floating 視窗開啟",
        device: Device::Both,
    },
    ModuleSpec {
        id: "keybindings",
        title: "快捷鍵",
        category: "快捷鍵",
        description: "設定剪貼簿管理員快捷鍵",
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
