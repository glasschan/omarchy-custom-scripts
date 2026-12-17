#!/bin/bash

# setup-keybindings.sh
# 設定自訂快捷鍵 - 剪貼簿管理 (Omarchy v4 Lua 設定)
# - CTRL + `: 開啟剪貼簿管理員 (Omarchy v4 內建)
# 截圖/錄影/OCR/取色快捷鍵已由 OmaSwiss plugin 嘅 Quick capture 取代 (2026-09 移除)
# 以 marker 區塊附加到 ~/.config/hypr/bindings.lua，唔會重寫整個檔案
# Category: 快捷鍵
# Description: 設定剪貼簿管理員快捷鍵
# Device: both

SCRIPT_NAME="$(basename "$0")"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Load shared library
# shellcheck disable=SC1091  # lint 會連同 lib/*.sh 一齊檢查；單檔跑時係假警報
source "$SCRIPT_DIR/lib/common.sh"

BINDINGS_LUA="$HOME/.config/hypr/bindings.lua"
STATE_DIR="$HOME/.local/state/omarchy-custom-scripts/setup-keybindings"
LUA_SNAPSHOT_NAME="bindings-lua"

BEGIN_MARKER="-- BEGIN custom keybindings (setup-keybindings.sh)"
END_MARKER="-- END custom keybindings (setup-keybindings.sh)"
# 檢查是否已安裝
is_installed() {
    [[ -f "$BINDINGS_LUA" ]] && grep -qF -- "$BEGIN_MARKER" "$BINDINGS_LUA"
}

# 移除區塊：共用 lib/common.sh 嘅 strip_block（檔案路徑 + marker 由參數傳入）

# 寫入區塊後 reload，再檢查 configerrors（空輸出 = 無錯誤）
reload_and_verify() {
    command -v hyprctl >/dev/null 2>&1 || return 0

    local errors
    info "重新載入 Hyprland 設定..."
    if hyprctl reload &>/dev/null; then
        info "Hyprland 設定已重新載入"
    else
        warn "無法重新載入 Hyprland，請重新登入"
    fi

    errors=$(hyprctl configerrors 2>/dev/null)
    if [[ -n "$errors" ]]; then
        warn "Hyprland 設定有錯誤:"
        printf '%s\n' "$errors" | sed 's/^/  /'
    else
        detail "hyprctl configerrors: 無錯誤"
    fi
}

# 附加自訂快捷鍵區塊（只留剪貼簿；截圖/錄影/OCR 交由 OmaSwiss）
append_block() {
    cat >>"$BINDINGS_LUA" <<'EOF'

-- BEGIN custom keybindings (setup-keybindings.sh)
-- Clipboard manager (Omarchy v4 內建剪貼簿，取代 v3 walker + elephant；
-- 另有 Omarchy 預設 SUPER+CTRL+V)
o.bind("CTRL + grave", "Clipboard manager", "omarchy-shell shell toggle omarchy.clipboard")
-- END custom keybindings (setup-keybindings.sh)
EOF
}

# 新增自訂快捷鍵到 hyprland (v4 Lua)
setup_hypr_keybindings() {
    info "附加自訂快捷鍵到 ~/.config/hypr/bindings.lua..."

    # -f/--force: 跳過存在性檢查，強制重寫區塊（用於腳本更新後重新套用）
    local force=false
    [[ "$1" == "-f" || "$1" == "--force" ]] && force=true

    if is_installed; then
        if $force; then
            info "強制重寫自訂快捷鍵區塊..."
            snapshot_original "$STATE_DIR" "$BINDINGS_LUA" "$LUA_SNAPSHOT_NAME"
            strip_block "$BINDINGS_LUA" "$BEGIN_MARKER" "$END_MARKER" || \
                warn "找不到結束標記，已刪至檔尾；請檢查 $BINDINGS_LUA"
            append_block
            info "快捷鍵已重寫至 $BINDINGS_LUA"
            reload_and_verify
            return
        fi

        info "自訂快捷鍵已存在，無需重複新增（-f 可強制重寫）"
        return
    fi

    mkdir -p "$(dirname "$BINDINGS_LUA")"
    snapshot_original "$STATE_DIR" "$BINDINGS_LUA" "$LUA_SNAPSHOT_NAME"
    append_block

    info "快捷鍵已附加至 $BINDINGS_LUA"
    reload_and_verify
}

# 還原設定
uninstall() {
    info "還原自訂快捷鍵設定..."

    if [ ! -f "$BINDINGS_LUA" ]; then
        warn "找不到 $BINDINGS_LUA"
        cleanup_state_dir "$STATE_DIR"
        return 0
    fi

    if is_installed; then
        strip_block "$BINDINGS_LUA" "$BEGIN_MARKER" "$END_MARKER" || \
            warn "找不到結束標記，已刪至檔尾；請檢查 $BINDINGS_LUA"
        # 只有原本就冇呢個檔（.absent 快照）才用 restore_original 刪返個空殼；
        # 原本已存在（真快照）就唔可以複製返舊內容，否則會蓋掉 -i 之後嘅用戶修改。
        if [[ -f "$STATE_DIR/$LUA_SNAPSHOT_NAME.absent" ]]; then
            restore_original "$STATE_DIR" "$BINDINGS_LUA" "$LUA_SNAPSHOT_NAME"
            info "已移除 $BINDINGS_LUA（原本不存在，不留空殼）"
        else
            info "已從 $BINDINGS_LUA 移除自訂快捷鍵（其餘內容保留）"
        fi
        reload_and_verify
    else
        info "沒有找到已加入的自訂快捷鍵，跳過"
    fi
    cleanup_state_dir "$STATE_DIR"

    echo
    info "還原完成！"
    echo
}

# 顯示狀態
show_status() {
    echo -e "${CYAN}自訂快捷鍵設定狀態:${NC}"

    if [[ -f "$BINDINGS_LUA" ]]; then
        if is_installed; then
            echo -e "  ${GREEN}✓${NC} 自訂快捷鍵已安裝"
        else
            echo -e "  ${RED}✗${NC} 自訂快捷鍵未安裝"
        fi
    else
        echo -e "  ${YELLOW}!${NC} bindings.lua 不存在"
    fi
}

# 使用說明
usage() {
    echo "Usage: $SCRIPT_NAME [OPTION]"
    echo ""
    echo "Options:"
    echo "  -i, --install     安裝設定 (預設)"
    echo "  -f, --force       強制重寫自訂快捷鍵區塊（用於更新後重新套用）"
    echo "  -u, --uninstall   還原設定"
    echo "  -s, --status      顯示目前狀態"
    echo "  -h, --help        顯示此說明"
    echo ""
}

# 安裝模式
install() {
    info "開始設定自訂快捷鍵..."

    setup_hypr_keybindings "${1:-}"

    echo
    info "=============================="
    info "設定完成!"
    info "=============================="
    echo
    echo "新增的快捷鍵："
    echo '  CTRL + `           → 開啟剪貼簿管理員 (Omarchy 內建)'
    echo
    echo "剪貼簿管理員亦可用預設快捷鍵 SUPER+CTRL+V 開啟"
    echo
}

# 主程式
main() {
    case "${1:-}" in
        -u | --uninstall)
            uninstall
            ;;
        -s | --status)
            show_status
            ;;
        -h | --help)
            usage
            ;;
        -f | --force)
            install --force
            ;;
        -i | --install | "")
            install
            ;;
        *)
            error "未知選項: $1"
            ;;
    esac
}

main "$@"
