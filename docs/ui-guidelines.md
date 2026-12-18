# UI guidelines — `ocs-gui`

The rules the window in `crates/ocs-gui` is built from. They describe the
incumbent visual world, not a generic dashboard: read this before adding a
module option, a status line, a button, or a colour.

The window is a native **egui** app, not a web page. There is no DOM, CSS, or
browser detector; the surface is the palette, the desktop font chain, and the
three regions of the window.

## Visual world

- Follow the live Omarchy palette in
  `~/.local/state/omarchy/current/theme/colors.toml`. Both dark and light
  palettes ship and both must stay readable.
- Use the desktop font chain (`fonts.rs`): `omarchy font current` (or the GTK
  interface font), then bundled OPPO Sans/MiSans, then a system CJK face.
  Do not replace it with egui's built-in faces or hard-code a display font.
- The window speaks Cantonese (`安裝「字體」`, `會改動`, `未有輸出`). Technical
  identifiers and paths (`~/.config/hypr/input.lua`, `gsettings`) stay as
  written because users need to recognise them.
- Keep the product's disclosure contract: every module says what it does and
  what it changes (`ModuleSpec::description` / `changes`), and the window shows
  `會改動` and `目前狀態` in the same view as the action.

## Layout skeleton

```
Panel::top("header")       66 pt   title + device line + global install
Panel::left("modules")     264 pt  category groups + module rows
Panel::bottom("footer")            action row + run log
CentralPanel                       module title, description, cards
```

- Panels must be added **before** `CentralPanel`; egui gives the central
  panel whatever remains.
- Actions and log live in the bottom panel so the primary action never moves
  when the module content changes height. Do not compute content heights by
  hand or put actions inside the central scroll area.
- The central area is one vertical `ScrollArea` with
  `auto_shrink([false, false])`, bottom padding, and the non-floating solid
  scrollbar from `theme::apply`. Content may scroll at 840×560; the scrollbar
  and padding are how the user knows there is more.
- `card()` is the only card container: card fill, 10 pt radius, 14/10 inner
  margin, 1 pt `theme.border()`, full row width.
- Use the default egui spacing scale and tight groups: `field_label()` before
  controls, 6 pt between option rows, 10 pt between cards.

## Colour: never use a raw palette field as text

Palettes are written for terminals where `muted` and `dark_foreground` are
allowed to be faint. Several light themes ship with those below 2:1 on the
background, so widgets use derived colours from `Theme`:

| Need | Method |
|---|---|
| Card surface | `theme.card_background()` (dark: between panel and widget fill; light: a shade darker than panel) |
| Body copy | `theme.text_secondary()` (≥ 4.5:1 on the card) |
| Metadata / hints | `theme.text_muted()` (≥ 4.5:1 on the card) |
| Card outline / separators | `theme.border()` |
| Control border (checkbox, secondary button) | `theme.control_stroke()` |
| Sidebar hover | `theme.hover_background()` |
| Log surface | `theme.log_background()` |
| Text on accent fill | `theme.on_fill(fill)` |
| Semantic icon/log/text colour | `theme.readable_on(colour, base, min_ratio)` |

Rules:

- Never write `theme.muted`, `theme.dark_foreground`, `theme.red`, or
  `theme.green` directly on a label; choose the method above. For icons use
  `readable_on(..., 3.0)`; for text use `4.5`.
- Hover/pressed/disabled states of the custom buttons are already defined in
  `action_button`. Do not add a second button style.
- `Theme::load` reads `dark_background` separately from
  `darker_background`; both keys exist in shipped themes. Do not merge them
  again.
- The `Theme::apply` function sets egui visuals and the solid scroll style on
  every frame (egui only repaints on demand; do not move this behind a
  "theme changed" check).

## Buttons and actions

Use `action_button(theme, ui, text, kind, enabled)` from `main.rs`. It paints
consistent 30 pt controls (24 pt for `Quiet`) with hover, pressed, disabled,
focus ring, cursor, and accessibility label.

| Kind | Use |
|---|---|
| `Primary` | The one accent-filled action on the screen: install/apply the selected module. Label is dynamic: `安裝「{module.title}」`. |
| `Outline` | The window-wide action in the header: `安裝所有設定`. Accent outline, not filled, so it does not compete with `Primary`. |
| `Secondary` | Neutral actions: `取消`, `重新整理狀態`. |
| `Danger` | Destructive action: `還原`. Red outline/text via `readable_on(..., red, ...)`; opens a confirmation modal. |
| `Quiet` | Compact inline action: `清除` in the log header. Disabled when the log is empty. |

- Only **one** accent-filled primary may be visible at a time.
- Enabled modules are idempotent; do not add a confirmation to per-module
  install. Global install (`Confirm::InstallAll`) and restore
  (`Confirm::Uninstall`) ask once through `egui::Modal`.
- The modal has a short factual title/body, `取消` as `Secondary`, and the
  confirm action as `Primary` (install all) or `Danger` (restore). Escape,
  clicking the backdrop, or `取消` dismisses it.
- Never call `Action::Uninstall` or `install_all` directly from a click
  handler; go through `Confirm` and then `pending` / `self.start`.

## Status

Status comes from `ocs_core::status::StatusItem` (`Ok`, `Warn`, `Fail`,
`Info`). The UI derives a module's overall state with priority `Fail > Warn >
Info (no items) > Ok`.

- Render state with `state_mark(ui, state, colour)` (drawn check, cross,
  exclamation mark, or dot). Do not use Unicode glyphs (`✓`, `✗`, `!`) or
  colour alone; the sidebar row also carries `狀態：…` in its tooltip and
  accessibility name.
- Use `state_color(theme, state)` only as the input to `readable_on`; raw
  palette semantic colours are not guaranteed to pass contrast.
- Status card rows are compact: icon + label + optional `→ detail` on one
  wrapped line, 13 pt label, 12 pt detail, 4 pt row spacing. Keep details
  inline; do not add a second unlabelled line.
- When an option narrows what a module does, filter both `會改動` and status:
  `fonts_only` shows only the two font rows and the first two status items.

## Options and state consistency

`MODULES_WITH_OPTIONS` lists the modules with an `選項` card. When adding or
changing one:

1. Wrap the controls in `ui.add_enabled_ui(!self.busy, ...)`; options are
   disabled while a run is in progress.
2. Label controls with `field_label()`; keep combo/field/slider widths aligned
   (240 pt) and spacing at 6 pt.
3. Snapshot the fields before the card and compare after. If anything changed,
   set `status_dirty_at = Some(Instant::now())` and request a repaint after
   `STATUS_DEBOUNCE` (250 ms). Never call `refresh_status()` on every change or
   every frame: status probes shell out (`fc-list`, `gsettings`, `pacman`).
4. If the control changes which files/settings apply (like `fonts_only`),
   update the `會改動` rows and status filter in the same change.
5. A `force`-style checkbox does not need a status refresh.

## Feedback loop

- The worker owns `tx`/`rx` and sends log lines plus the `DONE` marker. egui is
  reactive: while `self.busy`, `ui` must call `ctx.request_repaint_after` (80 ms)
  or the log and completion will sit unread until the pointer moves.
- Busy header: spinner + `執行中：<module>…` and a disabled `安裝所有設定`.
  Keep the running module label in `self.running`; it is independent of the
  currently selected module.
- On `DONE`, classify the log: any `[ERROR]` → `RunOutcome::Failed`, any
  `[WARN]` → `Warning`, otherwise `Done`. Show the verdict next to `執行紀錄`
  with the matching state mark. New worker output must keep the `[TAG] ...`
  prefix from `ocs_core::log`, because the pane colours lines by that prefix.
- Log pane: `theme.log_background()` frame, selectable monospace 12 pt lines,
  scrollable, stuck to bottom, `清除` disabled while empty. Do not print raw
  ANSI codes into it (`log::set_color(false)` in `main`).

## Typography and spacing

- Page title 26 pt strong; card title 14 pt strong; modal title 17 pt strong.
- Body copy 12.5–13.5 pt; metadata/hints 12 pt. **Do not use
  `RichText::small()` (10 pt) for Chinese prose**; it was too small to read.
- Status label 13 pt; detail 12 pt; log lines 12 pt monospace.
- Keep spacing on the existing scale: 2–4 pt inside a control group, 6 pt
  between option rows, 8–12 pt between cards/sections, 16–18 pt in modals.
- Do not build new visual primitives with raw `egui::Button::new(...).fill(...)`
  unless it is a bespoke widget; use `action_button` so height, hover, focus,
  and disabled treatment stay in one place.

## Keyboard and accessibility

- Sidebar rows use `ui.interact(rect, row_id, Sense::click())` **after** the
  labels are painted. Labels carry hover sense and would otherwise swallow
  clicks over their text. Keep the persistent row id and the
  `WidgetInfo::selected(..., Role::Button, ...)` call.
- Every interactive element must be reachable with Tab and show a visible
  focus ring (sidebar rows and `action_button` already draw one).
- Icon-only state marks need an accessible name/tooltip; colour is never the
  only carrier of state.
- Preserve the modal's focus trap and Escape/backdrop close behaviour.

## Adding or changing a module

1. Put title, category, description, and `changes` in
   `crates/ocs-core/src/modules.rs`; the sidebar and detail pane pick it up
   automatically.
2. Return `StatusItem`s from the module's status function with labels that
   state what is true and, when actionable, what the user should do. GUI
   warnings must not instruct the user to rerun a CLI flag (`-i`); say
   `套用後生效` or similar.
3. A plain module needs no window code. Only add a branch to the options card
   if it has options of its own, and add its id to `MODULES_WITH_OPTIONS`.
4. Run the window and check the new module at 1040×720 and at the 840×560
   minimum; long `changes` lists should scroll inside the central area while
   the footer stays pinned.

## Verification checklist

- `cargo fmt --all -- --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test --release`
- `./test-e2e.sh` (core/CLI parity; the GUI is covered by a smoke check)
- Visual check in a real window:
  - current dark theme at 1040×720 and 840×560,
  - a light palette (e.g. `catppuccin-latte`) for text/control contrast,
  - one confirmation modal,
  - a run with live log output (busy spinner, streamed lines, final verdict),
  - sidebar rows and buttons with keyboard focus.

## Known boundaries

- There is no cancel seam in `runner`; do not add a cancel button that only
  hides the worker.
- `refresh_status()` still runs synchronously on the UI thread. Do not add
  more synchronous shell-outs to per-frame or per-click paths.
- Window/options state is not persisted between launches yet.
- The sidebar keeps per-module descriptions on purpose (the module contract);
  do not remove them to make the rail shorter without changing that contract.
