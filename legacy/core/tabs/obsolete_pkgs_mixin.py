#!/usr/bin/env python3
"""
core/tabs/obsolete_pkgs_mixin.py — Hinweis auf veraltete Pakete beim Start
==========================================================================
Ist noch ein Paket aus "obsolete_pkgs" (tools.json) installiert, fragt die
App einmal nach dem Start:

    Löschen und neu installieren | Nur löschen | Abbrechen

Abbrechen wird in config.json gemerkt, die Frage kommt dann nicht wieder.
Die Erkennung steht in core/obsolete_pkgs.py. MIXIN — self ist VRApp.
"""
from PySide6.QtCore import QThread, QTimer, Signal as QtSignal
from PySide6.QtWidgets import QMessageBox

import appimage_installer as appimg
import obsolete_pkgs
import paths
import programs
from install_worker import InstallWorker, RemoveWorker
from jsonio import read_json, update_json
from logging_setup import get_logger
from translations import tr

log = get_logger("obsolete_pkgs")

DECLINED_KEY = "obsolete_pkgs_declined"
RETRY_MS = 2000


def load_declined():
    data = read_json(paths.config_file("config.json"), default={})
    declined = data.get(DECLINED_KEY) if isinstance(data, dict) else None
    return declined if isinstance(declined, list) else []


class _ObsoleteCheckWorker(QThread):
    """pacman-Abfrage im Hintergrund, damit der Start nicht darauf wartet."""
    found = QtSignal(object)

    def __init__(self, tools, declined):
        super().__init__()
        self.tools = tools
        self.declined = declined

    def run(self):
        try:
            self.found.emit(obsolete_pkgs.find(self.tools, self.declined))
        except Exception as exc:
            log.debug("Pruefung auf veraltete Pakete fehlgeschlagen — %s", exc)


class ObsoletePkgsMixin:

    def check_obsolete_packages(self):
        """Kurz nach dem Start aufgerufen."""
        self._obsolete_check_worker = _ObsoleteCheckWorker(
            programs.all_tools(), load_declined())
        self._obsolete_check_worker.found.connect(self._offer_obsolete_packages)
        self._obsolete_check_worker.start()

    def _offer_obsolete_packages(self, entries):
        """Nacheinander nachfragen — erst, wenn kein anderes Fenster offen ist,
        die Ersteinrichtung fertig ist und nichts installiert wird."""
        if not entries or self._exit_cleanup_done:
            return
        if (not self.first_run_ready() or getattr(self, "_first_run_busy", False)
                or self._running(getattr(self, "tool_worker", None))):
            QTimer.singleShot(RETRY_MS, lambda: self._offer_obsolete_packages(entries))
            return
        tool, old = entries[0]
        self._obsolete_rest = entries[1:]
        action = self._ask_obsolete_package(tool, old)
        if action == "cancel":
            if not update_json(paths.config_file("config.json"),
                               {DECLINED_KEY: load_declined() + [old]}):
                log.warning("Ablehnung fuer %s konnte nicht gespeichert werden.", old)
            self._offer_obsolete_packages(self._obsolete_rest)
            return
        self._remove_obsolete_package(tool, old, reinstall=(action == "replace"))

    @staticmethod
    def _obsolete_install_helper():
        helpers = appimg.available_aur_helpers()
        if helpers:
            return helpers[0]
        return "shelly" if appimg.shelly_available() else ""

    def _ask_obsolete_package(self, tool, old):
        """'replace' | 'remove' | 'cancel'"""
        box = QMessageBox(self)
        box.setIcon(QMessageBox.Warning)
        box.setWindowTitle(tr("obsolete_pkg_title"))
        box.setText(tr("obsolete_pkg_text").format(
            name=tool.get("name", ""), old=old, new=tool.get("pkg", "")))
        btn_replace = None
        if self._obsolete_install_helper():
            btn_replace = box.addButton(tr("obsolete_pkg_replace_btn"), QMessageBox.AcceptRole)
            box.setDefaultButton(btn_replace)
        btn_remove = box.addButton(tr("obsolete_pkg_remove_btn"), QMessageBox.DestructiveRole)
        btn_cancel = box.addButton(tr("cancel"), QMessageBox.RejectRole)
        box.setEscapeButton(btn_cancel)
        box.exec()
        clicked = box.clickedButton()
        if btn_replace is not None and clicked is btn_replace:
            return "replace"
        return "remove" if clicked is btn_remove else "cancel"

    def _remove_obsolete_package(self, tool, old, reinstall):
        # "shelly" entfernt direkt per 'sudo pacman -Rns' — passt auch, wenn
        # gar kein AUR-Helfer installiert ist.
        self.tool_worker = RemoveWorker([old], helper=self._obsolete_install_helper() or "shelly")
        self.tool_worker.finished_signal.connect(
            lambda _ok: self._on_obsolete_removed(tool, old, reinstall))
        self.tool_worker.start()

    def _on_obsolete_removed(self, tool, old, reinstall):
        # Der Thread meldet sich kurz VOR seinem Ende. Erst auslaufen lassen,
        # bevor self.tool_worker neu belegt wird.
        self.tool_worker.wait()
        # Der Rueckgabewert des Terminals ist je nach Programm unzuverlaessig,
        # deshalb zaehlt, was pacman jetzt sagt.
        if obsolete_pkgs.installed_exact([old]):
            self._finish_obsolete_package(
                tool, tr("obsolete_pkg_remove_failed").format(old=old), ok=False)
            return
        if not reinstall:
            self._finish_obsolete_package(tool, tr("obsolete_pkg_removed").format(old=old))
            return
        self.tool_worker = InstallWorker([tool["pkg"]], helper=self._obsolete_install_helper())
        self.tool_worker.finished_signal.connect(
            lambda _ok: self._on_obsolete_replaced(tool, old))
        self.tool_worker.start()

    def _on_obsolete_replaced(self, tool, old):
        self.tool_worker.wait()
        new = tool["pkg"]
        ok = bool(obsolete_pkgs.installed_exact([new]))
        key = "obsolete_pkg_replaced" if ok else "obsolete_pkg_install_failed"
        self._finish_obsolete_package(
            tool, tr(key).format(name=tool.get("name", ""), old=old, new=new), ok=ok)

    def _finish_obsolete_package(self, tool, text, ok=True):
        """Karte im Tools-Tab auffrischen, Ergebnis melden, naechstes Paket."""
        self._ensure_tools_ui()
        self.check_tools_status()
        self._refresh_single_tool(tool["key"])
        (QMessageBox.information if ok else QMessageBox.warning)(
            self, tr("obsolete_pkg_title"), text)
        self._offer_obsolete_packages(self._obsolete_rest)
