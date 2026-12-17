#!/bin/bash

# setup-all.sh
# 主程式：設定所有自訂設定 - macOS 風格 + 自訂快捷鍵
# Category: Main
# Description: Main orchestrator - runs all setup scripts

SCRIPT_NAME="$(basename "$0")"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Load shared library
source "$SCRIPT_DIR/lib/common.sh"
# Device helpers (current_device / get_script_device / script_applies_here)
# shellcheck disable=SC1091
source "$SCRIPT_DIR/lib/discovery.sh"

# ========================================
# Script Registry
# ========================================
# Structured data, built exactly once per run in init_script_registry():
#   ALL_SCRIPTS   — discovered scripts, discovery order (install/uninstall-all,
#                   status, usage iterate this)
#   CATEGORY_ORDER — unique categories in display order (menu grouping)
#   MENU_ENTRIES  — one entry per menu option: "script|mode|category|desc"
#                   strings, all install entries first, then all uninstall
#                   entries. desc is the last field so a '|' inside a
#                   description cannot corrupt the other fields; the option
#                   number is the entry's index + 1
#   MENU_INSTALL_COUNT — highest install option number
# No function re-derives the menu; they all read these arrays.
ALL_SCRIPTS=()
CATEGORY_ORDER=()
MENU_ENTRIES=()
MENU_INSTALL_COUNT=0

# Extract metadata from a script
get_script_metadata() {
    local script="$1"
    local key="$2"
    grep -E "^# $key:" "$SCRIPT_DIR/$script" | sed -E "s/^# $key:[[:space:]]*(.*)$/\1/" | head -1
}

# Get script category
get_script_category() {
    local script="$1"
    local category
    category=$(get_script_metadata "$script" "Category")
    echo "${category:-Other}"
}

# Get script description (discover_scripts() guarantees it is non-empty)
get_script_description() {
    get_script_metadata "$1" "Description"
}

# Discover all scripts by their declared metadata: any setup-*.sh / fix-*.sh
# in the repo root that carries BOTH "# Category:" and "# Description:"
# headers is discoverable. Scripts opt out of the menu with a "# Hidden: yes"
# header. Adding a new script with the headers is enough to appear in the menu,
# status list, and install/uninstall-all — no registration needed.

# A script is hidden from the menu when its "# Hidden:" header is yes/true/1
is_script_hidden() {
    local script="$1" hidden
    hidden=$(get_script_metadata "$script" "Hidden")
    [[ "$hidden" =~ ^[Yy]es$|^[Tt]rue$|^1$ ]]
}

# Fill ALL_SCRIPTS with every discoverable script, in discovery order
discover_scripts() {
    ALL_SCRIPTS=()
    local script script_base
    for script in "$SCRIPT_DIR"/setup-*.sh "$SCRIPT_DIR"/fix-*.sh; do
        [[ -f "$script" ]] || continue
        script_base=$(basename "$script")
        # Never discover the orchestrator itself
        [[ "$script_base" == "$SCRIPT_NAME" ]] && continue
        # Metadata headers are mandatory: no headers, no menu entry
        [[ -n "$(get_script_metadata "$script_base" "Category")" ]] || continue
        [[ -n "$(get_script_metadata "$script_base" "Description")" ]] || continue
        # "# Hidden: yes" keeps a script out of the menu/status
        is_script_hidden "$script_base" && continue
        ALL_SCRIPTS+=("$script_base")
    done
}

# Fill CATEGORY_ORDER with the unique categories of ALL_SCRIPTS, sorted by
# logical order (most frequently used first), unknown categories appended
group_scripts_by_category() {
    local seen=() script category cat
    for script in "${ALL_SCRIPTS[@]}"; do
        category=$(get_script_category "$script")
        if [[ " ${seen[*]} " != *" $category "* ]]; then
            seen+=("$category")
        fi
    done

    CATEGORY_ORDER=()
    for cat in "系統設定" "輸入法" "鍵盤" "快捷鍵" "容器工具" "修復工具" "Other"; do
        if [[ " ${seen[*]} " == *" $cat "* ]]; then
            CATEGORY_ORDER+=("$cat")
        fi
    done
    # Add any remaining categories
    for cat in "${seen[@]}"; do
        if [[ " ${CATEGORY_ORDER[*]} " != *" $cat "* ]]; then
            CATEGORY_ORDER+=("$cat")
        fi
    done
}

# Parse one "script|mode|category|desc" menu entry into the ME_* variables
parse_menu_entry() {
    IFS='|' read -r ME_SCRIPT ME_MODE ME_CATEGORY ME_DESC <<< "$1"
}

# Append one menu entry per script in <mode> (category order, discovery order
# within a category). Shared by the install and uninstall halves of the menu.
append_entries() {
    local mode="$1" category script
    for category in "${CATEGORY_ORDER[@]}"; do
        for script in "${ALL_SCRIPTS[@]}"; do
            [[ "$(get_script_category "$script")" == "$category" ]] || continue
            MENU_ENTRIES+=("$script|$mode|$category|$(get_script_description "$script")")
        done
    done
}

# Fill MENU_ENTRIES with the numbered menu options: install entries first,
# then uninstall entries in the same order. Option numbers are index + 1.
build_menu_options() {
    MENU_ENTRIES=()

    group_scripts_by_category

    append_entries "install"
    MENU_INSTALL_COUNT="${#MENU_ENTRIES[@]}"
    append_entries "uninstall"
}

# Build the whole registry once per run; every mode reads from these arrays
init_script_registry() {
    discover_scripts
    build_menu_options
}

# ========================================
# Menu Display
# ========================================

show_menu() {
    header "Glass Omarchy 自訂工具箱"
    echo ""

    local i last_category=""
    for i in "${!MENU_ENTRIES[@]}"; do
        parse_menu_entry "${MENU_ENTRIES[i]}"
        [[ "$ME_MODE" == "install" ]] || continue
        if [[ "$last_category" != "$ME_CATEGORY" ]]; then
            echo ""
            echo -e "\033[1;34m▼ ${ME_CATEGORY}\033[0m"
            last_category="$ME_CATEGORY"
        fi
        echo -e "  \033[0;32m$((i + 1))\033[0m. ${ME_DESC}"
    done

    echo ""
    echo -e "\033[1;34m▼ 還原設定\033[0m"
    for i in "${!MENU_ENTRIES[@]}"; do
        parse_menu_entry "${MENU_ENTRIES[i]}"
        [[ "$ME_MODE" == "uninstall" ]] || continue
        echo -e "  \033[0;32m$((i + 1))\033[0m. 還原 ${ME_DESC}"
    done

    echo ""
    echo -e "\033[1;34m▼ 全域動作\033[0m"
    local global_start=$((MENU_INSTALL_COUNT * 2 + 1))
    echo -e "  \033[0;32m$global_start\033[0m. 安裝所有設定"
    echo -e "  \033[0;32m$((global_start + 1))\033[0m. 還原所有設定"
    echo -e "  \033[0;32m$((global_start + 2))\033[0m. 顯示所有設定狀態"
    echo -e "  \033[0;32m0\033[0m. 離開"
    echo ""
}

# ========================================
# Actions
# ========================================

# Execute a single script and return its exit status unchanged, so callers can
# decide whether a failure is fatal (install_all) or just reported (menu).
run_script() {
    local script="$1"
    local mode="${2:-}"

    if [[ ! -f "$SCRIPT_DIR/$script" ]]; then
        warn "找不到 script: $script"
        return 1
    fi

    info "執行 $script..."
    bash "$SCRIPT_DIR/$script" "$mode"
}

# Report the scripts that failed, then exit non-zero when any did. The success
# header is printed only for a clean run, so a broken script can never masquerade
# as a completed install. Interactive mode passes "keep-running" so a failed
# run-all does not tear down the menu loop.
report_run_result() {
    local action="$1" success_header="$2" on_failure="$3"
    shift 3
    local failed=("$@")

    echo ""
    if (( ${#failed[@]} > 0 )); then
        header "${#failed[@]} 個腳本失敗：${failed[*]}"
        echo ""
        if [[ "$on_failure" == "keep-running" ]]; then
            echo "其餘設定已繼續處理；請檢查上述錯誤輸出。"
        else
            echo "請檢查上述錯誤輸出，修正後重新執行剩餘設定。"
            exit 1
        fi
        return 1
    fi

    header "$success_header"
    echo ""
    if [[ "$action" == "install" ]]; then
        echo "請重新登入以確保所有設定生效。"
    fi
    return 0
}

# Install all scripts. Second argument is "keep-running" when called from the
# interactive menu; the default (batch mode) exits non-zero on any failure.
install_all() {
    local on_failure="${1:-exit}"
    header "安裝所有設定"

    local script first=true
    local failed=()

    for script in "${ALL_SCRIPTS[@]}"; do
        if ! script_applies_here "$script"; then
            info "略過 $script (Device 唔適用本機: $(current_device))"
            continue
        fi
        $first || echo ""
        first=false
        if ! run_script "$script" "-i"; then
            failed+=("$script")
        fi
    done

    report_run_result "install" "所有設定安裝完成！" "$on_failure" "${failed[@]}"
}

# Uninstall all scripts
uninstall_all() {
    local on_failure="${1:-exit}"
    header "還原所有設定"

    if ! confirm "確定要還原所有設定嗎？"; then
        info "取消還原"
        return 0
    fi

    local script first=true
    local failed=()

    for script in "${ALL_SCRIPTS[@]}"; do
        $first || echo ""
        first=false
        if ! run_script "$script" "-u"; then
            failed+=("$script")
        fi
    done

    report_run_result "uninstall" "所有設定已還原！" "$on_failure" "${failed[@]}"
}

# Probe whether a script actually supports a status mode: run its usage
# output and look for an -s/--status option line. Never grep the script's
# source text — literals like "-s" in echo strings would false-positive.
script_supports_status() {
    local script="$1"
    bash "$SCRIPT_DIR/$script" -h 2>/dev/null | grep -Eq -- '^[[:space:]]*-s([,|[:space:]]|--status)'
}

# Show status for all scripts
show_status() {
    header "設定狀態"
    echo ""

    local script
    for script in "${ALL_SCRIPTS[@]}"; do
        if script_supports_status "$script"; then
            "$SCRIPT_DIR/$script" -s
            echo ""
        fi
    done
}

# ========================================
# Interactive Mode
# ========================================

# Resolve a menu choice number against the registry. On match, sets
# CHOICE_SCRIPT and CHOICE_MODE and returns 0; returns 1 when unknown.
get_script_by_choice() {
    local choice="$1"
    local i
    for i in "${!MENU_ENTRIES[@]}"; do
        if [[ "$((i + 1))" == "$choice" ]]; then
            parse_menu_entry "${MENU_ENTRIES[i]}"
            CHOICE_SCRIPT="$ME_SCRIPT"
            CHOICE_MODE="$ME_MODE"
            return 0
        fi
    done
    return 1
}

interactive_mode() {
    while true; do
        show_menu
        local global_start=$((MENU_INSTALL_COUNT * 2 + 1))
        local choice
        read -rp "請選擇 [0-$((global_start + 2))]: " choice

        case "$choice" in
            0)
                info "再見！"
                exit 0
                ;;
            "$global_start")
                install_all "keep-running"
                read -rp "按 Enter 繼續..."
                ;;
            $((global_start + 1)))
                uninstall_all "keep-running"
                read -rp "按 Enter 繼續..."
                ;;
            $((global_start + 2)))
                show_status
                read -rp "按 Enter 繼續..."
                ;;
            *)
                # Find the matching option
                if get_script_by_choice "$choice"; then
                    local mode_flag="-i"
                    [[ "$CHOICE_MODE" == "uninstall" ]] && mode_flag="-u"
                    run_script "$CHOICE_SCRIPT" "$mode_flag"
                    read -rp "按 Enter 繼續..."
                else
                    error "無效選項: $choice"
                fi
                ;;
        esac
        echo ""
    done
}

# ========================================
# Usage
# ========================================

usage() {
    echo "Usage: $SCRIPT_NAME [OPTION]"
    echo ""
    echo "Options:"
    echo "  -i, --install     安裝所有設定"
    echo "  -u, --uninstall   還原所有設定"
    echo "  -s, --status      顯示設定狀態"
    echo "  -m, --menu        互動選單模式 (預設)"
    echo "  -h, --help        顯示此說明"
    echo ""
    echo "Examples:"
    echo "  $SCRIPT_NAME              # 進入互動選單"
    echo "  $SCRIPT_NAME -i           # 安裝所有設定"
    echo "  $SCRIPT_NAME -u           # 還原所有設定"
    echo ""
    echo "可用的獨立指令碼:"
    local script desc
    for script in "${ALL_SCRIPTS[@]}"; do
        desc=$(get_script_description "$script")
        echo "  ./$script - $desc"
    done
}

# ========================================
# Main
# ========================================

main() {
    init_script_registry
    case "${1:-}" in
        -u|--uninstall)
            uninstall_all
            ;;
        -s|--status)
            show_status
            ;;
        -m|--menu|"")
            interactive_mode
            ;;
        -h|--help)
            usage
            ;;
        -i|--install)
            install_all
            ;;
        *)
            error "未知選項: $1"
            ;;
    esac
}

main "$@"
