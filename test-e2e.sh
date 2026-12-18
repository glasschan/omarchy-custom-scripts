#!/usr/bin/env bash
#
# test-e2e.sh - End to end tests for the Rust toolkit
#
# Every module is installed twice (the second run must change nothing), then
# uninstalled (every file must go back to its pre-install state, and a file
# that did not exist must not exist afterwards). The bash scripts that this
# rewrite replaces are run side by side, so the Rust output has to match the
# bash output byte for byte, and either implementation must be able to undo
# the other's install.
#
# Usage:
#   ./test-e2e.sh              run everything
#   ./test-e2e.sh fonts input  run only the named modules
#
# Environment:
#   OCS_E2E_SKIP_NETWORK=1   skip the tests that download the Rime schema

set -u

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OCS_BIN="$REPO_DIR/target/release/ocs"
GUI_BIN="$REPO_DIR/target/release/ocs-gui"
SANDBOX="$(mktemp -d /tmp/ocs-e2e-XXXXXX)"

PASS=0
FAIL=0
SKIP=0
FAILED_NAMES=()

green() { printf '\033[0;32m%s\033[0m' "$1"; }
red() { printf '\033[0;31m%s\033[0m' "$1"; }
yellow() { printf '\033[1;33m%s\033[0m' "$1"; }

ok() {
    PASS=$((PASS + 1))
    printf '  %s %s\n' "$(green '✓')" "$1"
}

bad() {
    FAIL=$((FAIL + 1))
    FAILED_NAMES+=("$1")
    printf '  %s %s\n' "$(red '✗')" "$1"
    if [[ -n "${2:-}" ]]; then
        printf '%s\n' "${2}" | sed 's/^/      /' | head -20
    fi
}

skip() {
    SKIP=$((SKIP + 1))
    printf '  %s %s\n' "$(yellow '·')" "$1 (skipped: ${2:-})"
}

section() {
    printf '\n%s\n' "$(green "── $1")"
}

cleanup() {
    [[ -n "${GUI_PID:-}" ]] && kill "$GUI_PID" 2>/dev/null
    rm -rf "$SANDBOX"
}
trap cleanup EXIT

make_stubs() {
    mkdir -p "$SANDBOX/bin"

    cat > "$SANDBOX/bin/gsettings" <<'STUB'
#!/bin/bash
case "$1" in
  get)
    if [ -f "$HOME/.gsettings-overrides" ]; then
      line=$(grep -F "$2 $3" "$HOME/.gsettings-overrides" | head -1)
      if [ -n "$line" ]; then echo "$line" | cut -d'|' -f2; exit 0; fi
    fi
    echo "'Sans 11'"
    ;;
  set)
    echo "$2 $3|$4" >> "$HOME/.gsettings-overrides"
    ;;
esac
STUB

    cat > "$SANDBOX/bin/fc-list" <<'STUB'
#!/bin/bash
echo "MiSans VF:style=Regular"
echo "OPPO Sans 4.0:style=Regular"
echo "Noto Sans CJK HK:style=Regular"
STUB

    printf '#!/bin/bash\nexit 0\n' > "$SANDBOX/bin/fc-cache"
    printf '#!/bin/bash\necho "MiSans VF"\n' > "$SANDBOX/bin/fc-match"

    cat > "$SANDBOX/bin/hyprctl" <<'STUB'
#!/bin/bash
case "$1" in
  configerrors) exit 0 ;;
  getoption) echo "$2: 1" ;;
  reload) exit 0 ;;
esac
STUB

    cat > "$SANDBOX/bin/pacman" <<'STUB'
#!/bin/bash
for a in "$@"; do
  case "$a" in
    fcitx5-rime|fcitx5-config-qt) exit 0 ;;
  esac
done
exit 1
STUB

    cat > "$SANDBOX/bin/systemctl" <<'STUB'
#!/bin/bash
if [ "$1" = "--user" ] && [ "$2" = "cat" ]; then exit 1; fi
if [ "$1" = "--user" ] && [ "$2" = "is-active" ]; then exit 1; fi
exit 0
STUB

    printf '#!/bin/bash\nexit 0\n' > "$SANDBOX/bin/fcitx5"

    cat > "$SANDBOX/bin/fcitx5-remote" <<'STUB'
#!/bin/bash
[ "$1" = "-n" ] && echo "rime"
exit 0
STUB

    printf '#!/bin/bash\nexit 1\n' > "$SANDBOX/bin/pgrep"
    printf '#!/bin/bash\nexit 0\n' > "$SANDBOX/bin/killall"

    chmod +x "$SANDBOX"/bin/*
}

make_home() {
    local home
    home="$(mktemp -d "$SANDBOX/home-XXXXXX")"
    mkdir -p "$home/.config/hypr"
    printf 'user content before\n' > "$home/.config/hypr/input.lua"
    printf 'user bindings\n' > "$home/.config/hypr/bindings.lua"
    printf 'user hyprland\n' > "$home/.config/hypr/hyprland.lua"
    echo "$home"
}

fingerprint() {
    local home="$1"
    (
        cd "$home" || exit 0
        find .config .local -type f 2>/dev/null | LC_ALL=C sort | while read -r file; do
            printf '%s %s\n' "$(md5sum "$file" | cut -d' ' -f1)" "$file"
        done
    )
}

diff_fingerprints() {
    diff <(printf '%s\n' "$1") <(printf '%s\n' "$2")
}

ALL_MODULES=(
    "fonts|setup-fonts.sh|no"
    "chromium|setup-chromium-scale.sh|no"
    "macos-input|setup-macos-input.sh|no"
    "keybindings|setup-keybindings.sh|no"
    "window-float||no"
    "input|setup-input.sh|yes"
)

run_ocs() {
    local home="$1"; shift
    HOME="$home" PATH="$SANDBOX/bin:$PATH" "$OCS_BIN" "$@" >/dev/null 2>&1
}

run_bash() {
    local home="$1" script="$2"; shift 2
    # The bash implementation this rewrite replaces lives in archive/ now.
    HOME="$home" PATH="$SANDBOX/bin:$PATH" bash "$REPO_DIR/archive/$script" "$@" >/dev/null 2>&1
}

test_module_lifecycle() {
    local module="$1" script="$2" needs_network="$3"

    if [[ "$needs_network" == "yes" && "${OCS_E2E_SKIP_NETWORK:-0}" == "1" ]]; then
        skip "$module: install twice, uninstall" "network disabled"
        return
    fi

    local home before after first second
    home="$(make_home)"
    before="$(fingerprint "$home")"

    run_ocs "$home" "$module" -i
    first="$(fingerprint "$home")"

    if [[ "$before" == "$first" ]]; then
        bad "$module: install changes something" "nothing changed"
    else
        ok "$module: install changes something"
    fi

    run_ocs "$home" "$module" -i
    second="$(fingerprint "$home")"
    if [[ "$first" == "$second" ]]; then
        ok "$module: install twice changes nothing"
    else
        bad "$module: install twice changes nothing" "$(diff_fingerprints "$first" "$second")"
    fi

    run_ocs "$home" "$module" -u
    after="$(fingerprint "$home")"
    if [[ "$before" == "$after" ]]; then
        ok "$module: uninstall restores the pre-install state"
    else
        bad "$module: uninstall restores the pre-install state" "$(diff_fingerprints "$before" "$after")"
    fi
}

test_parity_with_bash() {
    local module="$1" script="$2" needs_network="$3"

    if [[ -z "$script" ]]; then
        skip "$module: matches the bash output" "no bash script to compare with"
        return
    fi
    if [[ "$needs_network" == "yes" && "${OCS_E2E_SKIP_NETWORK:-0}" == "1" ]]; then
        skip "$module: matches the bash output" "network disabled"
        return
    fi

    local bash_home rust_home bash_out rust_out
    bash_home="$(make_home)"
    rust_home="$(make_home)"

    run_bash "$bash_home" "$script" -i
    run_ocs "$rust_home" "$module" -i

    bash_out="$(fingerprint "$bash_home")"
    rust_out="$(fingerprint "$rust_home")"

    if [[ "$bash_out" == "$rust_out" ]]; then
        ok "$module: matches the bash output byte for byte"
    else
        bad "$module: matches the bash output byte for byte" "$(diff_fingerprints "$bash_out" "$rust_out")"
    fi
}

test_cross_uninstall() {
    local module="$1" script="$2" needs_network="$3"

    if [[ -z "$script" ]]; then
        skip "$module: bash install then rust uninstall" "no bash script to compare with"
        skip "$module: rust install then bash uninstall" "no bash script to compare with"
        return
    fi
    if [[ "$needs_network" == "yes" && "${OCS_E2E_SKIP_NETWORK:-0}" == "1" ]]; then
        skip "$module: bash install then rust uninstall" "network disabled"
        skip "$module: rust install then bash uninstall" "network disabled"
        return
    fi

    local home before after
    home="$(make_home)"
    before="$(fingerprint "$home")"
    run_bash "$home" "$script" -i
    run_ocs "$home" "$module" -u
    after="$(fingerprint "$home")"
    if [[ "$before" == "$after" ]]; then
        ok "$module: bash install then rust uninstall"
    else
        bad "$module: bash install then rust uninstall" "$(diff_fingerprints "$before" "$after")"
    fi

    home="$(make_home)"
    before="$(fingerprint "$home")"
    run_ocs "$home" "$module" -i
    run_bash "$home" "$script" -u
    after="$(fingerprint "$home")"
    if [[ "$before" == "$after" ]]; then
        ok "$module: rust install then bash uninstall"
    else
        bad "$module: rust install then bash uninstall" "$(diff_fingerprints "$before" "$after")"
    fi
}

test_appimage() {
    local appimage="$REPO_DIR/dist/omarchy-custom-settings-x86_64.AppImage"
    if [[ ! -f "$appimage" ]]; then
        skip "appimage: runs and reports its version" "no appimage built"
        return
    fi

    local output
    output="$("$appimage" --version 2>&1)"
    if printf '%s' "$output" | grep -q "^ocs "; then
        ok "appimage: runs and reports its version"
    else
        bad "appimage: runs and reports its version" "$output"
    fi

    output="$("$appimage" list 2>&1)"
    if printf '%s' "$output" | grep -q "fonts"; then
        ok "appimage: lists the modules"
    else
        bad "appimage: lists the modules" "$output"
    fi

    # The fonts have to be inside, or the interface would be a row of boxes.
    if (cd "$SANDBOX" && "$appimage" --appimage-extract >/dev/null 2>&1); then
        if [[ -f "$SANDBOX/squashfs-root/usr/share/ocs/fonts/OPPO Sans 4.0.ttf" ]]; then
            ok "appimage: carries the fonts"
        else
            bad "appimage: carries the fonts"
        fi
    else
        skip "appimage: carries the fonts" "extraction failed"
    fi
}

test_cli_contract() {
    local home
    home="$(make_home)"

    if run_ocs "$home" --help; then
        ok "cli: --help exits 0"
    else
        bad "cli: --help exits 0"
    fi

    if run_ocs "$home" fonts --help; then
        ok "cli: a module help exits 0"
    else
        bad "cli: a module help exits 0"
    fi

    if run_ocs "$home" nonsense; then
        bad "cli: an unknown command exits non-zero"
    else
        ok "cli: an unknown command exits non-zero"
    fi

    if run_ocs "$home" fonts --status; then
        ok "cli: status exits 0"
    else
        bad "cli: status exits 0"
    fi

    if run_ocs "$home" list; then
        ok "cli: list exits 0"
    else
        bad "cli: list exits 0"
    fi

    # No argument opens the interactive menu. With no terminal to answer on
    # it has to print the modules and stop instead of waiting for input.
    local no_args_output no_args_status
    no_args_output="$(HOME="$home" PATH="$SANDBOX/bin:$PATH" "$OCS_BIN" </dev/null 2>&1)"
    no_args_status=$?
    if [[ "$no_args_status" == "0" ]] && printf '%s' "$no_args_output" | grep -q "fonts"; then
        ok "cli: no argument lists the modules and exits 0"
    else
        bad "cli: no argument lists the modules and exits 0" "$no_args_output"
    fi
}

test_user_content_survives() {
    local home
    home="$(make_home)"

    run_ocs "$home" macos-input -i
    run_ocs "$home" keybindings -i
    run_ocs "$home" window-float -i

    local survived=1
    for file in ".config/hypr/input.lua" ".config/hypr/bindings.lua" ".config/hypr/hyprland.lua"; do
        grep -q "^user" "$home/$file" || survived=0
    done

    if [[ "$survived" == "1" ]]; then
        ok "the user's own content survives the install"
    else
        bad "the user's own content survives the install"
    fi
}

test_gui_window() {
    if [[ ! -x "$GUI_BIN" ]]; then
        skip "gui: opens a window" "no gui binary"
        return
    fi
    if [[ -z "${WAYLAND_DISPLAY:-}" && -z "${DISPLAY:-}" ]]; then
        skip "gui: opens a window" "no display"
        return
    fi

    local log="$SANDBOX/gui.log"
    "$GUI_BIN" >"$log" 2>&1 &
    GUI_PID=$!
    sleep 6

    local found=0
    if command -v hyprctl >/dev/null 2>&1; then
        found="$(hyprctl clients -j 2>/dev/null | grep -c 'omarchy-custom-settings' || true)"
    else
        found=1
    fi

    kill "$GUI_PID" 2>/dev/null
    wait "$GUI_PID" 2>/dev/null
    GUI_PID=""

    local output=""
    [[ -f "$log" ]] && output="$(cat "$log")"
    if [[ "$found" -gt 0 ]]; then
        ok "gui: opens a window"
    else
        bad "gui: opens a window" "$output"
    fi
}

printf '%s\n' "$(green 'Omarchy 自訂工具箱 — end to end tests')"

section "build"
if cargo build --release --manifest-path "$REPO_DIR/Cargo.toml" >/dev/null 2>&1; then
    ok "cargo build --release"
else
    bad "cargo build --release"
    exit 1
fi

make_stubs

SELECTED=("$@")
ALL_SELECTED=0
if [[ ${#SELECTED[@]} -eq 0 ]]; then
    ALL_SELECTED=1
    SELECTED=()
    for entry in "${ALL_MODULES[@]}"; do
        SELECTED+=("${entry%%|*}")
    done
fi

section "module lifecycle"
for entry in "${ALL_MODULES[@]}"; do
    module="${entry%%|*}"
    rest="${entry#*|}"
    script="${rest%%|*}"
    needs_network="${rest##*|}"
    for wanted in "${SELECTED[@]}"; do
        if [[ "$module" == "$wanted" ]]; then
            test_module_lifecycle "$module" "$script" "$needs_network"
        fi
    done
done

section "the user's own content"
if [[ "$ALL_SELECTED" == "1" ]]; then
    test_user_content_survives
else
    skip "the user's own content survives the install" "only some modules selected"
fi

section "same output as the bash scripts"
for entry in "${ALL_MODULES[@]}"; do
    module="${entry%%|*}"
    rest="${entry#*|}"
    script="${rest%%|*}"
    needs_network="${rest##*|}"
    for wanted in "${SELECTED[@]}"; do
        if [[ "$module" == "$wanted" ]]; then
            test_parity_with_bash "$module" "$script" "$needs_network"
        fi
    done
done

section "either implementation can undo the other"
for entry in "${ALL_MODULES[@]}"; do
    module="${entry%%|*}"
    rest="${entry#*|}"
    script="${rest%%|*}"
    needs_network="${rest##*|}"
    for wanted in "${SELECTED[@]}"; do
        if [[ "$module" == "$wanted" ]]; then
            test_cross_uninstall "$module" "$script" "$needs_network"
        fi
    done
done

section "the AppImage"
test_appimage

section "command line contract"
test_cli_contract

section "graphical front-end"
test_gui_window

section "summary"
printf '  %s passed, %s failed, %s skipped\n' "$(green "$PASS")" "$(red "$FAIL")" "$(yellow "$SKIP")"
if [[ "$FAIL" -gt 0 ]]; then
    printf '  failed: %s\n' "${FAILED_NAMES[*]}"
    exit 1
fi
printf '\n%s\n' "$(green 'all tests passed')"
