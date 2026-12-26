#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

APP="yakuda-connect"
ARCH="x86_64"
GLIBC="2.35"
TRIPLE="$ARCH-unknown-linux-gnu"
OUT_DIR="$PWD/build"
APP_DIR="$OUT_DIR/AppDir"
NEW_DIR="$OUT_DIR/new"
CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/yakuda-connect-appimage"
UPDATE_INFO="gh-releases-zsync|yakuda-stack|yakuda-connect|latest|$APP-*-$ARCH.AppImage.zsync"
RUNTIME_URL="https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-$ARCH"
TOOL_URL="https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$ARCH.AppImage"

fail() {
    printf 'FEHLER: %s\n' "$1" >&2
    exit 1
}

is_program() {
    [ -s "$1" ] && [ "$(head -c 4 "$1" | od -An -tx1 | tr -d ' \n')" = "7f454c46" ]
}

fetch() {
    local file="$CACHE_DIR/$1"
    if ! is_program "$file"; then
        echo "[Info] Lade $1 ..." >&2
        curl -fsSL "$2" -o "$file" || fail "$2 konnte nicht geladen werden."
        is_program "$file" || { rm -f "$file"; fail "$1 ist kaputt angekommen, bitte nochmal starten."; }
    fi
    chmod +x "$file"
    printf '%s' "$file"
}

for file in Cargo.toml Cargo.lock LICENSE README.md CHANGELOG.md assets/$APP.png assets/$APP.svg packaging/$APP.desktop packaging/commands.sh; do
    [ -e "$file" ] || fail "$file fehlt."
done
VERSION="$(sed -n '/^\[package\]/,/^\[/{s/^version *= *"\([^"]*\)".*/\1/p}' Cargo.toml | head -n1)"
[ -n "$VERSION" ] || fail "version in Cargo.toml nicht gefunden."
NAME="$APP-$VERSION-$ARCH.AppImage"

[ -d "$HOME/.cargo/bin" ] && PATH="$HOME/.cargo/bin:$PATH"
command -v cargo >/dev/null || fail "cargo fehlt (sudo pacman -S rust)."
command -v objdump >/dev/null || fail "objdump fehlt (sudo pacman -S binutils)."
command -v cargo-zigbuild >/dev/null || fail "cargo-zigbuild fehlt (sudo pacman -S --needed zig cargo-zigbuild)."
command -v zig >/dev/null || python3 -m ziglang version >/dev/null 2>&1 || fail "zig fehlt (sudo pacman -S zig)."

echo "=== yakuda-connect AppImage ==="
echo "Version: $VERSION"

echo "[1/5] Werkzeuge ..."
mkdir -p "$OUT_DIR" "$CACHE_DIR"
find "$OUT_DIR" -mindepth 1 -maxdepth 1 ! -name '*.AppImage' ! -name '*.zsync' -exec rm -rf {} +
RUNTIME="$(fetch "runtime-$ARCH" "$RUNTIME_URL")"
TOOL="${APPIMAGETOOL:-$(fetch "appimagetool-$ARCH" "$TOOL_URL")}"

echo "[2/5] Baue das Programm (dauert einige Minuten, braucht etwa 7 GB Arbeitsspeicher) ..."
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=-Wl,--allow-shlib-undefined"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=symbols
cargo zigbuild --release --locked --target "$TRIPLE.$GLIBC"
PROGRAM="${CARGO_TARGET_DIR:-target}/$TRIPLE/release/$APP"
is_program "$PROGRAM" || fail "$PROGRAM fehlt nach dem Bauen."

NEEDS="$(objdump -T "$PROGRAM" | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -V | tail -n1)"
[ "$(printf '%s\n%s\n' "$NEEDS" "$GLIBC" | sort -V | tail -n1)" = "$GLIBC" ] || fail "Das Programm braucht glibc $NEEDS, erlaubt ist höchstens $GLIBC."
echo "✔ braucht glibc $NEEDS"

echo "[3/5] Stelle die Dateien zusammen ..."
install -Dm755 "$PROGRAM" "$APP_DIR/usr/bin/$APP"
install -Dm644 "packaging/$APP.desktop" "$APP_DIR/usr/share/applications/$APP.desktop"
install -Dm644 "assets/$APP.png" "$APP_DIR/usr/share/icons/hicolor/512x512/apps/$APP.png"
install -Dm644 "assets/$APP.svg" "$APP_DIR/usr/share/icons/hicolor/scalable/apps/$APP.svg"
install -Dm755 packaging/commands.sh "$APP_DIR/usr/share/$APP/commands.sh"
install -Dm644 -t "$APP_DIR/usr/share/doc/$APP" LICENSE README.md CHANGELOG.md
install -m644 "packaging/$APP.desktop" "assets/$APP.png" "$APP_DIR/"
ln -s "$APP.png" "$APP_DIR/.DirIcon"
ln -s "usr/bin/$APP" "$APP_DIR/AppRun"

echo "[4/5] Packe die AppImage ..."
mkdir -p "$NEW_DIR"
chmod -R a+rX "$APP_DIR"
(cd "$NEW_DIR" && ARCH="$ARCH" APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" --runtime-file "$RUNTIME" -u "$UPDATE_INFO" "$APP_DIR" "$NEW_DIR/$NAME")

echo "[5/5] Prüfe das Ergebnis ..."
[ -s "$NEW_DIR/$NAME.zsync" ] || fail "keine .zsync erzeugt."
[ "$("$NEW_DIR/$NAME" --appimage-updateinformation 2>/dev/null)" = "$UPDATE_INFO" ] || fail "Die Update-Info fehlt in der AppImage."
FOUND="$(APPIMAGE_EXTRACT_AND_RUN=1 "$NEW_DIR/$NAME" --version 2>/dev/null || true)"
[ "$FOUND" = "$APP $VERSION" ] || fail "Die AppImage startet nicht (--version sagt „$FOUND“)."
echo "✔ startet: $FOUND"

find "$OUT_DIR" -maxdepth 1 -type f \( -name '*.AppImage' -o -name '*.zsync' \) -delete
mv "$NEW_DIR/$NAME" "$NEW_DIR/$NAME.zsync" "$OUT_DIR/"
rm -rf "$APP_DIR" "$NEW_DIR"
echo "✔ Fertig: build/$NAME ($(du -h "$OUT_DIR/$NAME" | cut -f1))"
echo "  Ins GitHub-Release: $NAME und $NAME.zsync"
