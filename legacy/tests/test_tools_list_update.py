#!/usr/bin/env python3
"""Tests fuer die Werkzeugliste von GitHub (tools_online.json) und den Pfeil am Tools-Eintrag."""
import json
import os
import sys

import pytest

ROOT = os.path.join(os.path.dirname(__file__), "..")
sys.path.insert(0, os.path.join(ROOT, "core"))
sys.path.insert(0, ROOT)
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import programs  # noqa: E402


def _config(version, *keys):
    return {"info": {"version": version},
            "apps": [{"key": k, "name": k, "pkg": k, "start_cmd": k} for k in keys], "osc": []}


@pytest.fixture
def lists(tmp_path, monkeypatch):
    for name in ("BUNDLED", "ONLINE", "USER"):
        monkeypatch.setattr(programs, f"TOOLS_JSON_{name}", str(tmp_path / f"{name}.json"))

    def write(name, data):
        (tmp_path / f"{name}.json").write_text(json.dumps(data), encoding="utf-8")
    write("BUNDLED", _config("1.3.6", "alt"))
    return write


def _keys():
    return [t["key"] for t in programs.load_tools_config()[0]]


def test_newer_online_list_wins(lists):
    lists("ONLINE", _config("1.3.10", "neu"))
    assert _keys() == ["neu"]
    assert programs.tools_list_version() == "1.3.10"


@pytest.mark.parametrize("version", ["1.3.6", "1.3.5"])
def test_bundled_list_wins_after_app_update(lists, version):
    lists("ONLINE", _config(version, "neu"))
    assert _keys() == ["alt"]


def test_user_entries_stay(lists):
    lists("ONLINE", _config("2.0.0", "neu"))
    lists("USER", {"apps": [{"key": "eigen"}]})
    assert _keys() == ["neu", "eigen"]


@pytest.mark.parametrize("broken", [
    [], {}, _config("9.0.0"), {"info": {"version": "9.0.0"}, "apps": [{"key": "x"}]},
    {"info": {"version": "9.0.0"}, "apps": [{"key": "x", "name": "x", "pkg": "x"}]},
])
def test_broken_list_is_refused(lists, broken):
    lists("ONLINE", broken)
    assert _keys() == ["alt"]
    with pytest.raises(ValueError):
        programs.apply_remote_tools_config(broken)


def test_check_and_apply(lists, monkeypatch):
    remote = _config("1.4.0", "neu")
    monkeypatch.setattr(programs, "fetch_remote_tools_config", lambda timeout=8: remote)
    assert programs.remote_tools_update_available() == (True, "1.4.0")
    assert programs.apply_remote_tools_config(remote) == "1.4.0"
    assert _keys() == ["neu"]
    assert programs.remote_tools_update_available() == (False, "1.4.0")


def test_no_network_means_no_update(lists, monkeypatch):
    def offline(timeout=8):
        raise OSError("offline")
    monkeypatch.setattr(programs, "fetch_remote_tools_config", offline)
    assert programs.remote_tools_update_available() == (False, "")


def test_modding_page(monkeypatch):
    monkeypatch.setattr(programs, "TOOLS_APPS", [
        {"key": "app"}, {"key": "mod", "page": "modding"}, {"key": "komisch", "page": "gibtsnicht"}])
    monkeypatch.setattr(programs, "TOOLS_OSC", [{"key": "osc"}])
    pages = {p: [t["key"] for t in programs.tools_for_page(p)] for p in programs.TOOL_PAGES}
    assert pages == {"apps": ["app", "komisch"], "osc": ["osc"], "modding": ["mod"]}
