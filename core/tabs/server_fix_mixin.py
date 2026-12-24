"""Bekannte Fehler des WiVRn-Servers im Dashboard zeigen und beheben (core/server_repair.py)."""
import subprocess

from PySide6.QtCore import QTimer
from PySide6.QtWidgets import QMessageBox

import server_repair
import wivrn_server
from logging_setup import get_logger
from translations import tr
from ui.server_fix import ServerFixDialog, ServerRepairWorker

log = get_logger("repair")

START_CHECK_MS = 1500
RUNNING_CHECK_MS = 5000


class ServerFixMixin:
    def _setup_server_fix(self):
        self._fix_plan = None
        self._fix_dialog = None
        self._fix_done = ""
        self._fix_running_error = False
        self._server_repair_worker = None
        self.ui.server_fix.btn_fix.clicked.connect(self.open_server_fix)
        self.ui.server_fix.btn_log.clicked.connect(self.open_server_log)
        self._fix_timer = QTimer(self)
        self._fix_timer.setInterval(RUNNING_CHECK_MS)
        self._fix_timer.timeout.connect(self._check_running_error)

    def open_server_log(self):
        try:
            subprocess.Popen(["xdg-open", self._server_log_path], start_new_session=True,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        except OSError as exc:
            log.warning("Server-Log konnte nicht geoeffnet werden: %s", exc)

    def _server_fix_started(self):
        process = self.server_process
        self.ui.server_fix.hide()
        self._fix_plan = None
        self._fix_running_error = False
        self._fix_timer.start()
        QTimer.singleShot(START_CHECK_MS, lambda: self._check_early_exit(process))

    def _server_fix_stopped(self):
        self._fix_timer.stop()
        self.ui.server_fix.hide()

    def _check_early_exit(self, process):
        if process is None or process is not self.server_process or self._server_stopping:
            return
        code = process.poll()
        if code is None or code == 0:
            if self._fix_done:
                self.ui.server_fix.show_done(self._fix_done)
                self._fix_done = ""
            return
        if wivrn_server.is_running():
            return
        log.warning("[Server] hat sich direkt nach dem Start beendet (Code %s).", code)
        self._fix_done = ""
        self._fix_timer.stop()
        self.autostart_timer.stop()
        self.server_process = None
        self._server_running = False
        self._set_toggle_silently(False)
        self.update_server_status_ui()
        self.refresh_headset_list()
        found = server_repair.find(server_repair.read_log(self._server_log_path))
        text = found["text"] if found else tr("fix_crashed").replace("{path}", self._server_log_path)
        self._show_server_problem(found, text)

    def _check_running_error(self):
        if self.server_process is None or self._server_stopping:
            return
        if self.is_headset_connected():
            if self._fix_running_error:
                self._fix_running_error = False
                self.ui.server_fix.hide()
            return
        if self._fix_running_error:
            return
        found = server_repair.find(server_repair.read_log(self._server_log_path), running=True)
        if found:
            self._fix_running_error = True
            self._show_server_problem(found, found["text"])

    def _show_server_problem(self, found, text):
        self._fix_plan = server_repair.plan(found["fix"]) if found else None
        self.ui.server_fix.show_problem(text, self._fix_plan is not None)

    def open_server_fix(self):
        if self._fix_dialog is not None:
            self._fix_dialog.show()
            self._fix_dialog.raise_()
            return
        if self._fix_plan is None:
            return
        self._fix_dialog = ServerFixDialog(self._fix_plan, self)
        self._fix_dialog.start_requested.connect(self._start_server_repair)
        self._fix_dialog.finished.connect(self._server_fix_dialog_closed)
        self._fix_dialog.show()

    def _server_fix_dialog_closed(self, *_args):
        worker = self._server_repair_worker
        if worker is None or not worker.isRunning():
            self._fix_dialog = None

    def _start_server_repair(self):
        self._fix_dialog.set_busy(True)
        self._server_repair_worker = ServerRepairWorker(self._fix_plan)
        self._server_repair_worker.finished_signal.connect(self._server_repair_finished)
        self._server_repair_worker.start()

    def _server_repair_finished(self, fixed):
        dialog, self._fix_dialog = self._fix_dialog, None
        kind = self._fix_plan["kind"]
        if not fixed:
            if dialog is not None and dialog.isVisible():
                self._fix_dialog = dialog
                dialog.set_busy(False, tr("fix_failed"))
            else:
                QMessageBox.warning(self, tr("fix_btn"), tr("fix_failed"))
            return
        if dialog is not None:
            dialog.close()
            self._fix_dialog = None
        if kind == "encoder":
            self.streaming_settings.combo_encoder.setCurrentIndex(0)
            self.streaming_settings.trigger_auto_save()
        elif kind == "bits":
            self.streaming_settings.combo_bit_depth.setCurrentIndex(0)
            self.streaming_settings._on_connection_changed()
        self._fix_done = tr(f"fix_{kind}_done")
        if self._server_running:
            self._restart_after_stop = True
            self._set_toggle_silently(False)
            self.stop_wivrn_server()
        else:
            self._restart_server_now()
