#!/usr/bin/env python3
"""Tests fuer die Standard-Startoption PRESSURE_VESSEL_IMPORT_OPENXR_1_RUNTIMES=1."""
import json
import os
import sys

import pytest

HERE = os.path.dirname(__file__)
sys.path.insert(0, os.path.join(HERE, ".."))
sys.path.insert(0, os.path.join(HERE, "..", "core"))

import games as games_db  # noqa: E402

ARG = "PRESSURE_VESSEL_IMPORT_OPENXR_1_RUNTIMES=1"


@pytest.fixture
def config(tmp_path, monkeypatch):
    monkeypatch.setattr(games_db, "APP_CONFIG", str(tmp_path / "config.json"))
    monkeypatch.setattr(games_db, "detect_gpu_vendor", lambda: "amd")


class _Host:
    from tabs.games_mixin import GamesTabMixin as _M
    _saved_launch_options = _M._saved_launch_options


def _options(appid, game):
    return _Host()._saved_launch_options(appid, game)


def test_bei_allen_spielen_an(config):
    for appid, game in games_db.GAMES.items():
        out = _options(appid, game)
        assert out.count(ARG) == 1, (appid, out)
        assert out.index(ARG) < out.index("%command%")


def test_ungetestetes_spiel(config):
    game = {"name": "x", "untested": True, "protons": [], "launch_params": {}, "fixes": []}
    assert _options("123456", game) == ARG + " %command%"


def test_alte_gespeicherte_auswahl_bekommt_es(config):
    with open(games_db.APP_CONFIG, "w") as fh:
        json.dump({"games_launch_toggles": {"620980": {"toggles": ["gamemoderun"], "custom": ""}}}, fh)
    out = _options("620980", games_db.GAMES["620980"])
    assert ARG in out and "gamemoderun" in out and "OXR_NO_TEXTURE_SOURCE_ALPHA=1" in out


def test_abschalten_bleibt_gespeichert(config):
    games_db.save_launch_toggles("620980", ["gamemoderun"], "")
    assert ARG not in _options("620980", games_db.GAMES["620980"])


def test_nicht_doppelt_bei_eigenen_parametern(config):
    games_db.save_launch_toggles("1", ["import_openxr"], ARG + " %command%")
    assert _options("1", {"launch_params": {}}) == ARG + " %command%"


def test_nicht_im_games_json_eintrag():
    assert games_db.strip_default_launch_options(ARG + " %command%") == "%command%"
    assert games_db.strip_default_launch_options("A=1 " + ARG + " %command% -x") == "A=1 %command% -x"
