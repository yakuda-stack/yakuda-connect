#!/usr/bin/env python3
"""
core/cli_cleanup.py — YC-cleanup: Proton-Reste im Terminal aufraeumen
=====================================================================
    YC-cleanup          fragt pro Spiel
    YC-cleanup list     zeigt nur, was da ist, und loescht nichts

Gesucht und geloescht wird in core/proton_cleanup.py. Ohne echtes Terminal
(Skript, Pipe) wird nie etwas geloescht. Kein Qt.
"""
import subprocess
import time

import games as games_db
import proton_cleanup as cleanup
from cli import _ask, _interactive, _yes, bold, dim, green, red, yellow
from translations import tr

STEAM_EXIT_TIMEOUT_S = 30


def size_text(size):
    value = float(size)
    for unit in ("B", "KB", "MB"):
        if value < 1024:
            return f"{value:.0f} {unit}"
        value /= 1024
    return f"{value:.1f} GB"


def _title(game):
    name = game["name"] or tr("cleanup_unknown_game")
    return f"{name} ({game['appid']})"


def _line(game):
    used = time.strftime("%d.%m.%Y", time.localtime(game["last_used"])) if game["last_used"] else "?"
    return f"{bold(_title(game))}   {size_text(game['size'])}   " + \
        dim(tr("cleanup_last_used").format(date=used))


def _yes_default(prompt):
    """Ja/Nein-Frage, bei der Enter "Ja" bedeutet. Abbruch (Strg+C) -> None."""
    answer = _ask(f"{prompt} [{tr('cli_yes_key').upper()}/n] ")
    if answer is None:
        return None
    return not answer.lower().startswith("n")


def _close_steam():
    """Steam muss zu sein: es legt Ordner sonst neu an oder laedt gerade."""
    if not games_db.steam_is_running():
        return True
    print(yellow(tr("cleanup_steam_running")))
    command = games_db.steam_shutdown_cmd()
    if not command or not _yes(tr("cleanup_steam_close")):
        return False
    try:
        subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    except OSError:
        return False
    print(dim(tr("cleanup_steam_waiting")))
    for _ in range(STEAM_EXIT_TIMEOUT_S):
        time.sleep(1)
        if not games_db.steam_is_running():
            return True
    print(red(tr("cleanup_steam_timeout")))
    return False


def _delete(game, backup):
    """Ein Spiel loeschen, auf Wunsch erst sichern. Freigegebene Bytes."""
    if backup:
        ok, info = cleanup.backup_saves(game)
        if not ok:
            # Ohne die gewuenschte Sicherung wird nicht geloescht.
            print(red("  ✖ " + tr("cleanup_backup_failed").format(error=info)))
            return 0
        print(green("  ✔ " + tr("cleanup_backup_done").format(path=info)))
    error = cleanup.delete_game(game)
    if error == "installed":
        print(yellow("  " + tr("cleanup_reinstalled")))
        return 0
    if error:
        print(red("  ✖ " + tr("cleanup_delete_failed").format(error=error)))
        return 0
    print(green("  ✔ " + tr("cleanup_deleted").format(size=size_text(game["size"]))))
    return game["size"]


def _ask_backup(game):
    """True/False: sichern oder nicht. None: abgebrochen."""
    files, size = cleanup.game_saves(game)
    if not files:
        print(dim("  " + tr("cleanup_no_saves")))
        return False
    return _yes_default("  " + tr("cleanup_backup_ask").format(
        count=len(files), size=size_text(size)))


def _delete_all(games):
    """„Alle loeschen“: Liste, Frage nach der Sicherung, letzte Bestaetigung."""
    print()
    for game in games:
        print("  • " + _line(game))
    print()
    backup = _yes_default(tr("cleanup_backup_all_ask"))
    if backup is None:
        return 0
    total = size_text(sum(g["size"] for g in games))
    if not _yes(bold(tr("cleanup_all_confirm").format(count=len(games), size=total))):
        print(tr("cleanup_kept_all"))
        return 0
    freed = 0
    for game in games:
        print(bold(_title(game)))
        freed += _delete(game, backup and bool(cleanup.game_saves(game)[0]))
    return freed


def _ask_games(games):
    """Spiel fuer Spiel fragen. (freigegebene Bytes, abgebrochen)"""
    freed = 0
    for index, game in enumerate(games):
        print(f"\n[{index + 1}/{len(games)}] {_line(game)}")
        while True:
            answer = _ask("  " + tr("cleanup_choice") + " ")
            # Nur ganze Antworten: "abbrechen" darf nicht als "a" = alle gelten.
            key = "q" if answer is None else answer.lower()
            if key == "q":
                return freed, True
            if key == "a":
                return freed + _delete_all(games[index:]), False
            if key in ("n", "nein", "no", "non"):
                print(dim("  " + tr("cleanup_kept")))
                break
            if key in ("j", "y", "o", "ja", "yes", "oui"):
                backup = _ask_backup(game)
                if backup is None:
                    return freed, True
                freed += _delete(game, backup)
                break
    return freed, False


def _run(list_only):
    list_only = list_only or not _interactive()
    print(bold(tr("cleanup_title")))
    if not list_only and not _close_steam():
        print(tr("cleanup_aborted"))
        return 1
    print(dim(tr("cleanup_searching")))
    try:
        games, shaders, skipped = cleanup.find_leftovers()
        if skipped:
            print(dim(tr("cleanup_foreign_skipped").format(count=skipped)))
        if not games and not shaders:
            print(green("✔ " + tr("cleanup_nothing")))
            return 0
        if games:
            print("\n" + tr("cleanup_found").format(
                count=len(games), size=size_text(sum(g["size"] for g in games))))
        shader_size = sum(cleanup.dir_size(p) for p in shaders)
        shader_text = tr("cleanup_shaders_found").format(
            count=len(shaders), size=size_text(shader_size))
        if list_only:
            for game in games:
                print("  • " + _line(game))
            if shaders:
                print("\n" + shader_text)
            return 0
        freed, aborted = 0, False
        if games:
            print(yellow(tr("cleanup_warning")))
            freed, aborted = _ask_games(games)
        if shaders and not aborted:
            print("\n" + shader_text)
            if _yes_default(tr("cleanup_shaders_ask")):
                removed, failed = cleanup.delete_shaders(shaders)
                freed += removed
                if failed:
                    print(red(tr("cleanup_shaders_failed").format(count=failed)))
        print("\n" + bold(tr("cleanup_freed").format(size=size_text(freed))))
        return 0
    except cleanup.CleanupBlocked as exc:
        print(red(tr("cleanup_library_missing")))
        for path in exc.paths:
            print(f"  • {path}")
        print(tr("cleanup_library_hint"))
        return 1


def run(option=None):
    """``option``: "list" = nur anzeigen, "window" = eigenes Fenster, am Ende warten."""
    code = _run(list_only=(option == "list"))
    if option == "window" and _interactive():
        _ask("\n" + tr("cleanup_press_enter") + " ")
    return code
