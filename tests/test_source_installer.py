#!/usr/bin/env python3
"""Tests fuer core/source_installer.py (Installationsweg "Aus Quellcode bauen", z. B. QuestLHSync)."""
import json
import os
import subprocess
import sys

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "core"))

import appimage_installer as appimg  # noqa: E402
import source_installer as si  # noqa: E402

ROOT_DIR = os.path.join(os.path.dirname(__file__), "..")


def _tool():
    with open(os.path.join(ROOT_DIR, "config", "tools.json"), encoding="utf-8") as fh:
        data = json.load(fh)
    return next(t for t in data["apps"] if t["key"] == "questlhsync")


@pytest.fixture
def home(tmp_path, monkeypatch):
    monkeypatch.setattr(si, "SOURCE_TOOLS_DIR", str(tmp_path / ".config/yakuda-connect/tools/source"))
    monkeypatch.setattr(si, "LOCAL_BIN", str(tmp_path / ".local/bin"))
    return tmp_path


def _fake_install(tool, rev="c10dc6fb2b1e6e6a86043c11098c9f69f09f822d"):
    os.makedirs(os.path.dirname(si.binary_path(tool)), exist_ok=True)
    with open(si.binary_path(tool), "w") as fh:
        fh.write("#!/bin/sh\n")
    os.chmod(si.binary_path(tool), 0o755)
    with open(os.path.join(si.tool_root(tool), si.REVISION_NAME), "w") as fh:
        fh.write(rev + "\n")
    os.makedirs(os.path.dirname(si.link_path(tool)), exist_ok=True)
    os.symlink(si.binary_path(tool), si.link_path(tool))


def test_entry_has_required_fields():
    tool = _tool()
    assert tool["install_methods"] == ["source"]
    assert si.available(tool)
    assert set(tool["source_sys_deps"]) == {"arch", "fedora", "debian", "suse"}


def test_source_method_is_offered():
    tool = _tool()
    assert appimg.detect_install_methods(tool) == ["source"]
    assert "source" not in appimg.detect_install_methods({**tool, "install_methods": ["aur"]})
    assert "source" not in appimg.detect_install_methods({**tool, "source_build": ""})


@pytest.mark.parametrize("lang", ["de", "en", "fr"])
def test_script_is_valid_bash(home, lang, tmp_path):
    script = tmp_path / "install.sh"
    script.write_text(si.build_script(_tool(), lang))
    res = subprocess.run(["bash", "-n", str(script)], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr


def test_script_clones_branch_and_links(home):
    text = si.build_script(_tool(), "en")
    assert "git clone --depth 1 --branch linux-support" in text
    assert "out/questlhsync-xr" in text
    assert "pacman -T" in text
    assert si.link_path(_tool()) in text


def test_status_and_uninstall(home):
    tool = _tool()
    assert si.local_status(tool) == (False, "")
    _fake_install(tool)
    assert si.local_status(tool) == (True, "linux-support · c10dc6f")
    si.uninstall(tool)
    assert not os.path.exists(si.tool_root(tool))
    assert not os.path.lexists(si.link_path(tool))


def test_uninstall_keeps_foreign_command(home):
    tool = _tool()
    os.makedirs(os.path.dirname(si.link_path(tool)), exist_ok=True)
    with open(si.link_path(tool), "w") as fh:
        fh.write("fremd")
    si.uninstall(tool)
    assert os.path.exists(si.link_path(tool))


def test_update_available(home, monkeypatch):
    tool = _tool()
    _fake_install(tool, rev="aaaaaaa")
    monkeypatch.setattr(si, "latest_revision", lambda t, timeout=8: "bbbbbbbbbb")
    assert si.update_available(tool)
    monkeypatch.setattr(si, "latest_revision", lambda t, timeout=8: "aaaaaaa1234")
    assert not si.update_available(tool)
    monkeypatch.setattr(si, "latest_revision", lambda t, timeout=8: "")
    assert not si.update_available(tool)


def test_install_notice_in_all_languages():
    import programs
    tool = _tool()
    for lang in ("de", "en", "fr"):
        text = programs.tool_text(tool, "install_notice", lang)
        assert "Steam Frame" in text and "Pico" in text and "Magisk" in text
