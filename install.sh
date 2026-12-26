#!/usr/bin/env bash
YAKUDA_CONNECT_INSTALLER=rust
set -Eeuo pipefail

REPO="https://github.com/yakuda-stack/yakuda-connect"
RUST_MIN="1.95.0"
MIN_MEMORY_MB=7500
PROGRAM="/usr/local/bin/yakuda-connect"
DESKTOP="/usr/share/applications/yakuda-connect.desktop"
ICON="/usr/share/icons/hicolor/scalable/apps/yakuda-connect.svg"

case "${LC_ALL:-${LANG:-}}" in
    de*) GERMAN=1 ;;
    *) GERMAN=0 ;;
esac

text() { if [ "$GERMAN" = 1 ]; then printf '%s' "$1"; else printf '%s' "$2"; fi; }
step() { printf '\n\033[1;36m=== %s ===\033[0m\n' "$(text "$1" "$2")"; }
info() { printf '%s\n' "$(text "$1" "$2")"; }
fail() { printf '\n\033[1;31m✖ %s\033[0m\n' "$(text "$1" "$2")"; exit 1; }

main() {
    [ "$(id -u)" != 0 ] || [ -n "${YC_ALLOW_ROOT:-}" ] || fail "Bitte ohne sudo starten, das Skript fragt selbst nach dem Passwort." "Please run this without sudo, the script asks for the password itself."

    local self_build="" tag="" option
    for option in "$@"; do
        case "$option" in
            uninstall | --uninstall) uninstall; return ;;
            --build) self_build=1 ;;
            v[0-9]*) tag="$option" ;;
            *) fail "Unbekannt: $option (möglich: v2.0.0, --build, uninstall)" "Unknown: $option (possible: v2.0.0, --build, uninstall)" ;;
        esac
    done
    find_old_image
    [ -n "$OLD_IMAGE" ] || check_system

    WORK="$(mktemp -d "${XDG_CACHE_HOME:-$HOME/.cache}/yakuda-connect-build.XXXXXX" 2>/dev/null || mktemp -d)"
    trap 'rm -rf "$WORK"' EXIT

    local here
    here="$(cd "$(dirname "${BASH_SOURCE[0]}")" 2>/dev/null && pwd || true)"
    if [ -z "$tag" ] && [ -f "$here/Cargo.toml" ] && [ -f "$here/ui/app-window.slint" ]; then
        SOURCE="$here"
        self_build=1
        info "Benutze den Ordner $here" "Using the folder $here"
    else
        SOURCE=""
        find_version "$tag"
    fi

    if [ -n "$OLD_IMAGE" ]; then
        get_ready_made || fail "Die neue AppImage läuft hier nicht. Deine alte Version bleibt, wie sie ist." "The new AppImage does not run here. Your old version stays as it is."
        replace_image
        return
    fi
    if [ -n "$self_build" ]; then
        build
    elif ! get_ready_made; then
        info "Es wird jetzt auf deinem PC gebaut." "It is now built on your PC."
        build
    fi
    install_files

    [ -z "${YC_DONE_FILE:-}" ] || : > "$YC_DONE_FILE"
    printf '\n\033[1;32m✔ yakuda-connect %s\033[0m\n' "$VERSION"
    info "Starten: im Anwendungsmenü oder mit „yakuda-connect“. Ohne Fenster: yc-help" "Start it from the application menu or with \"yakuda-connect\". Without a window: yc-help"
    info "Derselbe Befehl aktualisiert später auch." "The same command also updates it later."
}

find_old_image() {
    OLD_IMAGE=""
    [ -f "${APPIMAGE:-}" ] && [ -w "$APPIMAGE" ] && [ -w "$(dirname "$APPIMAGE")" ] || return 0
    if LC_ALL=C grep -qaF '|yakuda-stack|yakuda-connect|' "$APPIMAGE"; then
        OLD_IMAGE="$APPIMAGE"
    fi
}

replace_image() {
    local pid old=() part="$OLD_IMAGE.part"
    step "AppImage ersetzen" "Replacing the AppImage"
    for pid in $(pgrep -u "$(id -u)" -f 'starter\.py' || true); do
        if grep -qszxF "APPIMAGE=$OLD_IMAGE" "/proc/$pid/environ"; then
            old+=("$pid")
        fi
    done
    cp "$IMAGE" "$part"
    chmod 755 "$part"
    mv -f "$part" "$OLD_IMAGE"

    printf '\n\033[1;32m✔ yakuda-connect %s\033[0m\n' "$VERSION"
    info "$OLD_IMAGE ist jetzt die neue Version. Der Dateiname bleibt gleich, damit deine Verknüpfungen weiter gehen." "$OLD_IMAGE is the new version now. The file name stays the same so that your shortcuts keep working."
    [ "${#old[@]}" -gt 0 ] || return 0
    info "Die alte App wird beendet und die neue gestartet." "The old app is closed and the new one is started."
    kill "${old[@]}" 2>/dev/null || true
    for _ in $(seq 20); do
        kill -0 "${old[@]}" 2>/dev/null || break
        sleep 0.5
    done
    cd "$HOME"
    env -u PYTHONPATH -u PYTHONHOME -u APPIMAGE -u APPDIR -u ARGV0 -u OWD setsid -f "$OLD_IMAGE" >/dev/null 2>&1 < /dev/null
}

check_system() {
    if grep -q '^ID=steamos' /etc/os-release 2>/dev/null; then
        fail "Auf SteamOS ist das System schreibgeschützt. Nimm bitte die AppImage: $REPO/releases/latest" "SteamOS has a read-only system. Please use the AppImage: $REPO/releases/latest"
    fi
    if command -v pacman >/dev/null && pacman -Qq yakuda-connect >/dev/null 2>&1; then
        fail "yakuda-connect ist schon über das AUR installiert. Aktualisiere es mit paru oder yay." "yakuda-connect is already installed from the AUR. Update it with paru or yay."
    fi
    command -v curl >/dev/null || install_packages
}

find_version() {
    TAG="$1"
    [ -n "$TAG" ] || TAG="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "$REPO/releases/latest" | sed 's|.*/||')"
    [[ "$TAG" =~ ^v([0-9]+)\.[0-9]+\.[0-9]+([-_][A-Za-z0-9]+)?$ ]] || fail "Die neueste Version wurde nicht gefunden." "The latest version was not found."
    [ "${BASH_REMATCH[1]}" -ge 2 ] || fail "Die Rust-Version ist noch nicht veröffentlicht." "The Rust version is not released yet."
    VERSION="${TAG#v}"
}

get_ready_made() {
    IMAGE="$WORK/yakuda-connect.AppImage"
    step "Fertiges Programm laden (Version $VERSION)" "Downloading the ready-made program (version $VERSION)"
    if [ "$(uname -m)" = x86_64 ] \
        && curl --proto '=https' -fL "$REPO/releases/download/$TAG/yakuda-connect-$VERSION-x86_64.AppImage" -o "$IMAGE" \
        && chmod +x "$IMAGE" \
        && (cd "$WORK" && "$IMAGE" --appimage-extract >/dev/null 2>&1) \
        && [ "$("$WORK/squashfs-root/usr/bin/yakuda-connect" --version 2>/dev/null)" = "yakuda-connect $VERSION" ]; then
        FILES="$WORK/squashfs-root/usr"
        return 0
    fi
    info "Das fertige Programm läuft hier nicht oder fehlt." "The ready-made program is missing or does not run here."
    return 1
}

build() {
    check_memory
    step "1/3 Benötigte Pakete" "1/3 Required packages"
    install_packages
    prepare_rust

    step "2/3 Quellcode" "2/3 Source code"
    [ -n "$SOURCE" ] || get_source
    VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$SOURCE/Cargo.toml" | head -n1)"
    info "Version $VERSION" "Version $VERSION"

    step "3/3 Bauen (dauert je nach PC 5 bis 30 Minuten)" "3/3 Building (takes 5 to 30 minutes, depending on the PC)"
    export CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=symbols
    cargo build --release --locked --manifest-path "$SOURCE/Cargo.toml" --target-dir "$WORK/target" || fail "Das Bauen hat nicht geklappt, es wurde nichts verändert." "Building failed, nothing was changed."
    FILES="$WORK/files"
    install -Dm755 "$WORK/target/release/yakuda-connect" "$FILES/bin/yakuda-connect"
    install -Dm644 "$SOURCE/packaging/yakuda-connect.desktop" "$FILES/share/applications/yakuda-connect.desktop"
    install -Dm644 "$SOURCE/assets/yakuda-connect.svg" "$FILES/share/icons/hicolor/scalable/apps/yakuda-connect.svg"
    install -Dm755 "$SOURCE/packaging/commands.sh" "$FILES/share/yakuda-connect/commands.sh"
}

check_memory() {
    local memory
    memory="$(awk '/^(MemAvailable|SwapFree):/ {sum += $2} END {print int(sum / 1024)}' /proc/meminfo)"
    [ "$memory" -ge "$MIN_MEMORY_MB" ] || fail "Zum Bauen sind etwa $MIN_MEMORY_MB MB freier Speicher nötig (mit Auslagerung), frei sind $memory MB. Schließe andere Programme oder nimm die fertige AppImage: $REPO/releases/latest" "Building needs about $MIN_MEMORY_MB MB of free memory (including swap), $memory MB are free. Close other programs or use the ready-made AppImage: $REPO/releases/latest"
}

install_packages() {
    if command -v cc >/dev/null && command -v curl >/dev/null && command -v tar >/dev/null && pkg-config --exists fontconfig 2>/dev/null; then
        info "Alles da." "Everything is there."
        return
    fi
    if command -v pacman >/dev/null; then
        sudo pacman -S --needed --noconfirm base-devel fontconfig curl
    elif command -v dnf >/dev/null; then
        sudo dnf install -y gcc pkgconf-pkg-config fontconfig-devel curl tar
    elif command -v apt-get >/dev/null; then
        sudo apt-get update || true
        sudo apt-get install -y build-essential pkg-config libfontconfig-dev curl
    elif command -v zypper >/dev/null; then
        sudo zypper --non-interactive install gcc pkgconf-pkg-config fontconfig-devel curl tar
    else
        fail "Dieses System kenne ich nicht. Bitte installiere einen C-Compiler, pkg-config, fontconfig (mit Entwicklerdateien) und curl." "Unknown system. Please install a C compiler, pkg-config, fontconfig (with development files) and curl."
    fi
}

rust_ready() {
    command -v cargo >/dev/null && command -v rustc >/dev/null || return 1
    local version
    version="$(rustc --version 2>/dev/null | cut -d' ' -f2)" || return 1
    [ -n "$version" ] && [ "$(printf '%s\n%s\n' "$RUST_MIN" "$version" | sort -V | head -n1)" = "$RUST_MIN" ]
}

prepare_rust() {
    rust_ready && return
    export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
    rust_ready && return
    if ! command -v rustup >/dev/null; then
        info "Rust ab $RUST_MIN fehlt und wird mit rustup nur für deinen Benutzer eingerichtet." "Rust $RUST_MIN or newer is missing and is set up with rustup, only for your user."
        curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs -o "$WORK/rustup.sh"
        sh "$WORK/rustup.sh" -y --profile minimal --no-modify-path
    fi
    rust_ready || rustup toolchain install stable --profile minimal
    rust_ready || export RUSTUP_TOOLCHAIN=stable
    rust_ready || fail "Rust konnte nicht eingerichtet werden." "Rust could not be set up."
}

get_source() {
    curl --proto '=https' -fL "$REPO/archive/refs/tags/$TAG.tar.gz" -o "$WORK/source.tar.gz" || fail "Der Quellcode konnte nicht geladen werden." "The source code could not be downloaded."
    SOURCE="$WORK/source"
    mkdir "$SOURCE"
    tar -xzf "$WORK/source.tar.gz" -C "$SOURCE" --strip-components=1
    [ -f "$SOURCE/Cargo.toml" ] || fail "In diesem Release fehlt der Rust-Quellcode." "This release does not contain the Rust source code."
}

install_files() {
    step "Installieren" "Installing"
    info "Für /usr/local/bin und den Menü-Eintrag wird dein Passwort gebraucht." "Your password is needed for /usr/local/bin and the menu entry."
    sudo install -Dm755 "$FILES/bin/yakuda-connect" "$PROGRAM.new"
    sudo mv -f "$PROGRAM.new" "$PROGRAM"
    sudo install -Dm644 "$FILES/share/applications/yakuda-connect.desktop" "$DESKTOP"
    sudo sed -i "s|^Exec=.*|Exec=$PROGRAM|" "$DESKTOP"
    sudo install -Dm644 "$FILES/share/icons/hicolor/scalable/apps/yakuda-connect.svg" "$ICON"
    sudo sh "$FILES/share/yakuda-connect/commands.sh" "$(dirname "$PROGRAM")" "$PROGRAM"
    refresh_menu
    if [ -d /opt/yakuda-connect ]; then
        info "Die alte Python-Version liegt noch in /opt/yakuda-connect. Löschen kannst du sie mit: sudo rm -r /opt/yakuda-connect" "The old Python version is still in /opt/yakuda-connect. You can delete it with: sudo rm -r /opt/yakuda-connect"
    fi
}

uninstall() {
    local file
    step "Entfernen" "Removing"
    sudo rm -f "$PROGRAM" "$DESKTOP" "$ICON"
    for file in "$(dirname "$PROGRAM")"/[Yy][Cc]-*; do
        if grep -qs '^# yakuda-connect cli shim' "$file" || { [ -L "$file" ] && [ ! -e "$file" ]; }; then
            sudo rm -f "$file"
        fi
    done
    refresh_menu
    info "Entfernt. Deine Einstellungen bleiben in ~/.config/yakuda-connect-rust." "Removed. Your settings stay in ~/.config/yakuda-connect-rust."
}

refresh_menu() {
    sudo gtk-update-icon-cache -qf /usr/share/icons/hicolor 2>/dev/null || true
    sudo update-desktop-database -q /usr/share/applications 2>/dev/null || true
}

main "$@"
