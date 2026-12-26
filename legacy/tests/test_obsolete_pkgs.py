#!/usr/bin/env python3
"""Tests fuer veraltete AUR-Pakete (obsolete_pkgs in tools.json)."""
import json
import os
import subprocess
import sys

import pytest

ROOT = os.path.join(os.path.dirname(__file__), "..")
sys.path.insert(0, os.path.join(ROOT, "core"))
sys.path.insert(0, ROOT)
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import obsolete_pkgs  # noqa: E402
from tabs import obsolete_pkgs_mixin as mixin  # noqa: E402

TOOL = {"key": "intiface-central", "name": "Intiface Central",
        "pkg": "intiface-central-bin", "obsolete_pkgs": ["intiface-central"]}


@pytest.fixture
def pacman(monkeypatch):
    """Nachgebautes pacman: findet Pakete auch ueber provides."""
    installed = set()

    def run(cmd, **_kw):
        assert cmd[:2] == ["pacman", "-Qq"]
        out = []
        for name in cmd[2:]:
            if name in installed:
                out.append(name)
            elif name + "-bin" in installed:
                out.append(name + "-bin")
        return subprocess.CompletedProcess(cmd, 0, "\n".join(out), "")
    monkeypatch.setattr(obsolete_pkgs.shutil, "which", lambda _n: "/usr/bin/pacman")
    monkeypatch.setattr(obsolete_pkgs.proc, "run", run)
    return installed


def test_old_package_is_found(pacman):
    pacman.add("intiface-central")
    assert obsolete_pkgs.find([TOOL, {"key": "x"}]) == [(TOOL, "intiface-central")]
    assert obsolete_pkgs.find([TOOL], declined=["intiface-central"]) == []


def test_bin_package_is_not_mistaken_for_the_old_one(pacman):
    pacman.add("intiface-central-bin")
    assert obsolete_pkgs.find([TOOL]) == []


def test_without_pacman_nothing_happens(monkeypatch):
    monkeypatch.setattr(obsolete_pkgs.shutil, "which", lambda _n: None)
    assert obsolete_pkgs.find([TOOL]) == []


def test_tools_json_names_old_intiface_package():
    with open(os.path.join(ROOT, "config", "tools.json"), encoding="utf-8") as fh:
        tool = next(t for t in json.load(fh)["apps"] if t["key"] == "intiface-central")
    assert tool["obsolete_pkgs"] == ["intiface-central"]
    assert tool["pkg"] not in tool["obsolete_pkgs"]


class _Signal:
    def connect(self, fn):
        self.fn = fn


class _Host(mixin.ObsoletePkgsMixin):
    _exit_cleanup_done = False
    _running = staticmethod(lambda _w: False)

    def __init__(self, action):
        self.action = action
        self.finished = []

    def first_run_ready(self):
        return True

    def _obsolete_install_helper(self):
        return "paru"

    def _ask_obsolete_package(self, _tool, _old):
        return self.action

    def _finish_obsolete_package(self, _tool, text, ok=True):
        self.finished.append(ok)


@pytest.fixture
def jobs(pacman, monkeypatch, tmp_path):
    pacman.add("intiface-central")
    log = []

    def worker(kind, change):
        class Worker:
            def __init__(self, pkgs, helper):
                self.finished_signal = _Signal()
                self.job = (kind, pkgs[0], helper)

            def start(self):
                log.append(self.job)
                change(self.job[1])
                self.finished_signal.fn(True)

            def wait(self):
                pass
        return Worker
    monkeypatch.setattr(mixin, "RemoveWorker", worker("remove", pacman.discard))
    monkeypatch.setattr(mixin, "InstallWorker", worker("install", pacman.add))
    monkeypatch.setattr(mixin.paths, "config_file", lambda name: str(tmp_path / name))
    return log


def test_replace_removes_then_installs(jobs):
    host = _Host("replace")
    host._offer_obsolete_packages([(TOOL, "intiface-central")])
    assert jobs == [("remove", "intiface-central", "paru"),
                    ("install", "intiface-central-bin", "paru")]
    assert host.finished == [True]


def test_only_remove(jobs):
    host = _Host("remove")
    host._offer_obsolete_packages([(TOOL, "intiface-central")])
    assert [job[0] for job in jobs] == ["remove"]
    assert host.finished == [True]


def test_failed_removal_installs_nothing(jobs, monkeypatch):
    monkeypatch.setattr(mixin.obsolete_pkgs, "installed_exact", lambda names: set(names))
    host = _Host("replace")
    host._offer_obsolete_packages([(TOOL, "intiface-central")])
    assert [job[0] for job in jobs] == ["remove"]
    assert host.finished == [False]


def test_cancel_is_remembered(jobs):
    _Host("cancel")._offer_obsolete_packages([(TOOL, "intiface-central")])
    assert jobs == []
    assert mixin.load_declined() == ["intiface-central"]
