#!/usr/bin/env python3
"""
core/obsolete_pkgs.py — veraltete AUR-Pakete erkennen
=====================================================
Wechselt ein Tool sein AUR-Paket, weil das alte nicht mehr funktioniert
(intiface-central -> intiface-central-bin), steht der alte Name in tools.json
unter "obsolete_pkgs". Hier wird geprueft, ob er noch installiert ist.

Kein Qt — Dialog und Ablauf stehen in core/tabs/obsolete_pkgs_mixin.py.
"""
import shutil
import subprocess

import proc


def installed_exact(names):
    """Welche dieser Pakete sind unter genau diesem Namen installiert?

    'pacman -Q' findet auch Pakete, die den Namen nur per "provides"
    mitbringen: 'pacman -Qq intiface-central' antwortet bei installierter
    bin-Variante mit 'intiface-central-bin'. Deshalb zaehlt der ausgegebene
    Name und nicht der Exitcode.
    """
    names = [n for n in names if n]
    if not names or not shutil.which("pacman"):
        return set()
    res = proc.run(["pacman", "-Qq", *names], stdout=subprocess.PIPE,
                   stderr=subprocess.DEVNULL, text=True, timeout=proc.DEFAULT_TIMEOUT)
    return set((res.stdout or "").split()) & set(names)


def find(tools, declined=()):
    """[(tool, altes Paket)] fuer alle noch installierten veralteten Pakete."""
    pairs = [(tool, old) for tool in tools
             for old in tool.get("obsolete_pkgs") or [] if old not in declined]
    installed = installed_exact([old for _tool, old in pairs])
    return [(tool, old) for tool, old in pairs if old in installed]
