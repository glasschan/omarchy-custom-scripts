#!/bin/bash
#
# discovery.sh - Shared script-discovery helpers for omarchy-custom-scripts
#
# Extracted from setup-all.sh so multiple front-ends (menu, wizard) can share
# the same discovery logic. Requires $SCRIPT_DIR to be set by the sourcing
# script (resolved from BASH_SOURCE, works regardless of cwd).
#
# Discovery contract: every setup/fix script declares "# Category:" and
# "# Description:" metadata headers; scripts lacking them are still found,
# falling back to "Other" / the second comment line.

# ========================================
# Script Discovery
# ========================================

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

# Get script description
get_script_description() {
    local script="$1"
    local desc
    desc=$(get_script_metadata "$script" "Description")
    if [[ -z "$desc" ]]; then
        # Fallback to second line comment
        desc=$(sed -n '2p' "$SCRIPT_DIR/$script" | sed -E 's/^# //')
    fi
    echo "${desc:-$script}"
}

# Get script device applicability (laptop|desktop|both, defaults to both)
get_script_device() {
    local script="$1"
    local device
    device=$(get_script_metadata "$script" "Device")
    device="${device:-both}"
    # Normalize to known values
    case "$device" in
        laptop|desktop) echo "$device" ;;
        *) echo "both" ;;
    esac
}

# ========================================
# Device Applicability
# ========================================

# 本機裝置類型 (laptop|desktop)
# 用 hostnamectl chassis 偵測;流動類型 (convertible/tablet/detachable 等)
# 當 laptop,偵測失敗亦當 laptop — touchpad 設定喺桌面機無害,寧可多裝
current_device() {
    local chassis
    chassis=$(hostnamectl chassis 2>/dev/null)
    case "$chassis" in
        desktop|server|mini|stick|vm|container) echo "desktop" ;;
        *) echo "laptop" ;;
    esac
}

# script (Device: laptop|desktop|both) 是否適用於本機
script_applies_here() {
    local dev
    dev=$(get_script_device "$1")
    [[ "$dev" == "both" || "$dev" == "$(current_device)" ]]
}

# Discover all setup/fix scripts with metadata, skipping Hidden: yes
discover_scripts() {
    local scripts=() script script_base hidden
    for script in "$SCRIPT_DIR"/setup-*.sh "$SCRIPT_DIR"/fix-*.sh; do
        [[ -f "$script" ]] || continue
        script_base=$(basename "$script")
        [[ "$script_base" == "setup-all.sh" ]] && continue
        if [[ -z "$(get_script_metadata "$script_base" "Category")" || -z "$(get_script_metadata "$script_base" "Description")" ]]; then
            continue
        fi
        hidden=$(get_script_metadata "$script_base" "Hidden")
        [[ "$hidden" =~ ^[Yy]es$|^[Tt]rue$|^1$ ]] && continue
        scripts+=("$script_base")
    done
    echo "${scripts[@]}"
}

# Group scripts by category
group_scripts_by_category() {
    local scripts=() categories=() sorted=() script category cat
    read -r -a scripts <<< "$(discover_scripts)"
    for script in "${scripts[@]}"; do
        category=$(get_script_category "$script")
        if [[ " ${categories[*]} " != *" $category "* ]]; then
            categories+=("$category")
        fi
    done
    for cat in "系統設定" "輸入法" "鍵盤" "快捷鍵" "遊戲相容" "容器工具" "修復工具" "Other"; do
        if [[ " ${categories[*]} " == *" $cat "* ]]; then
            sorted+=("$cat")
        fi
    done
    for cat in "${categories[@]}"; do
        if [[ " ${sorted[*]} " != *" $cat "* ]]; then
            sorted+=("$cat")
        fi
    done
    echo "${sorted[@]}"
}

# Get scripts in a category
get_scripts_in_category() {
    local category="$1" scripts=() result=() script script_cat
    read -r -a scripts <<< "$(discover_scripts)"
    for script in "${scripts[@]}"; do
        script_cat=$(get_script_category "$script")
        if [[ "$script_cat" == "$category" ]]; then
            result+=("$script")
        fi
    done
    echo "${result[@]}"
}
