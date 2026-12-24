#!/usr/bin/env python3
"""
ui/server_fix.py — „Beheben“ beim WiVRn-Server
==============================================
Zeile unter dem Server-Schalter (Grund, „Beheben“, „Log öffnen“), die
Nachfrage dazu und der Thread, der repariert. Logik: core/server_repair.py.
"""
from PySide6.QtCore import Qt, QThread, Signal
from PySide6.QtWidgets import (QDialog, QHBoxLayout, QLabel, QLineEdit, QProgressBar,
                               QPushButton, QVBoxLayout, QWidget)

import server_repair
from translations import tr

_PRIMARY = ("QPushButton { background-color:#5e81ac; color:#eceff4; border:none; font-weight:bold;"
            " border-radius:4px; padding:6px 14px; } QPushButton:hover { background-color:#81a1c1; }"
            " QPushButton:disabled { background-color:#434c5e; color:#7b88a1; }")
_PLAIN = ("QPushButton { background-color:#434c5e; color:#eceff4; border:none; font-weight:bold;"
          " border-radius:4px; padding:6px 14px; } QPushButton:hover { background-color:#4c566a; }")


class ServerRepairWorker(QThread):
    finished_signal = Signal(bool)

    def __init__(self, todo):
        super().__init__()
        self.todo = todo
        self._cancelled = False

    def cancel(self):
        self._cancelled = True

    def run(self):
        self.finished_signal.emit(server_repair.run(self.todo, lambda: self._cancelled))


class ServerFixBox(QWidget):
    def __init__(self, parent=None):
        super().__init__(parent)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 4, 0, 0)
        self.lbl_text = QLabel()
        self.lbl_text.setWordWrap(True)
        self.lbl_text.setTextInteractionFlags(Qt.TextSelectableByMouse)
        layout.addWidget(self.lbl_text)
        self.buttons = QWidget()
        row = QHBoxLayout(self.buttons)
        row.setContentsMargins(0, 0, 0, 0)
        self.btn_fix = QPushButton()
        self.btn_fix.setStyleSheet(_PRIMARY)
        self.btn_log = QPushButton()
        self.btn_log.setStyleSheet(_PLAIN)
        for button in (self.btn_fix, self.btn_log):
            button.setCursor(Qt.PointingHandCursor)
            row.addWidget(button)
        row.addStretch()
        layout.addWidget(self.buttons)
        self.retranslate()
        self.hide()

    def retranslate(self):
        self.btn_fix.setText("🔧  " + tr("fix_btn"))
        self.btn_log.setText(tr("fix_log_btn"))

    def show_problem(self, text, fixable):
        self.lbl_text.setStyleSheet("color:#d08770;")
        self.lbl_text.setText(text)
        self.btn_fix.setVisible(fixable)
        self.buttons.show()
        self.show()

    def show_done(self, text):
        self.lbl_text.setStyleSheet("color:#a3be8c;")
        self.lbl_text.setText("✔  " + text)
        self.buttons.hide()
        self.show()


class ServerFixDialog(QDialog):
    start_requested = Signal()

    def __init__(self, todo, parent=None):
        super().__init__(parent)
        self.command = todo.get("command", "")
        self.setMinimumWidth(520)

        def text(part):
            return tr(f"fix_{todo['kind']}_{part}").replace("{name}", todo.get("name", ""))

        self.setWindowTitle(text("title"))
        layout = QVBoxLayout(self)
        layout.setSpacing(12)
        self.info = text("text")
        self.lbl_info = QLabel(self.info)
        self.lbl_info.setWordWrap(True)
        layout.addWidget(self.lbl_info)

        self.edit_command = QLineEdit(self.command)
        self.edit_command.setReadOnly(True)
        self.edit_command.setStyleSheet("color:#a3be8c; font-family:monospace; padding:6px;")
        self.edit_command.setVisible(bool(self.command))
        self.edit_command.setCursorPosition(0)
        layout.addWidget(self.edit_command)

        self.progress = QProgressBar()
        self.progress.setRange(0, 0)
        self.progress.setTextVisible(False)
        self.progress.setFixedHeight(6)
        layout.addWidget(self.progress)

        self.lbl_failed = QLabel()
        self.lbl_failed.setWordWrap(True)
        self.lbl_failed.setStyleSheet("color:#ebcb8b;")
        layout.addWidget(self.lbl_failed)

        row = QHBoxLayout()
        self.btn_close = QPushButton(tr("cancel"))
        self.btn_close.clicked.connect(self.close)
        self.btn_start = QPushButton(text("btn"))
        self.btn_start.setStyleSheet(_PRIMARY)
        self.btn_start.setDefault(True)
        self.btn_start.clicked.connect(self.start_requested)
        row.addWidget(self.btn_close)
        row.addStretch()
        row.addWidget(self.btn_start)
        layout.addLayout(row)
        self.set_busy(False)

    def set_busy(self, busy, failed=""):
        running = busy and bool(self.command)
        self.lbl_info.setText(tr("fix_terminal") + "\n\n" + tr("fix_close") if running else self.info)
        self.edit_command.setVisible(bool(self.command) and not busy)
        self.progress.setVisible(busy)
        self.btn_start.setVisible(not busy)
        self.btn_close.setText(tr("close") if busy else tr("cancel"))
        self.lbl_failed.setText(failed)
        self.lbl_failed.setVisible(bool(failed))
        self.adjustSize()
