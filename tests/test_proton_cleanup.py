#!/usr/bin/env python3
"""Tests fuer YC-cleanup (core/proton_cleanup.py, core/cli_cleanup.py).

Alles laeuft in einem nachgebauten Steam-Ordner unter tmp_path.
"""
import os
import shutil
import sys

import pytest

ROOT = os.path.join(os.path.dirname(__file__), "..")
sys.path.insert(0, os.path.join(ROOT, "core"))
sys.path.insert(0, ROOT)

import cli  # noqa: E402
import cli_cleanup  # noqa: E402
import game_backup  # noqa: E402
import proton_cleanup as pc  # noqa: E402
from translations import tr  # noqa: E402

INSTALLED, GONE, GONE_D2, SHADER_ONLY = "111", "222", "333", "444"
SHORTCUT = str(0x80000000 + 5)
USER = "pfx/drive_c/users/steamuser"


class Steam:
    def __init__(self, tmp):
        self.root = tmp / "Steam"
        self.disk2 = tmp / "disk2"
        self.backups = tmp / "backups"
        for lib in (self.root, self.disk2):
            (lib / "steamapps").mkdir(parents=True)
        self.vdf(self.root, self.disk2)
        self.manifest(self.root, INSTALLED)
        self.prefix(self.root, INSTALLED)
        self.prefix(self.root, GONE, save="AppData/Local/Temple/Saved/SaveGames/slot.sav")
        self.prefix(self.disk2, GONE_D2)
        self.prefix(self.root, SHORTCUT)
        self.prefix(self.root, "0")
        for appid in (INSTALLED, GONE, SHADER_ONLY, SHORTCUT):
            self.write(self.root / "steamapps/shadercache" / appid / "x.bin", "s")

    @staticmethod
    def write(path, text="x"):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def vdf(self, *libs):
        text = "".join(f'"{i}" {{ "path"\t\t"{p}" }}\n' for i, p in enumerate(libs))
        self.write(self.root / "steamapps/libraryfolders.vdf", text)

    def manifest(self, lib, appid):
        self.write(lib / f"steamapps/appmanifest_{appid}.acf", f'"appid" "{appid}"')

    def prefix(self, lib, appid, save=None):
        base = lib / "steamapps/compatdata" / appid
        self.write(base / "pfx/user.reg")
        self.write(base / USER / "AppData/Roaming/Microsoft/Windows/wine.txt")
        if save:
            self.write(base / USER / save, "spielstand")

    def has(self, lib, appid, kind="compatdata"):
        return (lib / "steamapps" / kind / appid).exists()


@pytest.fixture
def steam(tmp_path, monkeypatch):
    fake = Steam(tmp_path)
    monkeypatch.setattr(pc.venv, "steam_data_roots", lambda: [str(fake.root)])
    monkeypatch.setattr(pc.steam_appinfo, "commons", lambda ids: ({GONE: {"name": "Temple"}}, True))
    monkeypatch.setattr(game_backup, "BACKUP_ROOT", str(fake.backups))
    monkeypatch.setattr(cli_cleanup.games_db, "steam_is_running", lambda: False)
    monkeypatch.setattr(cli_cleanup, "_interactive", lambda: True)
    return fake


def answers(monkeypatch, *replies):
    queue = list(replies)

    def ask(_prompt):
        assert queue, f"unerwartete Frage: {_prompt}"
        return queue.pop(0)
    monkeypatch.setattr(cli, "_ask", ask)
    monkeypatch.setattr(cli_cleanup, "_ask", ask)
    return queue


def ids():
    games, shaders, skipped = pc.find_leftovers()
    return {g["appid"] for g in games}, [os.path.basename(p) for p in shaders], skipped


# ---- finden --------------------------------------------------------------- #
def test_finds_only_uninstalled_steam_games(steam):
    assert ids() == ({GONE, GONE_D2}, [SHADER_ONLY], 1)


def test_manifest_in_other_library_counts_as_installed(steam):
    steam.manifest(steam.disk2, GONE)
    assert ids()[0] == {GONE_D2}


def test_missing_library_blocks_everything(steam):
    shutil.rmtree(steam.disk2)
    with pytest.raises(pc.CleanupBlocked):
        pc.find_leftovers()
    assert cli_cleanup.run() == 1
    assert steam.has(steam.root, GONE)


def test_symlinked_prefix_is_ignored(steam, tmp_path):
    (tmp_path / "echt").mkdir()
    (steam.root / "steamapps/compatdata/555").symlink_to(tmp_path / "echt")
    assert "555" not in ids()[0]


# ---- Spielstaende --------------------------------------------------------- #
def test_saves_in_appdata_local_are_backed_up_and_restorable(steam):
    game = next(g for g in pc.find_leftovers()[0] if g["appid"] == GONE)
    ok, folder = pc.backup_saves(game)
    rel = "AppData/Local/Temple/Saved/SaveGames/slot.sav"
    assert ok and open(os.path.join(folder, "files", rel)).read() == "spielstand"
    assert pc.delete_game(game) == ""
    steam.prefix(steam.disk2, GONE)
    assert game_backup.restore_backup(GONE)[0]
    assert (steam.disk2 / "steamapps/compatdata" / GONE / USER / rel).read_text() == "spielstand"


def test_wine_files_are_no_saves(steam):
    game = next(g for g in pc.find_leftovers()[0] if g["appid"] == GONE_D2)
    assert pc.game_saves(game) == ([], 0)


def test_linked_documents_folder_survives(steam, tmp_path):
    Steam.write(tmp_path / "Dokumente/wichtig.txt")
    (steam.disk2 / "steamapps/compatdata" / GONE_D2 / USER / "Documents").symlink_to(tmp_path / "Dokumente")
    game = next(g for g in pc.find_leftovers()[0] if g["appid"] == GONE_D2)
    assert pc.game_saves(game)[0] == [] and pc.delete_game(game) == ""
    assert (tmp_path / "Dokumente/wichtig.txt").exists()


# ---- loeschen ------------------------------------------------------------- #
def test_reinstalled_game_is_not_deleted(steam):
    game = next(g for g in pc.find_leftovers()[0] if g["appid"] == GONE)
    steam.manifest(steam.root, GONE)
    assert pc.delete_game(game) == "installed"
    assert steam.has(steam.root, GONE)


def test_remove_refuses_other_folders(steam):
    for path in ("steamapps", "steamapps/compatdata", "steamapps/compatdata/abc"):
        assert pc._remove(str(steam.root / path))
    assert steam.has(steam.root, GONE)


# ---- Dialog --------------------------------------------------------------- #
def test_ask_per_game(steam, monkeypatch):
    order = [g["appid"] for g in pc.find_leftovers()[0]]
    replies = {GONE: ["j", ""], GONE_D2: ["n"]}
    left = answers(monkeypatch, *[r for a in order for r in replies[a]], "n")
    assert cli_cleanup.run() == 0 and not left
    assert not steam.has(steam.root, GONE) and not steam.has(steam.root, GONE, "shadercache")
    assert steam.has(steam.disk2, GONE_D2)
    assert steam.has(steam.root, SHADER_ONLY, "shadercache")
    assert game_backup.has_backup(GONE)


def test_delete_all_needs_confirmation(steam, monkeypatch):
    answers(monkeypatch, "a", "", "", "n")
    cli_cleanup.run()
    assert steam.has(steam.root, GONE) and steam.has(steam.disk2, GONE_D2)


def test_delete_all_keeps_installed_and_foreign(steam, monkeypatch):
    answers(monkeypatch, "a", "", "j", "")
    cli_cleanup.run()
    assert not steam.has(steam.root, GONE) and not steam.has(steam.disk2, GONE_D2)
    assert not steam.has(steam.root, SHADER_ONLY, "shadercache")
    for appid in (INSTALLED, SHORTCUT, "0"):
        assert steam.has(steam.root, appid)
    assert steam.has(steam.root, INSTALLED, "shadercache")


def test_unclear_answer_asks_again(steam, monkeypatch):
    answers(monkeypatch, "abbrechen", "", "q")
    cli_cleanup.run()
    assert steam.has(steam.root, GONE) and steam.has(steam.disk2, GONE_D2)


def test_failed_backup_prevents_deletion(steam, monkeypatch):
    monkeypatch.setattr(pc.game_backup, "create_backup", lambda *a, **k: (False, "voll"))
    game = next(g for g in pc.find_leftovers()[0] if g["appid"] == GONE)
    assert cli_cleanup._delete(game, backup=True) == 0
    assert steam.has(steam.root, GONE)


@pytest.mark.parametrize("option,interactive", [("list", True), (None, False)])
def test_list_and_scripts_never_delete(steam, monkeypatch, capsys, option, interactive):
    monkeypatch.setattr(cli_cleanup, "_interactive", lambda: interactive)
    answers(monkeypatch)
    assert cli_cleanup.run(option) == 0
    assert "Temple (222)" in capsys.readouterr().out
    assert steam.has(steam.root, GONE)


def test_running_steam_stops_cleanup(steam, monkeypatch):
    monkeypatch.setattr(cli_cleanup.games_db, "steam_is_running", lambda: True)
    monkeypatch.setattr(cli_cleanup.games_db, "steam_shutdown_cmd", lambda: None)
    answers(monkeypatch)
    assert cli_cleanup.run() == 1 and steam.has(steam.root, GONE)


def test_shims_are_the_same_everywhere():
    import cli_install
    for name in ("install.sh", "packaging/aur/PKGBUILD"):
        text = open(os.path.join(ROOT, name), encoding="utf-8").read()
        for shim, command in cli_install.SHIMS.items():
            assert f"{shim}:{command}" in text, f"{shim} fehlt in {name}"


def test_texts_exist():
    assert tr("cleanup_title") != "cleanup_title"
