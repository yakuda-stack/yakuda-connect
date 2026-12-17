#!/usr/bin/env python3
"""
core/proton_cleanup.py — Proton-Reste deinstallierter Steam-Spiele
==================================================================
Deinstalliert man ein Spiel, laesst Steam seine Proton-Umgebung
(steamapps/compatdata/<AppID>) und oft auch den Shader-Cache
(steamapps/shadercache/<AppID>) liegen. Dieses Modul findet und loescht sie.
Die Fragen an den Nutzer stehen in core/cli_cleanup.py.

Sicherheitsregeln — lieber etwas liegen lassen als zu viel loeschen:
  * Installiert ist, wofuer in IRGENDEINER Bibliothek ein appmanifest liegt.
  * Fehlt eine Bibliothek (Platte nicht eingehaengt), wird gar nichts
    angeboten: ihre Spiele saehen sonst aus wie deinstalliert.
  * Nicht-Steam-Spiele haben kein appmanifest. Sie sind an der hohen ID
    erkennbar und werden nie angeboten.
  * Verknuepfte Ordner (Symlinks) werden nicht angefasst.
  * Direkt vor dem Loeschen wird noch einmal geprueft.

Kein Qt — laeuft im Terminal-Modus.
"""
import os
import re
import shutil

import game_backup
import games as games_db
import steam_appinfo
import steam_shortcuts
import vr_environment as venv
from logging_setup import get_logger

log = get_logger("proton_cleanup")

_MANIFEST_RE = re.compile(r"appmanifest_(\d+)\.acf$")

# Wo Spiele unter drive_c/users/steamuser Spielstaende und Einstellungen
# ablegen. AppData/Local ist wichtig: dort speichert die Unreal Engine.
# Pictures: VRChat legt seine Screenshots im Prefix ab.
SAVE_SUBDIRS = ("AppData/Local", "AppData/LocalLow", "AppData/Roaming",
                "Documents", "My Documents", "Saved Games", "Pictures")

# Strenger als game_backup._skip: dort faellt jeder Ordner mit "temp" im Namen
# weg, also auch ein Spiel namens "Temple". Vor dem Loeschen darf das nicht
# passieren, deshalb zaehlen hier nur ganze Namen bzw. die Endung.
_JUNK_DIRS = {"temp", "tmp", "logs", "crashes", "crashdumps", "crashreportclient",
              "crashpad", "inetcache", "inetcookies"}
# Das legt Wine in jeder Umgebung an, auch ohne jeden Spielstand.
_WINE_DIRS = {"AppData/Local/Microsoft", "AppData/LocalLow/Microsoft",
              "AppData/Roaming/Microsoft"}


class CleanupBlocked(Exception):
    """Aufraeumen waere gerade nicht sicher. ``paths``: was fehlt."""

    def __init__(self, paths):
        super().__init__(", ".join(paths))
        self.paths = paths


# --------------------------------------------------------------------------- #
#  Bibliotheken und installierte Spiele
# --------------------------------------------------------------------------- #
def library_dirs():
    """Alle steamapps-Ordner. Wirft CleanupBlocked, wenn einer fehlt.

    games._steamapps_dirs() ueberspringt fehlende Ordner still — richtig zum
    Anzeigen, gefaehrlich zum Loeschen.
    """
    dirs, missing = [], []
    for root in venv.steam_data_roots():
        main = os.path.join(root, "steamapps")
        if os.path.isdir(main):
            dirs.append(main)
        for vdf in (os.path.join(main, "libraryfolders.vdf"),
                    os.path.join(root, "config", "libraryfolders.vdf")):
            if not os.path.exists(vdf):
                continue
            try:
                with open(vdf, encoding="utf-8", errors="surrogateescape") as fh:
                    content = fh.read()
            except OSError:
                missing.append(vdf)
                continue
            for path in re.findall(r'"path"\s+"([^"]+)"', content):
                path = path.replace("\\\\", "\\")
                folder = os.path.join(path, "steamapps")
                (dirs if os.path.isdir(folder) else missing).append(folder)
    if missing:
        raise CleanupBlocked(sorted(set(missing)))
    unique = {}
    for folder in dirs:
        unique.setdefault(os.path.realpath(folder), folder)
    return list(unique.values())


def installed_ids(libraries):
    """AppIDs aller appmanifest-Dateien — auch halb geladener Spiele."""
    ids = set()
    for folder in libraries:
        try:
            names = os.listdir(folder)
        except OSError as exc:
            raise CleanupBlocked([folder]) from exc
        ids.update(m.group(1) for m in map(_MANIFEST_RE.match, names) if m)
    return ids


# --------------------------------------------------------------------------- #
#  Reste finden
# --------------------------------------------------------------------------- #
def _app_dirs(libraries, kind):
    """{appid: [ordner]} aus <steamapps>/<kind>. Symlinks bleiben aussen vor."""
    found, seen = {}, set()
    for folder in libraries:
        base = os.path.join(folder, kind)
        real = os.path.realpath(base)
        if real in seen:
            continue
        seen.add(real)
        try:
            names = os.listdir(base)
        except OSError:
            continue
        for name in names:
            path = os.path.join(base, name)
            if (name.isascii() and name.isdigit() and int(name) > 0
                    and os.path.isdir(path) and not os.path.islink(path)):
                found.setdefault(name, []).append(path)
    return found


def _is_foreign(appid):
    """Nicht-Steam-Spiel oder Steam-eigenes Werkzeug."""
    return int(appid) >= steam_shortcuts.SHORTCUT_BIT or appid in games_db._APPID_BLACKLIST


def dir_size(path):
    """Belegter Platz in Bytes; Hardlinks zaehlen einmal, Symlinks nicht."""
    total, seen = 0, set()
    for root, _dirs, files in os.walk(path):
        for name in files:
            try:
                st = os.lstat(os.path.join(root, name))
            except OSError:
                continue
            if st.st_nlink > 1:
                if (st.st_dev, st.st_ino) in seen:
                    continue
                seen.add((st.st_dev, st.st_ino))
            total += st.st_blocks * 512
    return total


def _last_used(prefixes):
    """Zeitpunkt der letzten Benutzung: Wine schreibt user.reg beim Beenden."""
    times = []
    for path in prefixes:
        for probe in (os.path.join(path, "pfx", "user.reg"), path):
            try:
                times.append(os.path.getmtime(probe))
                break
            except OSError:
                continue
    return max(times, default=0)


def _names(appids):
    """{appid: Name} — Steams eigener Cache kennt auch deinstallierte Spiele."""
    try:
        data, _ok = steam_appinfo.commons(appids)
    except Exception as exc:
        log.debug("Namen nicht lesbar — %s", exc)
        data = {}
    names = {}
    for appid in appids:
        name = (data.get(appid) or {}).get("name")
        if not isinstance(name, str) or not name.strip():
            name = games_db.GAMES.get(appid, {}).get("name") or ""
        names[appid] = name.strip()
    return names


def find_leftovers():
    """
    (spiele, nur_shader, uebersprungen)

      spiele        : [{"appid", "name", "prefixes", "shaders", "size",
                        "last_used"}], groesste zuerst
      nur_shader    : [ordner] — Shader-Cache ohne Proton-Umgebung
      uebersprungen : Anzahl Umgebungen von Nicht-Steam-Spielen

    Wirft CleanupBlocked, wenn eine Bibliothek fehlt.
    """
    libraries = library_dirs()
    installed = installed_ids(libraries)
    prefixes = _app_dirs(libraries, "compatdata")
    shaders = _app_dirs(libraries, "shadercache")
    skipped = sum(1 for a in prefixes
                  if int(a) >= steam_shortcuts.SHORTCUT_BIT)
    orphans = [a for a in prefixes if a not in installed and not _is_foreign(a)]
    names = _names(orphans)
    games = []
    for appid in orphans:
        own_shaders = shaders.get(appid, [])
        games.append({
            "appid": appid, "name": names[appid],
            "prefixes": prefixes[appid], "shaders": own_shaders,
            "size": sum(dir_size(p) for p in prefixes[appid] + own_shaders),
            "last_used": _last_used(prefixes[appid]),
        })
    games.sort(key=lambda g: g["size"], reverse=True)
    only_shaders = [path for appid, paths in shaders.items()
                    if appid not in prefixes and appid not in installed
                    and not _is_foreign(appid) for path in paths]
    return games, only_shaders, skipped


# --------------------------------------------------------------------------- #
#  Spielstaende
# --------------------------------------------------------------------------- #
def _is_junk(name):
    low = name.lower()
    return low in _JUNK_DIRS or low.endswith("cache") or low.startswith("cache-")


def save_files(prefix):
    """[(quelle, relativer Pfad)] — passt zu game_backup.restore_backup()."""
    user_dir = os.path.join(prefix, "pfx", "drive_c", "users", "steamuser")
    found = []
    for sub in SAVE_SUBDIRS:
        base = os.path.join(user_dir, sub)
        # Ein Symlink zeigt aus der Umgebung heraus; sein Ziel bleibt beim
        # Loeschen erhalten und muss nicht gesichert werden.
        if os.path.islink(base):
            continue
        for root, dirs, files in os.walk(base):
            rel_root = os.path.relpath(root, user_dir)
            dirs[:] = [d for d in dirs if not _is_junk(d)
                       and os.path.join(rel_root, d) not in _WINE_DIRS]
            for name in files:
                path = os.path.join(root, name)
                if name.lower() != "desktop.ini" and os.path.isfile(path) \
                        and not os.path.islink(path):
                    found.append((path, os.path.join(rel_root, name)))
    return found


def game_saves(game):
    """(dateien, bytes) ueber alle Umgebungen eines Spiels."""
    files = [item for prefix in reversed(game["prefixes"]) for item in save_files(prefix)]
    size = 0
    for path, _rel in files:
        try:
            size += os.path.getsize(path)
        except OSError:
            pass
    return files, size


def backup_saves(game):
    """Spielstaende sichern. (ok, ordner oder Fehlertext)"""
    files, _size = game_saves(game)
    ok, message = game_backup.create_backup(game["appid"], game["name"], sources=files)
    return ok, game_backup.backup_dir(game["appid"]) if ok else message


# --------------------------------------------------------------------------- #
#  Loeschen
# --------------------------------------------------------------------------- #
def _remove(path):
    """Einen <compatdata|shadercache>/<AppID>-Ordner loeschen. Fehlertext oder ''."""
    parent, name = os.path.split(path)
    if (os.path.basename(parent) not in ("compatdata", "shadercache")
            or not name.isdigit() or os.path.islink(path)):
        return f"{path}: ?"
    try:
        shutil.rmtree(path)
    except OSError as exc:
        log.warning("Loeschen von %s fehlgeschlagen: %s", path, exc)
        return str(exc)
    log.info("Geloescht: %s", path)
    return ""


def delete_game(game):
    """Umgebung und Shader-Cache loeschen. Fehlertext oder ''."""
    if game["appid"] in installed_ids(library_dirs()):
        return "installed"
    errors = [_remove(p) for p in game["prefixes"] + game["shaders"]]
    return next((e for e in errors if e), "")


def delete_shaders(paths):
    """Shader-Caches ohne Spiel loeschen. (freigegebene Bytes, Anzahl Fehler)"""
    installed = installed_ids(library_dirs())
    freed = failed = 0
    for path in paths:
        if os.path.basename(path) in installed:
            continue
        size = dir_size(path)
        if _remove(path):
            failed += 1
        else:
            freed += size
    return freed, failed
