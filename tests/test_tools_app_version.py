#!/usr/bin/env python3
"""Tests fuer das Feld app_version in tools.json (Tool erst ab einer App-Version zeigen)."""
import json
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "core"))

import programs  # noqa: E402


def test_without_field_always_shown():
    assert programs.supported_by_app({"key": "x"}, "1.0.0")


def test_older_app_hides_newer_tool():
    tool = {"key": "x", "app_version": "1.5.4"}
    assert not programs.supported_by_app(tool, "1.5.3")
    assert programs.supported_by_app(tool, "1.5.4")
    assert programs.supported_by_app(tool, "1.6.0")


def test_spelling_variants():
    assert not programs.supported_by_app({"key": "x", "Appversion": " 2.0.0"}, "1.9.9")
    assert programs.supported_by_app({"key": "x", "app_version": "v1.0.0"}, "1.0.0")


def test_unreadable_value_is_shown():
    assert programs.supported_by_app({"key": "x", "app_version": "neu"}, "1.0.0")


def test_load_filters_bundled_and_user_list(tmp_path, monkeypatch):
    bundled = tmp_path / "bundled.json"
    user = tmp_path / "user.json"
    bundled.write_text(json.dumps({"apps": [{"key": "alt"}, {"key": "neu", "app_version": "99.0.0"}],
                                   "osc": []}))
    user.write_text(json.dumps({"apps": [{"key": "eigen", "app_version": "99.0.0"}],
                                "osc": [{"key": "osc1"}]}))
    monkeypatch.setattr(programs, "TOOLS_JSON_BUNDLED", str(bundled))
    monkeypatch.setattr(programs, "TOOLS_JSON_USER", str(user))
    apps, osc = programs.load_tools_config()
    assert [t["key"] for t in apps] == ["alt"]
    assert [t["key"] for t in osc] == ["osc1"]


def test_questlhsync_needs_154():
    path = os.path.join(os.path.dirname(__file__), "..", "config", "tools.json")
    with open(path, encoding="utf-8") as fh:
        tool = next(t for t in json.load(fh)["apps"] if t["key"] == "questlhsync")
    assert tool["app_version"] == "1.5.4"
    assert programs.supported_by_app(tool)
