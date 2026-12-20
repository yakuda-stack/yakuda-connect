#!/usr/bin/env python3
"""
wifi_powersave.py — WLAN-Energiesparen fuer das VR-Streaming ausschalten
========================================================================
Haengt der PC per WLAN am Router, schickt WiVRn jedes Bild ueber eine
WLAN-Karte, die sich zwischen den Paketen schlafen legt. Das spart etwas
Strom, macht aber genau die kurzen Aussetzer, die im Headset als Ruckler
und nachziehendes Bild ankommen — auch bei sehr niedriger Bitrate.

Ausgeschaltet wird ueber NetworkManager:

  * Dauerhaft — legt /etc/NetworkManager/conf.d/99-yakuda-connect-wifi-powersave.conf
                an (wifi.powersave = 2, also "aus") und schaltet das
                Energiesparen sofort mit iw ab. Kein Neustart von
                NetworkManager, die Verbindung bleibt stehen.
  * Wieder an — loescht die Datei und schaltet das Energiesparen mit iw
                wieder ein.

Beides ueber EIN pkexec, wie netbuffers.py.

Bewusste Entscheidungen:
  * Nur mit NetworkManager. Bei iwd oder systemd-networkd stimmt der Weg
    nicht, dort wird nichts angeboten.
  * Nur wenn die Standardroute ueber eine WLAN-Karte laeuft. Wer per Kabel
    am Router haengt, hat das Problem nicht.
  * Eigene Datei unter conf.d statt NetworkManager.conf anfassen: laesst
    sich rueckstandslos loeschen.
  * status-Funktionen brauchen keine Rechte.
"""
import os
import re

import proc
from logging_setup import get_logger

log = get_logger("wifi_powersave")

CONF_FILE = "/etc/NetworkManager/conf.d/99-yakuda-connect-wifi-powersave.conf"

FILE_CONTENT = (
    "# Angelegt von yakuda-connect.\n"
    "# WLAN-Energiesparen aus, gegen Ruckler beim VR-Streaming.\n"
    "# Entfernen mit:  sudo rm " + CONF_FILE + "\n"
    "[connection]\n"
    "wifi.powersave = 2\n"
)


def wireless_interfaces():
    """Namen aller WLAN-Karten (z. B. ['wlan0'])."""
    try:
        return sorted(n for n in os.listdir("/sys/class/net")
                      if os.path.isdir(f"/sys/class/net/{n}/wireless"))
    except Exception as exc:
        log.debug("wireless_interfaces: %s", exc)
        return []


def default_interface():
    """Netzwerkkarte der Standardroute, oder ''."""
    out = proc.output_of(["ip", "route", "show", "default"])
    m = re.search(r"\bdev\s+(\S+)", out or "")
    return m.group(1) if m else ""


def connected_via_wifi():
    """True, wenn der PC ueber eine WLAN-Karte im Netz haengt."""
    dev = default_interface()
    return bool(dev) and dev in wireless_interfaces()


def networkmanager_active():
    return proc.output_of(["systemctl", "is-active", "NetworkManager"]).strip() == "active"


def powersave_on(dev=None):
    """True/False/None (None = unbekannt, z. B. iw fehlt)."""
    dev = dev or default_interface()
    if not dev or not proc.which("iw"):
        return None
    out = proc.output_of(["iw", "dev", dev, "get", "power_save"]).lower()
    if "power save: on" in out:
        return True
    if "power save: off" in out:
        return False
    return None


def is_persistent():
    """Existiert die conf.d-Datei?"""
    return os.path.isfile(CONF_FILE)


def available():
    """Kann der Schalter hier ueberhaupt etwas tun?"""
    return bool(wireless_interfaces()) and networkmanager_active()


def needed():
    """Fuer das Performance-Setup: per WLAN verbunden, NetworkManager
    laeuft, noch nicht dauerhaft aus und das Energiesparen ist an (oder
    nicht pruefbar)."""
    if not (connected_via_wifi() and networkmanager_active()):
        return False
    if is_persistent():
        return False
    return powersave_on() is not False


def _iw_lines(state):
    return "".join(f"iw dev {dev} set power_save {state} || true\n"
                   for dev in wireless_interfaces())


def _script(off):
    if off:
        return (
            "set -e\n"
            "mkdir -p /etc/NetworkManager/conf.d\n"
            f"cat > {CONF_FILE} <<'YKEOF'\n"
            f"{FILE_CONTENT}"
            "YKEOF\n"
            f"chmod 0644 {CONF_FILE}\n"
            + _iw_lines("off")
        )
    return f"rm -f {CONF_FILE}\n" + _iw_lines("on")


def apply(off):
    """Energiesparen dauerhaft aus (off=True) oder wieder an.
    Rueckgabe: (ok, fehlertext)."""
    res = proc.run(["pkexec", "sh", "-c", _script(off)],
                   timeout=proc.LONG_TIMEOUT)
    if res.returncode == 0:
        log.info("WLAN-Energiesparen %s", "aus (dauerhaft)" if off else "wieder an")
        return True, ""
    err = (res.stderr or res.stdout or "").strip()
    if res.returncode == 126 and not err:
        err = "pkexec: cancelled"
    if res.returncode == 127 and not err:
        err = "pkexec: not found"
    log.warning("WLAN-Energiesparen fehlgeschlagen (rc=%s): %s", res.returncode, err)
    return False, err or f"exit {res.returncode}"


def manual_commands(off):
    """Die Befehle zum Selbstausfuehren, falls pkexec fehlt oder scheitert."""
    devs = wireless_interfaces() or ["wlan0"]
    if off:
        return [
            f"sudo tee {CONF_FILE} > /dev/null <<'EOF'",
            FILE_CONTENT.rstrip("\n"),
            "EOF",
        ] + [f"sudo iw dev {d} set power_save off" for d in devs]
    return [f"sudo rm -f {CONF_FILE}"] + [f"sudo iw dev {d} set power_save on" for d in devs]
