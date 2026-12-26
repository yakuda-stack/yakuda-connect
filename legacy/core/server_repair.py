#!/usr/bin/env python3
"""
core/server_repair.py — bekannte Fehler des WiVRn-Servers erkennen und beheben
=============================================================================
Die Fehler stehen in config/known_errors.json (Suchtext, Erklaerung, Loesung).
Eigene Eintraege: ~/.config/yakuda-connect/known_errors.json, gleicher Aufbau.

Dieses Modul kennt kein Qt. Oberflaeche: ui/server_fix.py.
"""
import json
import os
import shlex
import shutil
import signal
import tempfile
import time

import appimage_installer as appimg
import paths
import proc
import vr_environment as venv
from jsonio import read_json
from logging_setup import get_logger
from translations import get_language

log = get_logger("repair")

FILE = "known_errors.json"
BUNDLED = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "config", FILE)
FOUND = "{found}"
HARMLESS = (" WARN ", " INFO ", " DEBUG ")
LOG_TAIL = 64 * 1024
FIXES = ("rebuild", "port", "encoder", "bit_depth")
TCP_TABLES = ("/proc/net/tcp", "/proc/net/tcp6")
LISTENING = "0A"
TERMINAL_TIMEOUT = 2 * 60 * 60
PORT_TIMEOUT = 5


def known_errors():
    errors = {}
    for path in (BUNDLED, paths.config_file(FILE)):
        data = read_json(path, default={})
        entries = data.get("errors", []) if isinstance(data, dict) else []
        for entry in entries:
            if isinstance(entry, dict) and entry.get("key"):
                errors[entry["key"]] = entry
    return list(errors.values())


def read_log(path):
    try:
        with open(path, "rb") as fh:
            fh.seek(0, os.SEEK_END)
            fh.seek(max(0, fh.tell() - LOG_TAIL))
            return fh.read().decode("utf-8", "replace")
    except OSError:
        return ""


def _matched(line, pattern):
    if FOUND not in pattern:
        return "" if pattern and pattern in line else None
    before, after = pattern.split(FOUND, 1)
    if before not in line:
        return None
    rest = line.split(before, 1)[1]
    if after and after not in rest:
        return None
    return (rest.split(after, 1)[0] if after else rest).strip()


def find(text, running=False, errors=None):
    """Bekannter Fehler im Log als {"key", "text", "fix"} oder None."""
    lines = [line for line in text.splitlines() if not any(level in line for level in HARMLESS)]
    for entry in known_errors() if errors is None else errors:
        if running and not entry.get("running"):
            continue
        for line in lines:
            for pattern in entry.get("match", []):
                detail = _matched(line, pattern)
                if detail is None:
                    continue
                texts = entry.get("text", {})
                shown = texts.get(get_language()) or texts.get("en") or next(iter(texts.values()), "")
                fix = entry.get("fix", "")
                return {"key": entry["key"], "text": shown.replace(FOUND, detail),
                        "fix": fix if fix in FIXES else ""}
    return None


def rebuild_command(kind, packages, foreign=True):
    if not packages:
        return ""
    names = " ".join(packages)
    if kind in ("dnf", "apt", "flatpak"):
        return {
            "dnf": f"sudo dnf upgrade --refresh -y; sudo dnf reinstall -y {names}",
            "apt": f"sudo apt-get update; sudo apt-get install --reinstall -y {names}",
            "flatpak": f"flatpak update -y {names}",
        }[kind]
    if not foreign:
        return "sudo pacman -Syu"
    if kind == "shelly":
        return "; ".join(f"shelly install aur {name}" for name in packages)
    if kind == "trizen":
        return f"trizen -S {names}"
    return f"{kind} -S --rebuild {names}"


def _arch_helper():
    helpers = appimg.available_aur_helpers()
    if "paru" in helpers:
        return "paru"
    if helpers:
        return helpers[0]
    return "shelly" if appimg.shelly_available() else ""


def _rebuild_plan():
    if venv.wivrn_uses_flatpak():
        return {"kind": "reinstall", "command": rebuild_command("flatpak", [venv.WIVRN_FLATPAK_ID])}
    if appimg.is_arch_based() and not appimg.is_steamos():
        packages = [name for name in ("wivrn-server", "wivrn-dashboard")
                    if proc.run_ok(["pacman", "-Qq", name], check_log=False)]
        foreign = proc.run_ok(["pacman", "-Qmq", "wivrn-server"], check_log=False)
        helper = _arch_helper()
        if foreign and not helper:
            return None
        command = rebuild_command(helper, packages, foreign)
        return {"kind": "rebuild" if foreign else "reinstall", "command": command} if command else None
    if appimg.is_fedora_based():
        return {"kind": "reinstall", "command": rebuild_command("dnf", ["wivrn"])}
    if appimg.is_debian_based():
        return {"kind": "reinstall", "command": rebuild_command("apt", ["wivrn-server"])}
    return None


def plan(fix):
    """Was hilft? None = nur erklaeren, kein Knopf."""
    data = read_json(venv.wivrn_config_file(), default={})
    data = data if isinstance(data, dict) else {}
    if fix == "rebuild":
        return _rebuild_plan()
    if fix == "port":
        import wivrn_net
        port = wivrn_net.read_current(data)["port"]
        user = port_user(port)
        return {"kind": "port", "port": port, "pid": user[0], "name": user[1]} if user else None
    if fix == "encoder":
        return {"kind": "encoder"} if data.get("encoder") else None
    if fix == "bit_depth":
        return {"kind": "bits"} if data.get("bit-depth") == 10 else None
    return None


def missing_libraries():
    if venv.wivrn_uses_flatpak():
        return []
    binary = venv.wivrn_server_binary()
    if not binary:
        return ["wivrn-server"]
    return not_found(proc.output_of(["ldd", binary]))


def not_found(text):
    return [line.split()[0] for line in text.splitlines() if "=> not found" in line]


def run_in_terminal(command, cancelled=lambda: False):
    """Oeffnet ein Terminal und wartet, bis der Befehl fertig oder das Fenster zu ist."""
    import subprocess

    import cli_install
    folder = tempfile.mkdtemp(prefix="yc-repair-")
    marker = os.path.join(folder, "done")
    script = (f"trap 'touch {shlex.quote(marker)}' EXIT; trap 'exit 1' HUP TERM; "
              f"echo {shlex.quote('$ ' + command)}; echo; {command}; "
              "echo; echo 'Done. Press Enter to close.'; read -r")
    argv = cli_install.terminal_command(["bash", "-c", script])
    try:
        if not argv:
            return False
        env = {k: v for k, v in os.environ.items() if k not in ("PYTHONPATH", "PYTHONHOME", "LD_LIBRARY_PATH")}
        try:
            subprocess.Popen(argv, env=env, start_new_session=True, stdin=subprocess.DEVNULL,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        except OSError as exc:
            log.warning("Terminal konnte nicht gestartet werden: %s", exc)
            return False
        deadline = time.monotonic() + TERMINAL_TIMEOUT
        while not os.path.exists(marker):
            if cancelled() or time.monotonic() > deadline:
                return False
            time.sleep(0.3)
        return True
    finally:
        shutil.rmtree(folder, ignore_errors=True)


def _listeners(port):
    sockets = set()
    for path in TCP_TABLES:
        try:
            with open(path) as fh:
                lines = fh.readlines()[1:]
        except OSError:
            continue
        for line in lines:
            parts = line.split()
            if len(parts) > 9 and parts[3] == LISTENING and parts[1].endswith(f":{port:04X}"):
                sockets.add(f"socket:[{parts[9]}]")
    return sockets


def port_user(port):
    """(pid, name) des Programms auf dem Port. None = frei oder fremder Benutzer."""
    sockets = _listeners(port)
    if not sockets:
        return None
    for entry in os.listdir("/proc"):
        if not entry.isdigit():
            continue
        try:
            for fd in os.listdir(f"/proc/{entry}/fd"):
                try:
                    target = os.readlink(f"/proc/{entry}/fd/{fd}")
                except OSError:
                    continue
                if target in sockets:
                    with open(f"/proc/{entry}/comm") as fh:
                        return int(entry), fh.read().strip()
        except OSError:
            continue
    return None


def free_port(pid, port):
    """Beendet das Programm freundlich (nur SIGTERM) und wartet auf den Port."""
    user = port_user(port)
    if user and user[0] == pid:
        try:
            os.kill(pid, signal.SIGTERM)
        except OSError as exc:
            log.warning("Programm %s auf Port %s: %s", pid, port, exc)
            return False
    deadline = time.monotonic() + PORT_TIMEOUT
    while _listeners(port):
        if time.monotonic() > deadline:
            return False
        time.sleep(0.2)
    return True


def run(todo, cancelled=lambda: False):
    """Fuehrt den Plan aus. True = der Fehler ist weg. Encoder und 10 Bit stellt die Oberflaeche um."""
    log.info("Reparatur: %s", json.dumps(todo, ensure_ascii=False))
    if todo["kind"] in ("rebuild", "reinstall"):
        return run_in_terminal(todo["command"], cancelled) and not missing_libraries()
    if todo["kind"] == "port":
        return free_port(todo["pid"], todo["port"])
    return True
