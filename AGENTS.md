# DOX framework

- DOX is highly performant AGENTS.md hierarchy installed here
- Agent must follow DOX instructions across any edits

## Purpose

Personal Omarchy (Arch + Hyprland) setup toolkit, rewritten in Rust. It
restores the user's desktop environment after a reinstall: fonts, Chromium
scale, input method (fcitx5-rime), keyboard and trackpad defaults, window
rules and shortcuts. It ships a command line tool and a graphical window, and
both are packaged as AppImages for x86_64 and aarch64.

The bash implementation this replaces is kept in `archive/` as the reference
the Rust code was checked against. It is not wired into CI and must not grow.

## Ownership

Root owns: `Cargo.toml` / `Cargo.lock` (the workspace), `crates/` (the
implementation), `packaging/` (the AppImage build), `fonts/` (the bundled
MiSans and OPPO Sans files), `test-e2e.sh` (the end to end harness),
`README.md`, `CLAUDE.md`, `docs/`, `.github/workflows/ci.yml`.
`archive/` is owned by its child doc below.

## Local Contracts

- **One implementation, two front-ends.** Every action lives in
  `crates/ocs-core`; `ocs-core::runner` is the only place that knows how to
  install, uninstall or report a module. The CLI (`crates/ocs-cli`) and the
  window (`crates/ocs-gui`) both go through it, so they cannot drift apart.
- **Install, uninstall, status.** Each module supports `--install`,
  `--uninstall` and `--status`; the CLI keeps the old `-i`, `-u`, `-s`
  and `-h` flags, and the last action flag on the command line wins.
- **No argument opens the menu.** `ocs` without a subcommand shows the
  numbered menu the bash `setup-all.sh` showed: install one module, restore
  one module, install everything, restore everything, show the status. Without
  a terminal to answer the prompt on it prints the module list and exits, so
  it never hangs in a pipe or a script.
- **Idempotency is mandatory.** Running the install twice must leave every
  file byte-identical (no duplicate lines, no stacking); the uninstall must
  return each file to its exact pre-install state, and a file that did not
  exist before must not exist afterwards.
- **A module says what it does and what it changes.** `ModuleSpec` carries a
  description and the list of files, settings and packages the module
  touches. Somebody who just installed the toolkit has to be able to read
  that and know what will happen on their machine, so it lives with the
  module. A module that says nothing is a bug, and the unit tests say so.
- **The snapshot directory is shared with the bash implementation.**
  `~/.local/state/omarchy-custom-scripts/<module>/` holds the pre-install
  copies (`<name>` for a file, `<name>.absent` for a file that did not
  exist). A snapshot is taken the first time a file changes and is never
  overwritten, so a repeated install keeps pointing at the true original.
  Because the layout is shared, either implementation can undo the other's
  install; `test-e2e.sh` proves both directions.
- **Hyprland Lua configs are only ever appended to.** A module writes a block
  between `-- BEGIN ... (setup-X.sh)` and `-- END ... (setup-X.sh)` marker
  comments; the uninstall removes exactly that span and leaves anything the
  user appended afterwards. A missing END marker is reported, never silently
  truncated.
- **Never edit** `/usr/share/omarchy/` or `~/.local/share/omarchy/`
  (Omarchy defaults); user configs live in `~/.config/...`; the uninstall
  reverts only what the toolkit changed.
- **fontconfig rules must not use `qual="any"` on generic family names
  (`sans-serif`, `monospace`): fontconfig appends generics to explicit
  family queries, so it hijacks named families and breaks the CJK fallback in
  Strata. Generic families are matched with `qual="first"`.
- **No interactive prompts during an install**, except the font family and
  size, which are only asked on a terminal and only when the caller gave no
  explicit option.
- **The window never blocks.** The graph runs every setup step on a worker
  thread and shows its output in the log pane; the interface stays
  responsive while a package downloads or Rime rebuilds.
- **The window floats.** The app id is `omarchy-custom-settings` and the
  `window-float` module writes the Hyprland rule that floats it. The rule
  lives in the user's `~/.config/hypr/hyprland.lua`, not in an Omarchy
  default.
- **The interface uses the desktop's font.** The font chain is the font
  Omarchy is using right now (`omarchy font current`, then the GTK
  interface font), then the bundled OPPO Sans for Chinese, then MiSans, then
  any CJK font the system has. egui's own fonts are the last resort.
- **Privileged steps need a terminal or a desktop.** The CLI asks for a
  password on the terminal; the window uses `pkexec` so the desktop draws
  the dialog.

## Work Guidance

- Working on the window: read `docs/ui-guidelines.md` before changing
  `crates/ocs-gui`. It records the layout, derived theme colours, button
  hierarchy, status encoding, option/status consistency, copy and
  verification rules for the window.
- Adding a module: write `crates/ocs-core/src/<name>.rs` with the install,
  uninstall and status functions; register it in `modules.rs` (metadata and
  category), `runner.rs` (the dispatch), `status.rs` (the status lines),
  and add a subcommand in `crates/ocs-cli/src/main.rs`. The window picks it
  up from the same tables, so no window code is needed for a plain module.
- Adding a Hyprland rule: use `marker::strip_block` with both markers, and
  keep the rule in a user config file.
- Writing a file: use `write_atomic`, so a reader never sees a half-written
  config.
- The window and the core agree on the family and the size through
  `fonts::Options::env_font_name` and `env_font_size`. The core reads those
  as: the caller has already decided, do not prompt and do not fall back. A
  window choice that does not travel that way is replaced by the default,
  which is how the size slider ended up doing nothing.
- Running an external command: go through `cmd`, with explicit arguments.
  Nothing is passed through a shell, so no value can be reinterpreted.
- The retired bash implementation still holds the reasoning behind some
  behaviour; read it in `archive/` before changing a file format.

## Verification

- `cargo test --release` — unit tests for the parts that are pure functions
  (marker removal, snapshot semantics, the fontconfig template).
- `cargo clippy --all-targets -- -D warnings` — the lint gate.
- `./test-e2e.sh` — the end to end harness. It installs every module twice,
  uninstalls it, compares the output with the bash implementation byte for
  byte, checks that either implementation can undo the other, and checks the
  command line contract and the AppImage. It stubs every privileged and
  system binary, so it never touches the machine it runs on.
- `./packaging/build-appimage.sh x86_64` and `... aarch64` — the AppImage
  build. The aarch64 build cross-compiles with clang and lld against a
  sysroot assembled from the Debian arm64 packages.
- CI runs all three on every push (see `.github/workflows/ci.yml`).

## Child DOX Index

- `crates/AGENTS.md` — the Rust workspace: the core library, the CLI and the
  window. Read before editing any code under `crates/`.
- `packaging/AGENTS.md` — the AppImage build. Read before editing anything
  under `packaging/`.
- `archive/AGENTS.md` — the retired bash implementation, kept as the
  reference the Rust code was checked against.
