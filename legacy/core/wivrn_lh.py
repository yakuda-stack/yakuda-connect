#!/usr/bin/env python3
"""
core/wivrn_lh.py — SteamVR-Lighthouse-Geraete in WiVRns config.json
====================================================================
Gleiches Verhalten wie die Rust-Version (src/logic/config/wivrn_config.rs):

  use-steamvr-lh        true = Lighthouse-Controller/-Tracker ueber SteamVR
  lh-max-extrapolation  Millisekunden, die WiVRn die Pose vorausberechnen darf.
                        Schluessel fehlt = keine Begrenzung (WiVRn-Standard),
                        deshalb ist "Begrenzen" AN, sobald ein Zahlenwert drin steht.
  lh-stick-deadzone     Totzone der Sticks an Lighthouse-Controllern (z. B. Index),
                        0.0 - 0.9 in Schritten von 0.05 wie im WiVRn-Dashboard
                        (dashboard/qml/SettingsPage.qml). Standard 0.

Gelesen und geschrieben wird direkt WiVRns config.json — gezielt geaendert,
nie neu aufgebaut (siehe config_manager.sync_with_wivrn). Kein Qt.
"""
import vr_environment as venv
from jsonio import read_json, write_json_atomic

STEAMVR_LH_KEY = "use-steamvr-lh"
LH_EXTRAPOLATION_KEY = "lh-max-extrapolation"
LH_EXTRAPOLATION_DEFAULT = 50
LH_EXTRAPOLATION_MIN = 0
LH_EXTRAPOLATION_MAX = 100
LH_STICK_DEADZONE_KEY = "lh-stick-deadzone"
LH_STICK_DEADZONE_MAX = 0.9
LH_STICK_DEADZONE_STEP = 0.05


def _path(path=None):
    return path or venv.wivrn_config_file()


def _read(path=None):
    data = read_json(_path(path), default={})
    return data if isinstance(data, dict) else {}


def _is_number(value):
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def steamvr_lh(path=None):
    return _read(path).get(STEAMVR_LH_KEY) is True


def set_steamvr_lh(on, path=None):
    data = _read(path)
    data[STEAMVR_LH_KEY] = bool(on)
    return write_json_atomic(_path(path), data)


def lh_clamp(path=None):
    return _is_number(_read(path).get(LH_EXTRAPOLATION_KEY))


def lh_extrapolation(path=None):
    value = _read(path).get(LH_EXTRAPOLATION_KEY)
    return int(value) if _is_number(value) else LH_EXTRAPOLATION_DEFAULT


def set_lh_extrapolation(ms, path=None):
    ms = max(LH_EXTRAPOLATION_MIN, min(LH_EXTRAPOLATION_MAX, int(ms)))
    data = _read(path)
    data[LH_EXTRAPOLATION_KEY] = ms
    return write_json_atomic(_path(path), data)


def reset_lh_extrapolation(path=None):
    return set_lh_extrapolation(LH_EXTRAPOLATION_DEFAULT, path)


def set_lh_clamp(on, path=None):
    data = _read(path)
    if not on:
        data.pop(LH_EXTRAPOLATION_KEY, None)
    elif not _is_number(data.get(LH_EXTRAPOLATION_KEY)):
        data[LH_EXTRAPOLATION_KEY] = LH_EXTRAPOLATION_DEFAULT
    return write_json_atomic(_path(path), data)


def lh_stick_deadzone(path=None):
    value = _read(path).get(LH_STICK_DEADZONE_KEY)
    return float(value) if _is_number(value) else 0.0


def set_lh_stick_deadzone(value, path=None):
    value = max(0.0, min(LH_STICK_DEADZONE_MAX, float(value)))
    value = round(round(value / LH_STICK_DEADZONE_STEP) * LH_STICK_DEADZONE_STEP, 2)
    data = _read(path)
    data[LH_STICK_DEADZONE_KEY] = value
    return write_json_atomic(_path(path), data)
