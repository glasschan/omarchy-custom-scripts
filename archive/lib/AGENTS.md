# lib/ — Shared Library

## Purpose

Shared helpers sourced by every script in the archive. Eliminates code duplication across the setup/fix scripts.

Retired: the Rust toolkit replaced these scripts, and nothing runs them any
more. They stay as the reference for the file formats and the snapshot
semantics; see ../AGENTS.md.

## Ownership

- `common.sh` — logging (`info`/`warn`/`error`/`detail`/`header`), package management (`check_package`/`install_package`), `confirm()`, state snapshots (`snapshot_original`/`restore_original`/`cleanup_state_dir`, all `<state_dir> <file> <name>` except cleanup which takes `<state_dir>`), `strip_block()` (marker-block removal for v4 Lua configs)
- `discovery.sh` — script discovery metadata (`get_script_category`/`get_script_description`) and device filtering (`get_script_device`/`current_device`/`script_applies_here`); shared by `setup-all.sh` and `install-wizard.sh`. Requires caller's `$SCRIPT_DIR`; discovery scans `setup-*.sh`/`fix-*.sh` with Category + Description and skips `# Hidden: yes`

## Local Contracts

- Must stay generic: no script-specific logic, no assumptions beyond `SCRIPT_DIR`
- Every public helper must have at least one caller script; unused helpers are deleted, not parked (`create_backup` is the one exception: only `archive/` still calls it, and `lint.sh` R2 keeps it out of active scripts)
- `strip_block <file> <begin_marker> [<end_marker>]` is the single marker-block removal implementation; setup scripts pass their own config path and markers. With an END marker it deletes only the BEGIN..END span (returns 1 if END is missing and it fell back to truncating to EOF), so anything the user appended after the block survives
- `snapshot_original <state_dir> <file> <name>` is the single pre-install snapshot implementation (`state_dir` = `~/.local/state/omarchy-custom-scripts/<script>`, defined per-script): never overwrites an existing snapshot, `<name>.absent` marks a file that didn't exist; `restore_original` skips when no snapshot exists ("`-i` didn't change it"), `cleanup_state_dir` removes the dir plus its empty parent. Callers: `setup-input.sh`, `setup-fonts.sh`, `setup-chromium-scale.sh`, `setup-macos-input.sh`, `setup-keybindings.sh`. The Hyprland scripts use the snapshot only as an absence record: a real snapshot is never copied back (that would clobber user edits after `-i`); only `<name>.absent` triggers file removal on `-u`
- `common.sh` intentionally has NO `set -e` — guards rely on commands like `grep` returning 1; individual scripts add their own error handling
- Scripts load it via `source "$SCRIPT_DIR/lib/common.sh"` (`SCRIPT_DIR` resolved from `BASH_SOURCE`, so it works regardless of cwd)
- Never executed directly

## Work Guidance

- Adding a helper here adds a contract for every consumer script; extend an existing helper before adding a new one

## Verification

- No standalone framework; helpers are exercised by `test-idempotency.sh` at the repo root and by structural rules in `./lint.sh` (R1 checks every `strip_block` call passes an END marker; R2 forbids `create_backup`; R5 forbids writing `keyboard-*` into the fcitx5 profile)

## Child DOX Index

(none)
