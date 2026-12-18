# Omarchy 自訂設定工具箱

Omarchy（Arch + Hyprland）桌面嘅設定工具：字體、輸入法、鍵盤、快捷鍵同視窗
設定，一個指令或者一個視窗就搞掂。重裝系統之後唔使逐個檔案還原。

呢個 repo 原本係一堆 bash script，而家全部用 Rust 重寫：有 `ocs` 指令行工具，
亦有 `ocs-gui` 圖形介面（egui），並且打包成 AppImage（x86_64 同 aarch64）。

![圖形介面](docs/screenshot.png)

## 下載

最新版本 [v0.1.1](https://github.com/glasschan/omarchy-custom-scripts/releases/tag/v0.1.1)，
兩個架構各一個 AppImage：

| 檔案 | 架構 |
| ---- | ---- |
| `omarchy-custom-settings-x86_64.AppImage` | x86_64 |
| `omarchy-custom-settings-aarch64.AppImage` | aarch64（arm64） |

AppImage 入面已經有齊工具同兩款中文字型（MiSans VF、OPPO Sans 4.0），唔使另外
裝，所以有 36–37MB。

```bash
chmod +x omarchy-custom-settings-x86_64.AppImage

./omarchy-custom-settings-x86_64.AppImage            # 開圖形介面
./omarchy-custom-settings-x86_64.AppImage gui        # 同上
./omarchy-custom-settings-x86_64.AppImage fonts -i   # 指令行：裝字體
./omarchy-custom-settings-x86_64.AppImage all -s     # 指令行：睇晒狀態
```

冇參數開視窗，有參數就當 `ocs` 用，所以一個 AppImage 已經包辦兩種介面。

AppImage 唔會自動註冊到 app launcher。想要嘅話，自己寫一個
`~/.local/share/applications/omarchy-custom-settings.desktop`，`Exec=` 指向
AppImage 嘅絕對路徑就得（`StartupWMClass=omarchy-custom-settings`，
`Icon=` 可以指向 AppImage 解出嚟嘅圖示）。

### 由 source 編譯

```bash
git clone https://github.com/glasschan/omarchy-custom-scripts
cd omarchy-custom-scripts
cargo build --release
./target/release/ocs all --install
```

## 兩種介面

### 圖形介面 `ocs-gui`

- 跟 Omarchy 主題配色（讀 `~/.local/state/omarchy/current/theme/colors.toml`），
  主題一換即刻跟住變
- 字體跟桌面（`omarchy font current`），中文 fallback 去 MiSans VF／OPPO Sans
- 左邊係模組清單，每個模組有一句簡介同狀態圖示；右邊寫明呢個模組會改邊啲檔案
  同設定，未裝過都睇得明
- 預設中文字體可以揀 MiSans VF、OPPO Sans 4.0，或者自己打 family 名
- 設定步驟行喺 worker thread，視窗唔會卡住
- 「安裝所有設定」同「還原」之前都會彈確認對話框
- 以 floating 視窗開啟，唔會推走你其他視窗（`window-float` 模組）

### 指令行 `ocs`

```bash
ocs                       # 互動選單
ocs list                  # 列出所有模組同佢哋會改動乜
ocs all --install         # 全部一次過
ocs all --status          # 睇晒狀態
ocs fonts --install       # 字體 + GTK / fontconfig
ocs chromium --install    # Chromium / Electron 縮放
ocs input --install       # fcitx5 + Rime
ocs macos-input --install # 鍵盤 / 觸控板
ocs keybindings --install # 剪貼簿快捷鍵
ocs window-float --install
ocs fonts --uninstall     # 還原
```

每個模組都有 `--install` / `--uninstall` / `--status`，短格式 `-i` / `-u` / `-s`
一樣得（跟返原本 bash 版嘅習慣）。個別模組有自己嘅選項，例如
`ocs fonts --gui-font opposans`、`ocs input --shift left`，用 `ocs <模組> --help` 睇。

淨係行 `ocs` 冇參數會開互動選單，可以逐個模組裝／還原、一次過裝晒、睇晒狀態。
如果冇終端（例如喺 script 入面跑），佢會直接印出模組清單而唔會卡住。

## 模組

| 指令 | 做乜 | 主要改動 |
| ---- | ---- | ---- |
| `fonts` | 安裝中文字體，將 GTK 同 fontconfig 預設字體指向佢 | `~/.config/fontconfig/fonts.conf`、三個 gsettings、`~/.local/share/fonts/` |
| `chromium` | Chromium / Electron device scale factor 設做 1 | `~/.config/chromium-flags.conf` |
| `input` | 裝 fcitx5 + Rime，設定中文輸入法同中英切換 | `~/.config/fcitx5/profile`、rime yaml、pacman 套件 |
| `macos-input` | 鍵盤重複速度、觸控板手勢、NumLock | `~/.config/hypr/input.lua` |
| `keybindings` | 剪貼簿管理員快捷鍵（截圖／錄影／OCR 留畀 OmaSwiss） | `~/.config/hypr/bindings.lua` |
| `window-float` | 令圖形介面以 floating 視窗開啟 | `~/.config/hypr/hyprland.lua` |

## 設計上嘅保證

**安裝兩次，檔案一模一樣。** 冪等係硬要求：冇重複行、冇疊加。

**解除安裝係安裝嘅鏡像。** 每個檔案都還原到安裝前嘅位元；原本唔存在嘅檔案
會留低一個 `.absent` 標記，還原時直接刪走，唔會留低空殼。

**快照只記錄一次。** `~/.local/state/omarchy-custom-scripts/<模組>/` 放住安裝前
嘅副本，而且永遠唔會覆寫——重複安裝都指返真正嘅原始狀態，唔係上一次執行嘅結果。

**同 bash 版共用快照目錄。** 所以 bash 版裝嘅機，Rust 版一樣還原得，反之亦然。
`test-e2e.sh` 兩個方向都測。

**Hyprland 設定只會加，唔會覆寫。** 模組會喺 `~/.config/hypr/*.lua` 尾加一個有
BEGIN / END 標記嘅區塊；解除安裝只刪嗰一段，你喺區塊後面加嘅內容唔會有事。
如果 END 標記唔見咗，會回報 `Truncated` 而唔係靜靜刪走後面嘅內容。

**原子寫入。** 寫設定係先寫 temp 再 rename，所以讀到嘅永遠係完整檔案。

**fontconfig 唔會用 `qual="any"`。** generic family 一律用 `qual="first"`，唔會
搶走指定字體查詢，Strata 嘅中文 fallback 唔會變豆腐字。

**寫 fcitx5 profile 前會先停 service。** fcitx5 退出時會將記憶體入面嘅 profile
寫返落磁碟，所以要停咗先寫，寫完再重啟。

## 驗證

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --release            # 21 個單元測試
./test-e2e.sh                   # 端到端測試
```

`test-e2e.sh` 會喺一個 sandbox HOME 入面行，stub 晒所有特權同系統 binary，所以
唔會改動你部機。每個模組都會裝兩次、解除安裝一次，同埋同 bash 版逐位元比較輸出，
再確認兩個實作可以互相還原對方。現行結果：45 passed、0 failed、3 skipped
（3 個 skip 係 `window-float`，新模組冇 bash 版可以比較）。

CI 喺 pull request 同 push 到 `master` 時跑齊 fmt、clippy、單元測試、e2e 同兩個架構嘅 AppImage。

### 未驗證嘅部分

- **aarch64 AppImage 只用 qemu 驗證過指令行**，圖形介面未喺實機行過。
- e2e 將 pacman 裝套件、fcitx5 重啟呢啲特權操作全部 stub 咗，唔等於真實執行過。
- e2e 只測 x86_64 嗰個 AppImage。

## 開發

```bash
cargo build --release
./packaging/build-appimage.sh x86_64
./packaging/build-appimage.sh aarch64
```

aarch64 係由 x86_64 交叉編譯：用 clang 加 lld，sysroot 由 Debian arm64 嘅 libc 同
libgcc 砌出嚟，唔使模擬器亦唔使 root。

改介面之前先睇 [docs/ui-guidelines.md](docs/ui-guidelines.md)。其他開發慣例喺
[AGENTS.md](AGENTS.md) 同 [CLAUDE.md](CLAUDE.md)。

## 之前嘅 bash 版

原本嘅 script 喺 `archive/`，留返做參考——Rust 版嘅輸出要同佢哋逐位元一樣，
`test-e2e.sh` 會定期 check。
