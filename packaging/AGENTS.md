# DOX framework

- DOX is highly performant AGENTS.md hierarchy installed here
- Agent must follow DOX instructions across any edits

## Purpose

The AppImage build for both front-ends, for x86_64 and aarch64.

## Ownership

This folder owns `build-appimage.sh` and nothing else. The AppDir layout it
produces is part of the toolkit's contract with the desktop.

## Local Contracts

- **The AppImage is self-contained.** It carries the `ocs` binary, the
  `ocs-gui` binary, the two bundled fonts, the desktop entry and the icon.
  The toolkit is pure Rust, so it needs no shared libraries of its own.
- **The fonts are inside.** `AppRun` points `OCS_FONTS_DIR` at the bundled
  fonts, so the window renders Chinese and the font module can install them
  without a download.
- **One runtime, two architectures.** The AppImage runtime comes from the
  `AppImage/type2-runtime` releases; the squashfs is built with
  `mksquashfs`. The two pieces are concatenated into the final file.
- **The aarch64 build cross-compiles.** It uses clang with lld against a
  sysroot assembled from the Debian arm64 libc and libgcc packages, so it
  needs neither an emulator nor root. Debian keeps those files under the
  multiarch directories while clang looks for the full target triple, so the
  sysroot gets symlinks for both spellings.
- **No arguments opens the window; arguments go to the command line.** So the
  same file serves both front-ends.

## Work Guidance

- Keep the AppDir layout stable: `usr/bin`, `usr/share/ocs/fonts`,
  `usr/share/applications` and the icon at the top level.
- The icon is drawn with ImageMagick, so the build needs no binary asset in
  the repository.

## Verification

- `./build-appimage.sh x86_64` and `./build-appimage.sh aarch64` build
  both files into `dist/`.
- `file dist/*.AppImage` shows the architecture.
- `../test-e2e.sh` runs the x86_64 AppImage and checks that it starts, that
  it lists the modules and that the fonts are inside it.
