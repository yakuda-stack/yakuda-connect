#!/usr/bin/env python3
"""Bekannte Fehler des WiVRn-Servers erkennen und beheben."""
import json
import os
import socket
import sys

import pytest

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "core"))

import server_repair
import wivrn_server

BOOST = ("wivrn-server: error while loading shared libraries: libboost_iostreams.so.1.92.0: "
         "cannot open shared object file: No such file or directory\n")


def test_fehlende_bibliothek_wird_genannt():
    found = server_repair.find(BOOST)
    assert found["fix"] == "rebuild"
    assert found["text"].endswith("libboost_iostreams.so.1.92.0")
    assert server_repair.find(BOOST, running=True) is None


@pytest.mark.parametrize("line, running, fix", [
    ("Address already in use", False, "port"),
    ("Failed to find a suitable video encoder", True, "encoder"),
    ("x264 encoder only supports 8-bit encoding", True, "bit_depth"),
])
def test_weitere_fehler(line, running, fix):
    assert server_repair.find(line, running=running)["fix"] == fix


def test_warnungen_und_unbekanntes_zaehlen_nicht():
    assert server_repair.find(" WARN [x] Failed to find a suitable video encoder", running=True) is None
    assert server_repair.find("alles gut") is None


def test_jeder_eintrag_ist_vollstaendig():
    for entry in server_repair.known_errors():
        assert entry["match"] and entry["fix"] in server_repair.FIXES
        assert {"de", "en", "fr"} <= set(entry["text"])


def test_eigener_eintrag_ersetzt_den_mitgelieferten(tmp_path, monkeypatch):
    own = tmp_path / "known_errors.json"
    own.write_text(json.dumps({"errors": [{"key": "encoder", "match": ["xyz"], "text": {"en": "mine"}}]}))
    monkeypatch.setattr(server_repair.paths, "config_file", lambda name: str(tmp_path / name))
    assert server_repair.find("xyz") == {"key": "encoder", "text": "mine", "fix": ""}


def test_befehl_je_system():
    names = ["wivrn-server", "wivrn-dashboard"]
    assert server_repair.rebuild_command("paru", names) == "paru -S --rebuild wivrn-server wivrn-dashboard"
    assert server_repair.rebuild_command("paru", names, foreign=False) == "sudo pacman -Syu"
    assert server_repair.rebuild_command("apt", ["wivrn-server"]).endswith("--reinstall -y wivrn-server")
    assert server_repair.rebuild_command("paru", []) == ""


def test_ldd_ausgabe():
    text = "\tlibboost_iostreams.so.1.92.0 => not found\n\tlibc.so.6 => /usr/lib/libc.so.6 (0x1)\n"
    assert server_repair.not_found(text) == ["libboost_iostreams.so.1.92.0"]


def test_programm_auf_dem_port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        sock.listen()
        port = sock.getsockname()[1]
        assert server_repair.port_user(port)[0] == os.getpid()
    assert server_repair.port_user(port) is None


@pytest.fixture
def window(qapp, tmp_path, monkeypatch):
    import config_manager
    import exit_guard
    import paths
    monkeypatch.setattr(paths, "config_file", lambda name: str(tmp_path / name))
    monkeypatch.setattr(config_manager, "CONFIG_FILE", str(tmp_path / "config.json"))
    monkeypatch.setattr(wivrn_server, "is_running", lambda p=None: False)
    monkeypatch.setattr(wivrn_server, "stop_blocking", lambda *a, **k: True)
    from main import VRApp
    monkeypatch.setattr(VRApp, "are_critical_packages_missing", lambda self: False)
    monkeypatch.setattr(VRApp, "refresh_headset_list", lambda self: None)
    starts = []
    monkeypatch.setattr(VRApp, "start_wivrn_server", lambda self: starts.append(1))
    w = VRApp()
    w._exit_guard = exit_guard.ExitGuard(popen=lambda *a, **k: None)
    w._stop_server_with_app = False
    w._starts = starts
    w._server_log_path = str(tmp_path / "server.log")
    yield w
    w.close()


class Dead:
    def __init__(self, code):
        self.code = code

    def poll(self):
        return self.code


def _crash(window, text, code=127):
    with open(window._server_log_path, "w") as fh:
        fh.write(text)
    window.server_process = Dead(code)
    window._server_running = True
    window._set_toggle_silently(True)
    window._check_early_exit(window.server_process)


def test_absturz_zeigt_grund_und_knopf(window, monkeypatch):
    monkeypatch.setattr(server_repair, "plan", lambda fix: {"kind": "rebuild", "command": "paru"})
    _crash(window, BOOST)
    box = window.ui.server_fix
    assert not box.isHidden() and not box.btn_fix.isHidden()
    assert "libboost" in box.lbl_text.text()
    assert not window._server_running and not window.ui.toggle_server.isChecked()


def test_unbekannter_absturz_zeigt_nur_das_log(window):
    _crash(window, "???", 1)
    assert window.ui.server_fix.btn_fix.isHidden()
    assert window._server_log_path in window.ui.server_fix.lbl_text.text()


def test_alter_start_wird_ignoriert(window):
    window.server_process = Dead(None)
    window._check_early_exit(Dead(1))
    assert window.ui.server_fix.isHidden()


def test_nach_der_reparatur_startet_der_server(window, monkeypatch):
    monkeypatch.setattr(server_repair, "plan", lambda fix: {"kind": "rebuild", "command": "paru"})
    _crash(window, BOOST)
    window.open_server_fix()
    window._server_repair_finished(True)
    assert window._starts == [1]
    window.server_process = Dead(None)
    window._check_early_exit(window.server_process)
    assert window.ui.server_fix.lbl_text.text().startswith("✔")


def test_fehlgeschlagene_reparatur_bleibt_offen(window, monkeypatch):
    monkeypatch.setattr(server_repair, "plan", lambda fix: {"kind": "rebuild", "command": "paru"})
    _crash(window, BOOST)
    window.open_server_fix()
    window._server_repair_finished(False)
    assert not window._fix_dialog.lbl_failed.isHidden()
    assert window._starts == []
