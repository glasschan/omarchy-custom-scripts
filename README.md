# Omarchy 自訂設定工具箱

個人化 Omarchy（Arch + Hyprland）桌面嘅設定工具。重新安裝系統之後，一個
指令就還原晒字體、輸入法、鍵盤、快捷鍵同視窗設定。

原本呢個 repo 係一堆 bash script；今次全部用 Rust 重寫，加咗圖形介面，
而且可以打包成 AppImage（x86_64 同 arm64）。

![圖形介面](docs/screenshot.png)

## 兩種介面

**圖形介面**

- 跟 Omarchy 主題配色，主題一換就即刻跟住變
- 字體跟桌面（`omarchy font current`），中文自動 fallback 去 OPPO Sans
- 預設中文字體可以揀 MiSans VF、OPPO Sans 4.0，或者自己打 family 名
- 每個模組都講明會做乜、會改邊啲檔案同設定
- 以 floating 視窗開啟，唔會推走你其他視窗
- 設定步驟喺背景 thread 行，介面唔會卡住
- 右上角可以一次過裝晒所有設定

**指令行**

```bash
ocs fonts --install          # 字體 + GTK / fontconfig
ocs chromium --install       # Chromium / Electron 縮放
ocs input --install          # fcitx5 + 快速倉頡
ocs macos-input --install    # 鍵盤 / 觸控板
ocs keybindings --install    # 剪貼簿快捷鍵
ocs window-float --install   # 圖形介面以 floating 開啟
ocs all --install            # 全部一次過
ocs all --status             # 睇晒狀態
ocs fonts --uninstall        # 還原
```

每個模組都有 `--install` / `--uninstall` / `--status`，短格式 `-i` / `-u` / `-s`
一樣得（跟返原本 bash 版嘅習慣）。

淨係行 `ocs` 冇參數，會開返原本 `setup-all.sh` 嗰個互動選單：可以逐個模組
裝／還原、一次過裝晒、睇晒狀態。冇終端（例如喺 script 入面跑）就會直接
印出模組清單，唔會卡住。

## 安裝

### AppImage

```bash
./omarchy-custom-settings-x86_64.AppImage          # 開圖形介面
./omarchy-custom-settings-x86_64.AppImage fonts -i  # 指令行
```

AppImage 內置咗工具本身同兩款字體（MiSans、OPPO Sans），唔使另外裝。
想喺 app launcher 見到，將 `omarchy-custom-settings.desktop` 抄去
`~/.local/share/applications/` 就得。

### 由 source 編

```bash
git clone https://github.com/glasschan/omarchy-custom-scripts
cd omarchy-custom-scripts
cargo build --release
./target/release/ocs all --install
```

## 模組

| 指令 | 做咗乜 |
| ---- | ------ |
| `fonts` | 安裝 MiSans / OPPO Sans，設定 GTK 字體同 fontconfig |
| `chromium` | Chromium / Electron scale factor 設做 1 |
| `input` | fcitx5 + 快速倉頡，右 Shift 切中英文 |
| `macos-input` | 鍵盤重複速度、觸控板、NumLock |
| `keybindings` | 剪貼簿管理員快捷鍵（截圖／錄影／OCR 留畀 OmaSwiss） |
| `window-float` | 令圖形介面以 floating 視窗開啟 |

## 設計上嘅幾點

**安裝兩次，檔案一模一樣。** 冪等係硬要求：冇重複行、冇疊加。

**解除安裝係安裝嘅鏡像。** 每個檔案都會還原到安裝前嘅位元，連原本
唔存在嘅檔案都唔會留低空殼。

**快照目錄同 bash 版共用。** `~/.local/state/omarchy-custom-scripts/<模組>/`
入面放住安裝前嘅副本。所以 bash 版裝嘅機，Rust 版一樣還原得，反之亦然
（`test-e2e.sh` 兩邊都測）。

**Hyprland 設定只會加，唔會覆寫。** 模組會喺 `~/.config/hypr/*.lua` 尾
加一個有 BEGIN / END 標記嘅區塊；解除安裝只刪嗰一段，你喺區塊後面加嘅
內容唔會有事。

**原子寫入。** 寫設定係先寫 temp 再 rename，所以讀到嘅永遠係完整檔案。

**fontconfig 唔會用 `qual="any"`。** generic family 一律用
`qual="first"`，唔會搶走指定字體查詢，Strata 嘅中文 fallback 唔會變
豆腐字。

## 開發

```bash
cargo build --release              # 編譯
cargo test --release               # 單元測試
cargo clippy --all-targets -- -D warnings
./test-e2e.sh                      # 端到端測試
./packaging/build-appimage.sh x86_64
./packaging/build-appimage.sh aarch64
```

`test-e2e.sh` 會喺一個 sandbox HOME 入面行，stub 晒所有特權同系統
binary，所以唔會改動你部機。每個模組都會裝兩次、解除安裝一次，同埋同
bash 版逐位元比較。

arm64 版係由 x86_64 交叉編譯：用 clang 加 lld，sysroot 由 Debian arm64
嘅 libc 同 libgcc 砌出嚟，唔使模擬器亦唔使 root。

## 之前嘅 bash 版

原本嘅 script 喺 `archive/`，留返做參考 —— Rust 版嘅輸出要同佢哋逐
位元一樣，`test-e2e.sh` 會定期 check。
