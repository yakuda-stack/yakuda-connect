#!/usr/bin/env python3
"""
ui/install_help.py — „Neu bei Linux?“ als uebersichtliche Tabelle
=================================================================
Der Hilfetext steht in locales/*.json als Aufzaehlung:

    • <b>Passwort:</b> Beim Tippen siehst du keine Zeichen ...<br>• ...

Daraus wird eine zweispaltige Tabelle: links fett, WAS im Terminal passiert,
rechts, WAS man tut. Die Sprachdateien bleiben unveraendert. Punkte ohne
fetten Anfang (der letzte Hinweis) bekommen eine eigene, ganze Zeile.

Kein Qt — mit einfachen Tests pruefbar.
"""
import re

_LABEL_RE = re.compile(r"^(<b>.*?)(?::\s*</b>|</b>\s*:)\s*(.*)$", re.DOTALL)

ROW_BG = ("#1e222a", "#23272f")
LABEL_COLOR = "#88c0d0"
TEXT_COLOR = "#d8dee9"


def split_items(text):
    """Aufzaehlung -> Liste der Punkte (ohne „•“)."""
    items = []
    for part in re.split(r"<br\s*/?>", text or ""):
        part = part.strip()
        if part.startswith("•"):
            part = part[1:].strip()
        if part:
            items.append(part)
    return items


def split_label(item):
    """(fetter Anfang, Rest) — oder ("", item), wenn es keinen gibt."""
    m = _LABEL_RE.match(item)
    if not m:
        return "", item
    label = m.group(1).strip()
    if not label.endswith("</b>"):
        label += "</b>"
    return label, m.group(2).strip()


def help_html(text):
    """Tabelle als Rich-Text fuer ein QLabel."""
    rows = []
    for i, item in enumerate(split_items(text)):
        bg = ROW_BG[i % 2]
        label, rest = split_label(item)
        if label:
            rows.append(
                f"<tr style='background-color:{bg};'>"
                f"<td width='38%' style='color:{LABEL_COLOR};'>{label}</td>"
                f"<td style='color:{TEXT_COLOR};'>{rest}</td></tr>")
        else:
            rows.append(
                f"<tr style='background-color:{bg};'>"
                f"<td colspan='2' style='color:{TEXT_COLOR};'>💡 {rest}</td></tr>")
    return ("<table width='100%' cellspacing='0' cellpadding='7'>"
            + "".join(rows) + "</table>")
