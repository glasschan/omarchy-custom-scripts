# DOX framework

- DOX is highly performant AGENTS.md hierarchy installed here
- Agent must follow DOX instructions across any edits

## Purpose

The Rust implementation of the setup toolkit: the shared library, the command
line front-end and the graphical window.

## Ownership

Root owns the workspace definition (`../Cargo.toml`).
`crates/ocs-core` owns every setup behaviour and every file format.
`crates/ocs-cli` owns the command line surface.
`crates/ocs-gui` owns the window, the theme and the font loading.

## Local Contracts

- **`ocs-core` owns the behaviour.** `runner.rs` dispatches every action;
  the CLI and the window call it and add nothing of their own.
- **The menu is built from the module table.** `crates/ocs-cli/src/menu.rs`
  numbers its entries from `modules::MODULES`, so a module that is registered
  there shows up in the menu without a line of menu code. The menu asks for a
  line only when the terminal can answer; otherwise it prints the module
  list and exits, so it never blocks a script.
- **The window never blocks.** The window runs a module action on a worker
  thread and collects the output through the log sink in `ocs_core::log`.
  A function that blocks (a download, a service restart) belongs in the
  worker thread, never in the update loop.
- **The window is built out of three pieces.** `card` is a titled block of
  content, `primary_button` is the action that matters, and the navigation
  row is a module with its state and what it does. They all take their
  colours from the palette, so a new piece looks like the rest of the
  window. egui keeps room for the side panels but not for a bottom one, so
  the height of the actions and the log is worked out in the middle panel.
- **The window follows the desktop.** `theme.rs` reads the Omarchy palette
  from `~/.local/state/omarchy/current/theme/colors.toml` and applies it to
  the egui visuals; `fonts.rs` loads the desktop's current font first and
  the bundled Chinese face after it. Both are re-read while the window is
  open, so a theme switch shows up.
- **The font families are replaced, not appended to.** egui takes the first
  face in a family that has the glyph, and its built-in faces come first in
  the default list. Appending the desktop font leaves every Latin letter in
  the built-in font, so `fonts.rs` overwrites the whole chain: the desktop
  font, then the bundled Chinese face, then egui's icon faces.
- **A family that is not installed is not used.** `fonts.rs` reads fc-list,
  not fc-match: fc-match always answers, and for a family that does not
  exist its answer is a substitute. The window would then show a face that
  nobody asked for, with nothing to say so.
- **A module shows up in the window for free.** The module list, the status
  dots and the per-module options come from `modules.rs`, `status.rs` and
  the module's own options struct. A new module needs a row in
  `modules.rs` and nothing else in the window.
- **No new dependencies without a reason.** The core library uses only the
  standard library; the CLI adds `clap`; the window adds `eframe`. The
  core must stay usable without a display.

## Work Guidance

- A file the toolkit writes goes through `write_atomic`.
- An external command goes through `cmd`, with explicit arguments.
- A status line is a `status::StatusItem`; the CLI and the window render the
  same list.
- Comments explain why, in full sentences. The bash implementation in
  `../archive/` explains the reasoning behind the file formats; read it
  before changing one.

## Verification

- `cargo test --release` — unit tests.
- `cargo clippy --all-targets -- -D warnings` — the lint gate.
- `../test-e2e.sh` — the end to end harness, which also drives the window.
