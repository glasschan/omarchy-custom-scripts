#!/usr/bin/env bash
#
# build-appimage.sh - Package the toolkit as an AppImage
#
# Usage:
#   ./packaging/build-appimage.sh x86_64
#   ./packaging/build-appimage.sh aarch64
#
# The AppImage carries the two binaries, the bundled fonts and a desktop
# entry. Nothing else: the toolkit is pure Rust, so it needs no shared
# libraries of its own beyond what the desktop already has.
#
# The aarch64 build cross-compiles from x86_64 with clang and a sysroot
# assembled from the Debian arm64 libc packages, so it needs no emulator and
# no root.

set -euo pipefail

# The rustup toolchain carries the aarch64 standard library.
export PATH="$HOME/.cargo/bin:$PATH"

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ARCH="${1:-x86_64}"
BUILD_DIR="$REPO_DIR/target/appimage"
APPDIR="$BUILD_DIR/$ARCH.AppDir"
OUT_DIR="$REPO_DIR/dist"

case "$ARCH" in
    x86_64)
        TARGET="x86_64-unknown-linux-gnu"
        RUNTIME_URL="https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64"
        ;;
    aarch64)
        TARGET="aarch64-unknown-linux-gnu"
        RUNTIME_URL="https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-aarch64"
        ;;
    *)
        echo "unknown architecture: $ARCH (use x86_64 or aarch64)" >&2
        exit 1
        ;;
esac

say() { printf '\033[0;36m==\033[0m %s\n' "$1"; }
warn() { printf '\033[1;33m!!\033[0m %s\n' "$1"; }

# ========================================
# The aarch64 sysroot
# ========================================

SYSROOT="$BUILD_DIR/sysroot-$TARGET"

prepare_sysroot() {
    if [[ -d "$SYSROOT/usr/include" && -f "$SYSROOT/usr/lib/libc.so" ]]; then
        say "sysroot already there"
        return
    fi

    say "assembling the aarch64 sysroot from the Debian arm64 packages"
    mkdir -p "$SYSROOT" "$BUILD_DIR/debs"

    local index="$BUILD_DIR/debs/Packages"
    if [[ ! -f "$index" ]]; then
        curl -sSfL http://deb.debian.org/debian/dists/bookworm/main/binary-arm64/Packages.gz \
            | gzip -dc > "$index"
    fi

    local package
    for package in libc6 libc6-dev libgcc-s1 libgcc-12-dev; do
        local filename
        filename="$(awk -v pkg="$package" '
            /^Package: / { current = $2 }
            /^Filename: / && current == pkg { print $2; exit }
        ' "$index")"

        if [[ -z "$filename" ]]; then
            warn "no $package in the index"
            continue
        fi

        local deb="$BUILD_DIR/debs/$(basename "$filename")"
        if [[ ! -f "$deb" ]]; then
            say "downloading $(basename "$filename")"
            curl -sSfL -o "$deb" "http://deb.debian.org/debian/$filename"
        fi

        local unpack="$BUILD_DIR/debs/unpack-$package"
        rm -rf "$unpack"
        mkdir -p "$unpack"
        # A .deb is an ar archive with a tar inside it.
        ( cd "$unpack" && ar x "$deb" )
        local data
        data="$(find "$unpack" -maxdepth 1 -name 'data.tar.*' | head -1)"
        bsdtar -xf "$data" -C "$SYSROOT"
    done

    # Debian keeps the arm64 files under the multiarch directories, while
    # clang looks for the full target triple.
    ln -sfn aarch64-linux-gnu "$SYSROOT/usr/lib/aarch64-unknown-linux-gnu"
    ln -sfn aarch64-linux-gnu "$SYSROOT/lib/aarch64-unknown-linux-gnu"

    # clang looks for the GCC runtime under the target triple.
    if [[ -d "$SYSROOT/usr/lib/gcc/aarch64-linux-gnu" ]]; then
        ln -sfn aarch64-linux-gnu "$SYSROOT/usr/lib/gcc/aarch64-unknown-linux-gnu"
    fi

    [[ -f "$SYSROOT/usr/lib/aarch64-linux-gnu/libc.so" ]] || {
        warn "the sysroot has no libc.so; the cross link will fail"
        exit 1
    }
}

# ========================================
# Build
# ========================================

say "building $TARGET"
if [[ "$TARGET" == "aarch64-unknown-linux-gnu" ]]; then
    prepare_sysroot

    # The system linker only knows the native architecture, so the cross
    # link goes through lld, which handles every target.
    linker="$BUILD_DIR/linker-aarch64.sh"
    compiler="$BUILD_DIR/cc-aarch64.sh"

    cat > "$linker" <<LINKER
#!/bin/sh
exec clang --target=aarch64-linux-gnu --sysroot="$SYSROOT" -fuse-ld=lld "\$@"
LINKER
    cat > "$compiler" <<COMPILER
#!/bin/sh
exec clang --target=aarch64-linux-gnu --sysroot="$SYSROOT" "\$@"
COMPILER
    chmod +x "$linker" "$compiler"

    export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$linker"
    export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=-L$SYSROOT/usr/lib/aarch64-unknown-linux-gnu -C link-arg=-L$SYSROOT/lib/aarch64-unknown-linux-gnu -C link-arg=-Wl,-rpath-link,$SYSROOT/lib/aarch64-unknown-linux-gnu"
    export CC_aarch64_unknown_linux_gnu="$compiler"
    export CFLAGS_aarch64_unknown_linux_gnu=""
    export AR_aarch64_unknown_linux_gnu=llvm-ar

    rustup target add "$TARGET" >/dev/null 2>&1 || true
    cargo build --release --manifest-path "$REPO_DIR/Cargo.toml" --target "$TARGET"
    BIN_DIR="$REPO_DIR/target/$TARGET/release"
else
    cargo build --release --manifest-path "$REPO_DIR/Cargo.toml"
    BIN_DIR="$REPO_DIR/target/release"
fi

# ========================================
# AppDir
# ========================================

say "assembling the AppDir"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/ocs/fonts" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/256x256/apps"

install -m 755 "$BIN_DIR/ocs" "$APPDIR/usr/bin/ocs"
install -m 755 "$BIN_DIR/ocs-gui" "$APPDIR/usr/bin/ocs-gui"

# The fonts the toolkit installs and draws its interface with.
install -m 644 "$REPO_DIR/fonts/MiSansVF.ttf" "$APPDIR/usr/share/ocs/fonts/"
install -m 644 "$REPO_DIR/fonts/OPPO Sans 4.0.ttf" "$APPDIR/usr/share/ocs/fonts/"

cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export OCS_FONTS_DIR="$HERE/usr/share/ocs/fonts"

# No arguments opens the window; arguments go to the command line tool, so
# the same AppImage serves both front-ends.
if [ "$1" = "gui" ]; then
    shift
    exec "$HERE/usr/bin/ocs-gui" "$@"
fi
if [ "$#" -gt 0 ]; then
    exec "$HERE/usr/bin/ocs" "$@"
fi
exec "$HERE/usr/bin/ocs-gui"
APPRUN
chmod +x "$APPDIR/AppRun"

cat > "$APPDIR/omarchy-custom-settings.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Omarchy 自訂設定
Name[en]=Omarchy Custom Settings
Comment=字體、輸入法、鍵盤同快捷鍵等自訂設定
Comment[en]=Fonts, input method, keyboard and shortcut settings
Exec=ocs-gui
Icon=omarchy-custom-settings
Terminal=false
Categories=Settings;System;
Keywords=font;ime;rime;hyprland;fcitx5;
StartupWMClass=omarchy-custom-settings
DESKTOP
install -m 644 "$APPDIR/omarchy-custom-settings.desktop" "$APPDIR/usr/share/applications/"

say "drawing the icon"
if command -v magick >/dev/null 2>&1; then
    magick -size 256x256 xc:'#010205' \
        -fill '#6a875e' -draw 'roundrectangle 20,20 236,236 52,52' \
        -fill '#010205' -draw 'roundrectangle 44,44 212,212 40,40' \
        -fill '#DBC98F' -draw 'circle 128,110 128,76' \
        -fill '#6a875e' -draw 'rectangle 84,132 172,146' \
        "$APPDIR/usr/share/icons/hicolor/256x256/apps/omarchy-custom-settings.png"
elif command -v convert >/dev/null 2>&1; then
    convert -size 256x256 xc:'#010205' \
        -fill '#6a875e' -draw 'roundrectangle 20,20 236,236 52,52' \
        -fill '#010205' -draw 'roundrectangle 44,44 212,212 40,40' \
        -fill '#DBC98F' -draw 'circle 128,110 128,76' \
        -fill '#6a875e' -draw 'rectangle 84,132 172,146' \
        "$APPDIR/usr/share/icons/hicolor/256x256/apps/omarchy-custom-settings.png"
else
    warn "no ImageMagick; the icon will be missing"
fi
cp "$APPDIR/usr/share/icons/hicolor/256x256/apps/omarchy-custom-settings.png" \
   "$APPDIR/omarchy-custom-settings.png" 2>/dev/null || true

# ========================================
# Pack
# ========================================

say "packing the squashfs"
rm -f "$BUILD_DIR/$ARCH.squashfs"
mksquashfs "$APPDIR" "$BUILD_DIR/$ARCH.squashfs" \
    -comp gzip -b 128K -noappend -no-progress -quiet

say "fetching the AppImage runtime"
RUNTIME="$BUILD_DIR/runtime-$ARCH"
if [[ ! -f "$RUNTIME" ]]; then
    curl -sSfL -o "$RUNTIME" "$RUNTIME_URL"
fi

mkdir -p "$OUT_DIR"
APPNAME="omarchy-custom-settings-$ARCH.AppImage"
say "writing $APPNAME"
cat "$RUNTIME" "$BUILD_DIR/$ARCH.squashfs" > "$OUT_DIR/$APPNAME"
chmod +x "$OUT_DIR/$APPNAME"

say "done: $OUT_DIR/$APPNAME"
ls -lh "$OUT_DIR/$APPNAME"
file "$OUT_DIR/$APPNAME" 2>/dev/null || true
