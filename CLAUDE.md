# CLAUDE.md

Guidance for working on this repository. Read this before editing any code.

## What this is

The Omarchy custom setup toolkit, rewritten in Rust. It replaces the bash
scripts that used to live in the repository root (they are in `archive/` now,
kept as the reference the Rust code is checked against).

- `crates/ocs-core` — the library: every setup behaviour, every file
  format, the snapshot semantics and the marker block handling.
- `crates/ocs-cli` — the `ocs` command line tool.
- `crates/ocs-gui` — the `ocs-gui` window, built with egui.
- `packaging/build-appimage.sh` — the AppImage build.
- `test-e2e.sh` — the end to end harness.

The contracts live in `AGENTS.md` and the child docs; this file carries
the lessons that are easy to get wrong.

## Layout

`Cargo.toml` is the workspace root. The core library depends on nothing
but the standard library, so it can be used without a display and without the
window's dependencies. The CLI adds `clap`, the window adds `eframe`.

## Rust conventions

- **No shell.** Every external command goes through `ocs_core::cmd` with an
  explicit argument list. Nothing is interpolated into a shell string, so no
  value can be reinterpreted as syntax.
- **No panics on user input.** A module returns `Result`; the CLI turns an
  error into a message and a non-zero exit code.
- **Comments explain why.** The file formats are not obvious and the reasoning
  is not written down anywhere else, so a comment that says what the code
  does is worth less than one that says why it has to be that way.
- **The core library stays dependency-free.** A new dependency needs a reason
  that survives review.

## The rules that are easy to break

### The snapshot is taken once

`snapshot_original` records the pre-install state of a file under
`~/.local/state/omarchy-custom-scripts/<module>/` and never overwrites
it. A file that did not exist leaves an `.absent` marker, so the
uninstall removes the file instead of leaving an empty shell. A repeated
install must keep pointing at the true original, never at the state the
previous run produced.

The directory layout is shared with the bash implementation, so a machine set
up by either can be undone by the other. `test-e2e.sh` proves both
directions; if a change breaks that, the change is wrong.

### The marker block removal is bounded

`strip_block` takes the file, the BEGIN marker and the END marker, and
removes exactly that span. The END marker is not optional: without it the
whole rest of the file would go, and that is how a user lost the settings
they had appended after the block. When the END marker is missing, the
outcome is reported (`StripOutcome::Truncated`) instead of being silent.

The markers are matched as a substring, exactly as the bash version matched
them with `grep -F`. Both implementations therefore stop at the same
line, which is what the parity test checks.

### Writes are atomic

`write_atomic` writes to a temporary file in the same directory and
renames it over the target. A reader sees either the old file or the new
one, never a truncated mix of both. The bash version used `cp` and
heredocs, which left half-written config files behind when the process died
mid-write.

### fontconfig: never `qual="any"` on a generic family

`48-guessfamily.conf` and `49-sansserif.conf` append `sans-serif` and
`monospace` to explicit family queries. A rule that tests a generic
family with `qual="any"` therefore matches almost every lookup, and
fontconfig returns one family for everything. Strata discards the substituted
family when it loads the CJK fallback, and the Chinese text turns into empty
boxes.

The generic families are matched with `qual="first"` (`Liberation Sans` first,
because that is what Omarchy assigns `sans-serif` to, then `sans-serif` as the
stock fallback), and the Han fallback is scoped with a charset rule for the
sample fontique uses.

### The input method is not a separate English input method

The fcitx5 profile keeps only `rime`; English goes through rime's
`ascii_mode` and the right shift key toggles. The profile is compared
by meaning, not by bytes, because fcitx5 rewrites the file (comments, order)
while it runs.

`kb_options` has to stay `compose:caps`. The v4 default adds
`shift:both_capslock_cancel`, which breaks rime's alone-shift detection
at the XKB level, so the keyboard module overrides it.

### fcitx5 has to be stopped before the profile is written

fcitx5 writes its in-memory profile back to the disk when it exits. The
profile is therefore written after the service is stopped, and the install
restarts it afterwards.

## Working on the window

- The update loop must not block. A setup step runs on a worker thread and
  reports through the log sink in `ocs_core::log`.
- The window follows the Omarchy palette in
  `~/.local/state/omarchy/current/theme/colors.toml` and the font
  `omarchy font current` reports. egui does not repaint on its own, so
  the palette is applied on every frame rather than only when it changes.
- egui takes the first face in a family that has the glyph, and its built-in
  faces come first in the default list, so the window replaces the whole font
  family list instead of appending to it. Appending leaves every Latin letter
  in the built-in font and the desktop font is never used.
- A font family that is not installed is skipped rather than substituted:
  `fc-list` says what exists, while `fc-match` always answers and its answer
  for a missing family is some other font.
- The app id is `omarchy-custom-settings`; the `window-float` module writes
  the Hyprland rule that makes the window float. A window rule that sets a
  size is in physical pixels, so the rule leaves the size to the application.

## Testing

`cargo test --release` covers the pure functions. `./test-e2e.sh` covers
everything else: it runs the real binaries in a sandboxed HOME with every
privileged and system binary stubbed, installs every module twice, uninstalls
it, compares the output with the bash implementation byte for byte and
checks that either implementation can undo the other.

Do not edit a script while it is running; bash reads a script as it goes, so
the edit lands in the middle of the run.
