#!/usr/bin/env python3
"""
deadspace_vr.py — Dead Space VR Mod: Dead Space.exe vorbereiten
================================================================
Unter Windows erledigt der Installer des VR-Mods diesen Schritt selbst,
unter Proton geht das nicht. Patola liefert dafuer dsvr-patch-exe.sh mit
seinem Proton-Renegade-Release aus:
  1. Steam-Version: Steams Kopierschutz-Huelle (.bind) mit Steamless entfernen
  2. Large-Address-Aware-Flag setzen (4 GB statt 2 GB Speicher)
Das Original bleibt als "Dead Space.exe.dsvr_orig" liegen.

Die App laedt das Skript und fuehrt es in einem Terminal aus — Terminal,
weil es Meldungen ausgibt (fehlendes Mono, Mod nicht installiert ...),
die der Nutzer lesen soll.
"""

import os
import shlex

import games as games_db
from logging_setup import get_logger

log = get_logger("deadspace_vr")

DEADSPACE_APPID = "17470"
EXE_NAME = "Dead Space.exe"
BACKUP_SUFFIX = ".dsvr_orig"

SCRIPT_URLS = (
    "https://github.com/Patola/Proton/releases/latest/download/dsvr-patch-exe.sh",
    "https://github.com/Patola/Proton/releases/download/"
    "proton-renegade-11.0-20261207/dsvr-patch-exe.sh",
)
GUIDE_URL = "https://github.com/Patola/Proton/blob/proton-renegade/renegade/games/DeadSpaceVR.md"

SCRIPT_DIR = os.path.join(os.path.expanduser("~"),
                          ".config/yakuda-connect/tools/dsvr")
SCRIPT_PATH = os.path.join(SCRIPT_DIR, "dsvr-patch-exe.sh")

LAA_FLAG = 0x20


def game_dir():
    """Spielordner von Dead Space (Steam) oder "" wenn nicht installiert."""
    for app in games_db.installed_steam_apps():
        if app.get("appid") != DEADSPACE_APPID:
            continue
        path = os.path.join(app["steamapps"], "common", app.get("installdir") or "")
        if os.path.isfile(os.path.join(path, EXE_NAME)):
            return path
    return ""


def _read_header(exe):
    with open(exe, "rb") as f:
        return f.read(4096)


def _pe_flags(head):
    pe_off = int.from_bytes(head[60:64], "little")
    return int.from_bytes(head[pe_off + 22:pe_off + 24], "little")


def state(path=None):
    """Zustand der EXE — gleiche Pruefung wie im Skript.

    "no_game"   : Dead Space nicht gefunden
    "ea_app"    : EA-App-Version (.ooa), der Mod braucht Steam oder GOG
    "no_mod"    : Mod noch nicht installiert (Ordner dsvr fehlt)
    "patched"   : EXE ist fertig vorbereitet
    "unpatched" : Mod da, EXE noch nicht vorbereitet
    """
    path = path or game_dir()
    if not path:
        return "no_game"
    exe = os.path.join(path, EXE_NAME)
    try:
        head = _read_header(exe)
        flags = _pe_flags(head)
    except Exception as exc:
        log.warning("Dead Space.exe nicht lesbar — %s", exc)
        return "no_game"
    if b".ooa" in head:
        return "ea_app"
    if flags & LAA_FLAG and b".bind" not in head:
        return "patched"
    if not os.path.isdir(os.path.join(path, "dsvr")):
        return "no_mod"
    return "unpatched"


def has_backup(path=None):
    path = path or game_dir()
    return bool(path) and os.path.isfile(os.path.join(path, EXE_NAME + BACKUP_SUFFIX))


def terminal_line(path, undo=False, texts=None):
    """Shell-Zeile fuers Terminal: Skript laden (neuestes Release, sonst der
    fest eingetragene Renegade-Build) und mit dem Spielordner ausfuehren.
    Das Fenster bleibt am Ende offen, damit Meldungen lesbar sind."""
    texts = texts or {}
    script = shlex.quote(SCRIPT_PATH)
    downloads = " || ".join(
        f"curl -fsSL -o {script} {shlex.quote(url)}" for url in SCRIPT_URLS)
    args = (["--undo"] if undo else []) + [path]
    run = "bash " + script + " " + " ".join(shlex.quote(a) for a in args)
    fail_dl = shlex.quote(texts.get("download_failed", "Download failed."))
    exit_text = texts.get("exit_code", "Exit code")
    enter_text = texts.get("press_enter", "Press enter ... ")
    return (f"mkdir -p {shlex.quote(SCRIPT_DIR)}; "
            f"if {downloads}; then {run}; rc=$?; else echo {fail_dl}; rc=1; fi; echo; "
            f"if [ $rc -ne 0 ]; then echo \"{exit_text} $rc\"; fi; "
            f"read -rp \"{enter_text}\" _")


def terminal_argv(terminal, path, undo=False, texts=None):
    """Kompletter Startbefehl fuer find_terminal()-Ergebnis (programm, flags)."""
    program, flags = terminal
    return [program] + list(flags or []) + ["bash", "-c", terminal_line(path, undo, texts)]
