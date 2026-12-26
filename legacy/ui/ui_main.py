#!/usr/bin/env python3
import os
import sys
from PySide6.QtWidgets import (QWidget, QHBoxLayout, QVBoxLayout, QListWidget,
                               QStackedWidget, QLabel, QPushButton, QCheckBox,
                               QComboBox, QLineEdit, QGroupBox, QFormLayout,
                               QTextEdit, QFrame, QGridLayout,
                               QTabWidget, QToolButton, QPlainTextEdit,
                               QScrollArea, QSizePolicy, QApplication, QTabBar,
                               QSlider)
from PySide6.QtCore import Qt, QPropertyAnimation, Property, QRectF, QSize
from PySide6.QtGui import QPainter, QColor



class ToggleSwitch(QCheckBox):
    """Schiebeschalter (links = aus, rechts = an) im Stil eines iOS-Toggles.

    Verhält sich wie eine QCheckBox (isChecked/setChecked/toggled), zeichnet
    sich aber als animierter Schiebeschalter. sync_offset() setzt die
    Knopfposition ohne Animation passend zum aktuellen Zustand — praktisch,
    wenn der Zustand programmatisch gesetzt wird (z. B. beim Server-Check).
    """

    def __init__(self, parent=None):
        super().__init__(parent)
        self.setCursor(Qt.PointingHandCursor)
        self.setFixedSize(52, 28)
        self._offset = 3.0
        self._anim = QPropertyAnimation(self, b"offset", self)
        self._anim.setDuration(150)
        self.toggled.connect(self._on_toggled)

    def _knob_end(self):
        return self.width() - self.height() + 3

    def hitButton(self, pos):
        # Standardmäßig ist eine QCheckBox nur im kleinen Indikator-Bereich
        # klickbar. Wir machen die GESAMTE Fläche des Schalters klickbar.
        return self.rect().contains(pos)

    def _on_toggled(self, checked):
        self._anim.stop()
        self._anim.setStartValue(self._offset)
        self._anim.setEndValue(self._knob_end() if checked else 3.0)
        self._anim.start()

    def sync_offset(self):
        """Knopf ohne Animation an den aktuellen Zustand angleichen."""
        self._anim.stop()
        self._offset = self._knob_end() if self.isChecked() else 3.0
        self.update()

    def get_offset(self):
        return self._offset

    def set_offset(self, value):
        self._offset = value
        self.update()

    offset = Property(float, get_offset, set_offset)

    def paintEvent(self, _event):
        p = QPainter(self)
        p.setRenderHint(QPainter.Antialiasing)
        p.setPen(Qt.NoPen)
        radius = self.height() / 2
        track = QColor("#81a1c1") if self.isChecked() else QColor("#4c566a")
        p.setBrush(track)
        p.drawRoundedRect(0, 0, self.width(), self.height(), radius, radius)
        d = self.height() - 6
        p.setBrush(QColor("#eceff4"))
        p.drawEllipse(QRectF(self._offset, 3, d, d))
        p.end()

# Programme aus zentraler Datei laden
sys.path.append(os.path.abspath(os.path.join(os.path.dirname(__file__), '..', 'core')))
import programs
from programs import tool_text
from translations import tr, tr_amp, get_language

from logging_setup import get_logger

log = get_logger("ui_main")


class ButtonWithInfo(QPushButton):
    """Ein Knopf mit einem (ⓘ) fest am linken Rand — als Prefix vor dem Text.

    Warum nicht einfach "ⓘ " in die Beschriftung schreiben: dann waere das
    Symbol nur noch Farbe. Ein Klick darauf traefe den Knopf selbst und wuerde
    die Aktion ausloesen — beim Firewall-Knopf also eine Passwortabfrage und
    eine Aenderung an der Firewall, obwohl der Nutzer nur nachlesen wollte.
    Genau das darf ein Info-Symbol nicht tun.

    Deshalb bleibt es ein eigenes, anklickbares Widget; es wird nur INNERHALB
    des Knopfes platziert. Als Kind-Widget verschluckt es seine eigenen Klicks,
    der Knopf darunter loest also nicht mit aus.

    Damit die Beschriftung nicht unter dem Symbol liegt, braucht der Knopf
    links Innenabstand — dafuer sorgt PADDING_LEFT, das der Aufrufer in sein
    Stylesheet uebernimmt.
    """

    PADDING_LEFT = 30    # Platz fuer das Symbol, in Pixeln
    _ICON_MARGIN = 9     # Abstand des Symbols vom linken Rand

    def __init__(self, text="", parent=None):
        super().__init__(text, parent)
        self._info = None

    def attach_info(self, info):
        """Das (ⓘ) uebernehmen und links im Knopf platzieren."""
        self._info = info
        info.setParent(self)
        info.setFixedSize(18, 18)
        info.raise_()
        self._place_info()
        info.show()

    def resizeEvent(self, event):
        super().resizeEvent(event)
        self._place_info()

    def _place_info(self):
        if self._info is None:
            return
        # Senkrecht mittig, waagerecht am linken Rand.
        y = max(0, (self.height() - self._info.height()) // 2)
        self._info.move(self._ICON_MARGIN, y)


class Ui_MainWindow:
    # WiVRn im Meta Horizon Store — die kabellose Alternative zur
    # APK-Installation per adb (Quest 2/3/3S/Pro).
    META_STORE_URL = "https://www.meta.com/experiences/wivrn/7959676140827574/"

    def open_meta_store(self):
        from PySide6.QtCore import QUrl
        from PySide6.QtGui import QDesktopServices
        QDesktopServices.openUrl(QUrl(self.META_STORE_URL))

    def setupUi(self, main_window):
        main_window.setWindowTitle("yakuda-connect")

        # Fenster-Icon setzen (ersetzt das "W" in der Titelleiste)
        import os
        from PySide6.QtGui import QIcon
        icon_path = os.path.join(os.path.dirname(__file__), "..", "assets", "yakuda_icon.svg")
        if os.path.exists(icon_path):
            main_window.setWindowIcon(QIcon(icon_path))
        main_window.resize(1050, 850)
        main_window.setMinimumSize(800, 600)

        # --- ZENTRALES STYLESHEET FÜR EIN MODERNES DESIGN ---
        #
        # WICHTIG: Das Stylesheet haengt an der QApplication, nicht am Fenster.
        #
        # Warum: Es setzt fuer alle Widgets eine helle Schriftfarbe (#d8dee9),
        # weil die App durchgehend dunkel ist. Dialoge (QMessageBox &Co.) sind
        # eigene Fenster; ihre HINTERGRUNDfarbe kam bisher vom System-Theme.
        # Wer eine helle Desktop-Umgebung nutzt (z. B. KDE Breeze Light), sah
        # deshalb hellgraue Schrift auf hellem Grund — lesbar erst nach dem
        # Markieren des Textes (gemeldet auf GitHub). Deshalb werden unten
        # Dialoge, Menues, Tooltips und Listen-Popups AUSDRUECKLICH mit
        # Hintergrund UND Schriftfarbe belegt, statt sich auf das Systemtheme
        # zu verlassen. Am QApplication-Objekt greift das auch fuer Dialoge
        # ohne Eltern-Fenster.
        _stylesheet = """
            QMainWindow {
                background-color: #181a1f;
            }
            QWidget {
                color: #d8dee9;
                font-family: "Segoe UI", "Noto Sans", sans-serif;
            }

            /* Moderne Card-Optik für die GroupBoxen statt harter Rahmen */
            QGroupBox {
                background-color: #21252b;
                border: none;
                border-radius: 10px;
                margin-top: 35px;
                padding-top: 15px;
            }
            /* Bereiche mit Klapp-Kopfzeile (ui/collapsible.py) statt Titel:
               kein Platz fuer einen Titel ueber der Karte noetig */
            QGroupBox#headerlessGroup {
                margin-top: 12px;
                padding-top: 6px;
            }
            QGroupBox::title {
                subcontrol-origin: margin;
                subcontrol-position: top left;
                left: 0px;
                top: 0px;
                color: #81a1c1;
                font-size: 14px;
                font-weight: bold;
                padding: 5px 10px;
                background-color: transparent;
            }

            /* Buttons modernisieren */
            QPushButton {
                background-color: #3b4252;
                border: 1px solid #434c5e;
                color: #eceff4;
                border-radius: 6px;
                padding: 8px 16px;
                font-weight: bold;
            }
            QPushButton:hover {
                background-color: #4c566a;
                border: 1px solid #5e81ac;
            }
            QPushButton:pressed {
                background-color: #2e3440;
            }

            /* Eingabefelder und Dropdowns */
            QLineEdit, QComboBox, QSpinBox {
                background-color: #1e222a;
                border: 1px solid #3b4252;
                border-radius: 4px;
                padding: 6px;
                color: #eceff4;
            }
            QLineEdit:focus, QComboBox:focus, QSpinBox:focus {
                border: 1px solid #88c0d0;
            }

            /* Checkboxen */
            QCheckBox { spacing: 8px; font-size: 13px; }
            QCheckBox::indicator { width: 18px; height: 18px; border-radius: 4px; border: 1px solid #434c5e; background-color: #1e222a; }
            QCheckBox::indicator:checked { background-color: #5e81ac; border: 1px solid #81a1c1; }

            /* Scrollbars verstecken/minimalisieren */
            QScrollBar:vertical { width: 10px; background: transparent; }
            QScrollBar::handle:vertical { background: #434c5e; border-radius: 5px; }

            /* Flaechen, die bisher ihre Farbe vom System-Theme holten:
               Seitenstapel, Scrollbereiche und deren Inhalts-Widgets. Auf
               einem hellen Desktop-Theme leuchteten sie sonst weiss auf. */
            QStackedWidget { background-color: #181a1f; }
            QScrollArea { background: transparent; }
            QScrollArea > QWidget > QWidget { background: transparent; }

            /* ---------------------------------------------------------------
               Dialoge, Popups und Menues: eigener Hintergrund statt System-Theme.
               Ohne diesen Block steht helle Schrift auf hellem Grund, sobald
               der Desktop ein helles Theme benutzt.
               --------------------------------------------------------------- */
            QDialog, QMessageBox, QInputDialog, QFileDialog, QProgressDialog {
                background-color: #21252b;
            }
            QDialog QLabel, QMessageBox QLabel, QInputDialog QLabel,
            QFileDialog QLabel, QProgressDialog QLabel {
                color: #eceff4;
                background: transparent;
            }
            QMessageBox QPushButton, QDialog QPushButton {
                min-width: 84px;
            }
            /* Detailansicht/Listen innerhalb von Dialogen */
            QDialog QTextEdit, QDialog QPlainTextEdit, QMessageBox QTextEdit,
            QDialog QListView, QDialog QTreeView, QDialog QTableView {
                background-color: #1e222a;
                color: #d8dee9;
                border: 1px solid #3b4252;
            }
            QHeaderView::section {
                background-color: #2e3440;
                color: #d8dee9;
                border: none;
                padding: 4px;
            }
            QDialog QToolButton, QFileDialog QToolButton {
                color: #d8dee9;
                background-color: #3b4252;
                border: 1px solid #434c5e;
                border-radius: 4px;
                padding: 4px;
            }
            QDialog QToolButton:hover, QFileDialog QToolButton:hover {
                background-color: #4c566a;
            }

            /* Aufklapplisten (QComboBox-Popup) und Kontextmenues */
            QComboBox QAbstractItemView {
                background-color: #2e3440;
                color: #d8dee9;
                selection-background-color: #5e81ac;
                selection-color: #eceff4;
                border: 1px solid #4c566a;
            }
            QMenu {
                background-color: #2e3440;
                color: #d8dee9;
                border: 1px solid #434c5e;
            }
            QMenu::item:selected { background-color: #5e81ac; color: #eceff4; }
            QMenu::separator { height: 1px; background: #434c5e; margin: 4px 8px; }

            /* Tooltips holten ihren Hintergrund ebenfalls vom System-Theme */
            QToolTip {
                background-color: #2e3440;
                color: #eceff4;
                border: 1px solid #4c566a;
                padding: 4px;
            }

            /* Fortschrittsbalken (z. B. APK-Installation) */
            QProgressBar {
                background-color: #1e222a;
                border: 1px solid #3b4252;
                border-radius: 4px;
                color: #eceff4;
                text-align: center;
            }
            QProgressBar::chunk { background-color: #5e81ac; border-radius: 3px; }
        """
        # An der QApplication statt am Fenster: so bekommen auch Dialoge ohne
        # Eltern-Fenster dieselben Farben.
        _app = QApplication.instance()
        if _app is not None:
            from ui import theme
            theme.remember_app_base(_stylesheet)
            theme.set_style_if_changed(_app, theme.tint(_stylesheet, allow_opacity=False))
        else:
            main_window.setStyleSheet(_stylesheet)

        self.central_widget = QWidget()
        # Benannt, damit das Hintergrundbild gezielt nur hier landet
        # (ui/theme.py -> window_background_css) und nicht auf jedem Kind-Widget.
        self.central_widget.setObjectName("yk_root")
        main_window.setCentralWidget(self.central_widget)
        self.main_layout = QHBoxLayout(self.central_widget)
        self.main_layout.setContentsMargins(0, 0, 0, 0)
        self.main_layout.setSpacing(0)

        # Sidebar
        # Sie steckt in einem Container, damit unten links — wie bei SteamVR —
        # der Advanced-Mode-Schalter Platz hat. Die Liste selbst bleibt
        # unveraendert; nur die Verpackung ist neu.
        self.sidebar_container = QWidget()
        self.sidebar_container.setFixedWidth(200)
        self.sidebar_container.setSizePolicy(QSizePolicy.Fixed, QSizePolicy.Expanding)
        self.sidebar_container.setStyleSheet("background-color:#1c1f26;")
        sidebar_v = QVBoxLayout(self.sidebar_container)
        sidebar_v.setContentsMargins(0, 0, 0, 0)
        sidebar_v.setSpacing(0)

        self.sidebar = QListWidget()
        self.sidebar.setSizePolicy(QSizePolicy.Expanding, QSizePolicy.Expanding)
        self.sidebar.addItems([
            "Installation",
            "Dashboard",
            "Streaming",
            "Tools",
            "Games",
            "Controls",
            "Settings",
        ])

        # Pillen-Design für Sidebar
        self.sidebar.setStyleSheet("""
            QListWidget {
                background-color: #1c1f26;
                border: none;
                outline: none;
                padding-top: 15px;
            }
            QListWidget::item {
                padding: 12px 20px;
                margin: 4px 12px;
                border-radius: 8px;
                color: #a6b2c0;
                font-size: 14px;
                font-weight: 500;
            }
            QListWidget::item:hover:!selected {
                background-color: #282c34;
                color: #d8dee9;
            }
            QListWidget::item:selected {
                background-color: #3b4252;
                color: #88c0d0;
                font-weight: bold;
            }
        """)
        sidebar_v.addWidget(self.sidebar, 1)

        # ---- App-Profil (unten links, ueber Advanced Mode) ----------------
        # Auswahl, Speichern und Loeschen der Profile; die Logik steckt in
        # core/tabs/app_profiles_mixin.py, die Dateien in core/app_profiles.py.
        self.profile_row = profile_row = QWidget()
        profile_row.setStyleSheet("background-color:#1c1f26;")
        profile_v = QVBoxLayout(profile_row)
        profile_v.setContentsMargins(14, 10, 14, 0)
        profile_v.setSpacing(4)
        self.lbl_app_profile = QLabel(tr("app_profile_label"))
        self.lbl_app_profile.setStyleSheet(
            "color:#7b88a1; font-size:11px; font-weight:bold; background:transparent;")
        profile_v.addWidget(self.lbl_app_profile)
        profile_h = QHBoxLayout()
        profile_h.setSpacing(6)
        self.combo_app_profile = QComboBox()
        self.combo_app_profile.setFixedHeight(32)
        self.combo_app_profile.setCursor(Qt.PointingHandCursor)
        # Abgerundet, ohne Pfeil: wirkt wie ein Feld, Klick oeffnet die Liste
        self.combo_app_profile.setStyleSheet("""
            QComboBox { background-color:#1c1f26; color:#eceff4; border:1px solid #3b4252;
                        border-radius:8px; padding:4px 10px; font-size:13px; }
            QComboBox:hover { border-color:#5e81ac; }
            QComboBox::drop-down { width:0px; border:none; }
            QComboBox::down-arrow { image:none; width:0px; height:0px; }
            QComboBox QAbstractItemView { background-color:#21252b; color:#eceff4;
                        border:1px solid #3b4252; border-radius:8px; padding:4px;
                        outline:0; selection-background-color:#3b4252; }
            QComboBox QAbstractItemView::item { padding:5px 8px; min-height:22px;
                        border-radius:6px; }
            QComboBox QAbstractItemView::item:selected { background-color:#3b4252; }
        """)
        self.combo_app_profile.setMinimumWidth(0)
        self.combo_app_profile.setSizePolicy(QSizePolicy.Ignored, QSizePolicy.Fixed)
        self.combo_app_profile.setToolTip(tr("app_profile_combo_tip"))
        profile_h.addWidget(self.combo_app_profile, 1)
        self.btn_app_profile_save = QPushButton("💾")
        self.btn_app_profile_save.setFixedSize(32, 32)
        self.btn_app_profile_save.setCursor(Qt.PointingHandCursor)
        self.btn_app_profile_save.setToolTip(tr("app_profile_save_tip"))
        self.btn_app_profile_save.setStyleSheet(
            "QPushButton { background-color:#1c1f26; color:#eceff4; border:1px solid #3b4252;"
            " border-radius:8px; font-size:14px; padding:0px; }"
            " QPushButton:hover { background-color:#2e3440; border-color:#5e81ac; }")
        profile_h.addWidget(self.btn_app_profile_save)
        profile_v.addLayout(profile_h)
        sidebar_v.addWidget(profile_row, 0)

        # ---- Advanced Mode (unten links, wie der Schalter in SteamVR) -----
        # Ist er aus (Standard), aendert sich an der Oberflaeche nichts. Ist
        # er an, erscheint unter den betroffenen Schaltflaechen ein
        # ausklappbarer Kasten mit Pfaden, Rechten und dem passenden
        # Terminal-Befehl (siehe ui/advanced_panel.py).
        # Als Attribut gemerkt, nicht nur als lokale Variable: mit einem
        # Hintergrundbild muss diese Zeile durchscheinend werden, und dafuer
        # muss core/main.py sie erreichen koennen.
        self.adv_row = adv_row = QWidget()
        adv_row.setStyleSheet("background-color:#1c1f26;")
        adv_layout = QHBoxLayout(adv_row)
        adv_layout.setContentsMargins(14, 10, 14, 14)
        adv_layout.setSpacing(8)

        self.toggle_advanced = ToggleSwitch()
        self.toggle_advanced.setFixedSize(40, 22)
        self.toggle_advanced.setToolTip(tr("adv_mode_tip"))
        adv_layout.addWidget(self.toggle_advanced, 0, Qt.AlignVCenter)

        self.lbl_advanced_mode = QLabel(tr("adv_mode_label"))
        self.lbl_advanced_mode.setWordWrap(True)
        self.lbl_advanced_mode.setToolTip(tr("adv_mode_tip"))
        self.lbl_advanced_mode.setStyleSheet(
            "color:#7b88a1; font-size:11px; font-weight:bold; background:transparent;")
        adv_layout.addWidget(self.lbl_advanced_mode, 1)

        sidebar_v.addWidget(adv_row, 0)
        self.main_layout.addWidget(self.sidebar_container)

        # Content Area
        self.pages = QStackedWidget()
        # Benannt, damit die Hintergrundbild-Regel nur diesen Stapel trifft
        # und nicht die Sub-Tab-Stapel darin (ui/theme.py -> stack_tint_css).
        self.pages.setObjectName("ykpages")
        self.main_layout.addWidget(self.pages)

        self.tab_installation = QWidget()
        self.tab_dashboard = QWidget()
        self.tab_streaming = QWidget()
        self.tab_tools = QWidget()
        self.tab_games = QWidget()
        self.tab_controls = QWidget()
        self.tab_settings = QWidget()

        self.pages.addWidget(self.tab_installation)    # Index 0
        self.pages.addWidget(self.tab_dashboard)       # Index 1
        self.pages.addWidget(self.tab_streaming)       # Index 2
        self.pages.addWidget(self.tab_tools)           # Index 3
        self.pages.addWidget(self.tab_games)           # Index 4
        self.pages.addWidget(self.tab_controls)        # Index 5
        self.pages.addWidget(self.tab_settings)        # Index 6

        # Initialisiere die einzelnen Bereiche
        self.setup_installation_tab()
        self.setup_dashboard_tab()
        # Tools-Tab erst beim ersten Oeffnen bauen (ensure_tools_tab): gut
        # 430 Widgets / ~10 MB, die die meisten Sitzungen nie brauchen.
        self.tool_cards = {}
        self._tools_built = False
        self._tools_list_update = ""    # Version der neueren Liste auf GitHub
        self.setup_games_tab()
        self.setup_controls_tab()
        self.setup_settings_tab()
        # self.setup_streaming_tab() # DEAKTIVIERT: main.py bettet StreamingTab dynamisch ein und erzeugt das Layout selbst!

        # Alle Texte einmal zentral setzen (eine einzige Quelle der Wahrheit)
        self.retranslate_ui()

    def update_autostart_header(self, count):
        """„Autostart Applikationen (3)“ — Anzahl auch zugeklappt sichtbar."""
        self._autostart_count = count
        text = tr("dashboard_autostart")
        self.autostart_header.setText(f"{text} ({count})" if count else text)

    def set_welcome_open(self, is_open):
        """Willkommenstext auf-/zuklappen (Pfeil folgt)."""
        self.btn_welcome_toggle.set_open(is_open, save=False)

    def set_server_timer_state(self, enabled, seconds):
        """Knopf "Timer Server Check": leuchtet bei AN und zeigt den Abstand."""
        self._server_timer_state = (enabled, seconds)
        btn = self.btn_server_timer
        btn.setText(tr("dashboard_timer_check_on").format(seconds=seconds) if enabled
                    else tr("dashboard_timer_check"))
        btn.setToolTip(tr("dashboard_timer_check_tip"))
        # Der Selektor [timerOn="true"] greift erst nach dem Neu-Polieren.
        btn.setProperty("timerOn", "true" if enabled else "false")
        btn.style().unpolish(btn)
        btn.style().polish(btn)

    def retranslate_ui(self):
        """
        Setzt ALLE statischen, sichtbaren Texte neu aus den Übersetzungen.
        Wird beim Start und bei jedem Sprachwechsel aufgerufen.
        Dynamische Texte (Server-Status, Tool-Status, Versions-Labels) werden
        bewusst NICHT hier angefasst, sondern von ihrer jeweiligen Logik gesetzt.
        """
        # Sidebar
        for i, key in enumerate(["nav_installation", "nav_dashboard",
                                 "nav_streaming", "nav_tools", "nav_games",
                                 "nav_controls", "nav_settings"]):
            item = self.sidebar.item(i)
            if item:
                item.setText(tr(key))
        self.set_tools_list_update(self._tools_list_update)

        # App-Profil unten links und Karte unter Einstellungen -> Allgemein
        if hasattr(self, "lbl_app_profile"):
            self.lbl_app_profile.setText(tr("app_profile_label"))
            self.combo_app_profile.setToolTip(tr("app_profile_combo_tip"))
            self.btn_app_profile_save.setToolTip(tr("app_profile_save_tip"))
        if hasattr(self, "app_profile_buttons"):
            for key, btn in self.app_profile_buttons.items():
                btn.setText(tr(f"app_profiles_btn_{key}"))
            self.lbl_app_profiles_hint.setText(tr("app_profiles_hint"))
            self.lbl_app_profile_autosave.setText(tr("app_profiles_autosave"))

        # Advanced-Mode-Schalter unten links
        if hasattr(self, "lbl_advanced_mode"):
            self.lbl_advanced_mode.setText(tr("adv_mode_label"))
            self.lbl_advanced_mode.setToolTip(tr("adv_mode_tip"))
            self.toggle_advanced.setToolTip(tr("adv_mode_tip"))
        # Alle Technik-Kaesten (ui/advanced_panel.py) mit uebersetzen
        try:
            from ui.advanced_panel import retranslate_all
            retranslate_all()
        except Exception as exc:
            log.debug("retranslate_ui: Advanced-Kaesten — %s", exc)

        # --- Installation-Tab ---
        self.lbl_install_title.setText(tr("install_title"))
        self.pkg_group.setTitle(tr("install_deps_title"))
        self.btn_install.setText(tr("install_btn"))
        self.btn_update.setText(tr("update_btn"))
        self.btn_welcome_toggle.setText(tr("welcome_title"))
        self.btn_welcome_toggle.setToolTip(tr("welcome_toggle_tip"))
        if hasattr(self, "lbl_aur_help"):
            self.aur_help_header.setText(tr("install_aur_help_title"))
            from ui.install_help import help_html
            self.lbl_aur_help.setText(help_html(tr("install_aur_help")))

        # --- Dashboard-Tab ---
        self.server_group.setTitle(tr("dashboard_server"))
        self.btn_server_check.setText(tr("dashboard_check"))
        self.server_fix.retranslate()
        self.set_server_timer_state(*self._server_timer_state)
        self.btn_port_status.setText(tr_amp("dashboard_firewall"))
        self.btn_netbuffers.setText(tr_amp("dashboard_netbuffers"))
        self.btn_wifipower.setText(tr_amp("dashboard_wifipower"))
        self.btn_performance_setup.setText(tr_amp("dashboard_perf_setup"))
        self.btn_performance_setup.setToolTip(tr("dashboard_perf_setup_tip"))
        self.tracking_group.setTitle(tr_amp("dashboard_tracking"))
        self.check_usb_autoconnect.setText(tr("streaming_usb_autoconnect"))
        self.check_usb_autoconnect.setToolTip(tr("streaming_usb_autoconnect_tip"))
        self.chk_steamvr_tracker.setText(tr("dashboard_steamvr_lh"))
        self.chk_lh_clamp.setText(tr("dashboard_lh_clamp"))
        self.lbl_lh_extrapolation.setText(tr("dashboard_lh_extrapolation"))
        self.lbl_lh_deadzone.setText(tr("dashboard_lh_deadzone"))
        self.lbl_lh_restart.setText("⚠ " + tr("dashboard_wivrn_restart_hint"))
        self.btn_lh_restart.setText(tr("dashboard_wivrn_restart"))
        self.btn_openxr_shortcut.setText(tr_amp("dashboard_openxr_btn"))
        self.btn_openxr_shortcut.setToolTip(tr("dashboard_openxr_btn_tip"))
        if hasattr(self, "btn_vrcvideocacher"):
            self.btn_vrcvideocacher.setToolTip(tr("dashboard_vci_btn_tip"))
        self.lbl_tracker_note.setText(tr("dashboard_steam_hint"))
        self.lbl_refresh.setText(tr("dashboard_refresh"))
        self.pairing_group.setTitle(tr("dashboard_pairing"))
        self.chk_pairing.setText(tr("dashboard_pair_chk"))
        self.lbl_pair_code.setText(tr("dashboard_pair_code"))
        self.txt_code.setPlaceholderText(tr("dashboard_pair_gen"))
        self.update_autostart_header(getattr(self, "_autostart_count", 0))
        self.lbl_app_count.setText(tr("dashboard_app_count"))
        self.btn_autostart_add_vr_row.setText(tr("autostart_profile_add_row"))
        self.btn_autostart_start.setText(tr("dashboard_autostart_start"))
        self.btn_autostart_start.setToolTip(tr("autostart_start_tip"))
        self.lbl_vr_hint.setText(tr("autostart_vr_hint"))
        self.btn_autostart_reset.setText(tr("dashboard_autostart_reset"))
        self.btn_autostart_kill.setText(tr("dashboard_autostart_kill"))
        self.btn_autostart_kill.setToolTip(tr("autostart_kill_tip"))
        self.headset_group.setTitle(tr("dashboard_headsets"))
        self.btn_usb_repair.setText(tr("adb_fix_btn"))
        self.btn_usb_repair.setToolTip(tr("adb_fix_tip"))
        self.btn_connect_headset.setText(tr("dashboard_connect_btn"))
        self.btn_connect_headset.setToolTip(tr("dashboard_connect_tip"))
        self.btn_refresh_list.setText(tr("dashboard_list_btn"))
        self.btn_remove_headset.setText(tr("dashboard_remove_btn"))
        self.btn_disconnect_headset.setText(tr("dashboard_disconnect"))

        # --- Settings-Tab (Sub-Tabs + Info-Icons) ---
        self.lbl_settings_title.setText(tr("settings_title"))
        if hasattr(self, "settings_subtabs"):
            self.settings_subtabs.setTabText(0, tr_amp("settings_sub_general"))
            self.settings_subtabs.setTabText(1, tr("settings_sub_design"))
            self.settings_subtabs.setTabText(2, tr_amp("settings_sub_vr"))
            self.settings_subtabs.setTabText(3, tr("settings_sub_audio"))
            self.settings_subtabs.setTabText(4, tr("settings_sub_advanced"))
        if hasattr(self, "customization_widget"):
            self.customization_widget.retranslate()
        # Sektionsköpfe + Info-Tooltips (lange Texte liegen im Tooltip)
        for _lbl, _key in getattr(self, "_settings_headers", []):
            _lbl.setText(tr(_key))
        for _info, _fn in getattr(self, "_settings_info", []):
            _info.setToolTip(_fn())
        # --- Games-Tab ---
        self.lbl_games_title.setText(tr("games_title"))
        self.lbl_games_subtitle.setText(tr("games_subtitle"))
        self.lbl_games_hint.setText(tr("games_click_hint"))
        self.lbl_games_tested_header.setText(tr("games_section_tested"))
        self.lbl_games_untested_header.setText(tr("games_section_untested"))
        self.lbl_games_local_header.setText(tr("games_section_local"))
        self.btn_games_add.setText(tr("games_add_btn"))
        self.btn_games_add.setToolTip(tr("games_add_tip"))
        self.chk_games_autoscan.setText(tr("games_autoscan_label"))
        self.chk_games_autoscan.setToolTip(tr("games_autoscan_tip"))
        self.chk_start_server_with_app.setText(tr("start_server_label"))
        self.chk_start_server_with_app.setToolTip(tr("start_server_tip"))
        self.chk_check_server_on_start.setText(tr("check_server_start_label"))
        self.chk_check_server_on_start.setToolTip(tr("check_server_start_tip"))
        self.lbl_autostart_notice.setText(tr("autostart_disconnect_notice"))
        self.chk_restart_on_poweroff.setText(tr("autostart_restart_poweroff_label"))
        self.chk_restart_on_poweroff.setToolTip(tr("autostart_restart_poweroff_tip"))
        self.chk_audio_return.setText(tr("audio_return_label"))
        self.chk_audio_return.setToolTip(tr("audio_return_tip"))
        self.chk_stop_apps_on_disconnect.setText(tr("autostart_stop_disconnect_label"))
        self.chk_stop_apps_on_disconnect.setToolTip(tr("autostart_stop_disconnect_tip"))
        self.chk_show_autostart_icons.setText(tr("autostart_icons_label"))
        self.chk_show_autostart_icons.setToolTip(tr("autostart_icons_tip"))
        self.chk_autostart_external_server.setText(tr("autostart_external_label"))
        self.chk_autostart_external_server.setToolTip(tr("autostart_external_tip"))
        self.chk_stop_server_with_app.setText(tr("exit_stop_server_label"))
        self.chk_stop_server_with_app.setToolTip(tr("exit_stop_server_tip"))
        self.btn_cli_setup.setText(tr("cli_setup_btn"))
        self.btn_cli_setup.setToolTip(tr("cli_setup_tip"))
        self.btn_cli_open.setText(tr("cli_open_btn"))
        self.btn_cli_open.setToolTip(tr("cli_open_tip"))
        self.btn_games_reset.setText(tr("games_reset_btn"))
        self.btn_games_reset.setToolTip(tr("games_reset_tip"))
        self.btn_games_scan.setText(tr("games_scan_btn"))
        self.btn_games_cleanup.setText(tr("games_cleanup_btn"))
        self.btn_games_cleanup.setToolTip(tr("games_cleanup_tip"))
        self.btn_games_info.setToolTip(tr("games_info_tooltip"))
        self.btn_games_db_update.setText(tr("games_db_update_btn"))
        try:
            import games as games_db
            self.lbl_games_db_ver.setText(
                f"{tr('games_db_version_label')} {games_db.games_config_version()}")
        except Exception as exc:
            log.debug("retranslate_ui: ignoriert — %s", exc)
        # General-Gruppe entfernt: APK-Installer lebt jetzt im Installation-Tab
        # (Widgets unten weiter übersetzt), der VRChat Picture Folder Fix als
        # dynamischer Button im ausgeklappten VRChat-Bereich des Games-Tabs
        # (Texte setzt main.py beim Bauen der Detail-Sektion).
        self.apk_header.setText(tr("dashboard_apk_title"))
        self.apk_info_lbl.setText(tr("dashboard_apk_info"))
        self.btn_apk_install.setText(tr_amp("dashboard_apk_btn"))
        self.btn_apk_download.setText(tr_amp("dashboard_apk_download_btn"))
        self.btn_apk_download.setToolTip(tr("dashboard_apk_download_tip"))
        self.btn_apk_cancel.setText(tr("dashboard_apk_cancel"))
        self.lbl_apk_meta.setText(tr("dashboard_apk_meta"))
        self.btn_apk_meta.setText(tr("dashboard_apk_meta_link"))
        # Backup
        self.btn_vr_backup.setText(tr("backup_create_btn"))
        self.btn_vr_restore.setText(tr("backup_restore_btn"))
        self.btn_vr_restore_github.setText(tr("backup_sync_github_btn"))
        self.btn_vr_restore_github.setToolTip(tr("backup_sync_github_tip"))
        if hasattr(self, "vr_runtime_widget"):
            self.vr_runtime_widget.retranslate()
        if hasattr(self, "oscquery_widget"):
            self.oscquery_widget.retranslate()
        # OpenXR (Buttons + ausklappbarer manueller Bereich)
        self.lbl_openxr_path_title.setText(tr("openxr_path_title"))
        self.lbl_openxr_content_title.setText(tr("openxr_content_title"))
        self.btn_openxr_copy_path.setText(tr("openxr_copy_btn"))
        self.btn_openxr_copy_content.setText(tr("openxr_copy_btn"))
        self.btn_openxr_fix.setText(tr("openxr_fix_btn"))
        self.lbl_openxr_manual_hint.setText(tr("openxr_manual_hint"))
        self.btn_openxr_manual_toggle.setText(
            tr("openxr_manual_hide") if self.openxr_manual_widget.isVisible()
            else tr("openxr_manual_show"))
        # Community & Updates
        self.btn_community_check.setText(tr("community_check_btn"))
        self.btn_community_discord.setText(tr("community_discord_btn"))
        self.btn_community_donate.setText(tr("community_donate_btn"))
        self.btn_changelog.setText(tr("changelog_btn"))
        self.btn_changelog.setToolTip(tr("changelog_tip"))
        self.btn_highlights.setText(tr("highlights_btn"))
        self.btn_highlights.setToolTip(tr("highlights_tip"))
        self.btn_tour.setText(tr("tour_btn"))
        self.btn_firstrun_reset.setText(tr("firstrun_reset_btn"))
        self.btn_app_reset.setText(tr("app_reset_btn"))
        self.lbl_firstrun_hint.setText(tr("firstrun_hint"))
        self.btn_tour.setToolTip(tr("tour_btn_tip"))
        # Diagnose / Logdatei
        self.btn_log_open.setText(tr("diag_open_btn"))
        self.btn_log_copy.setText(tr("diag_copy_btn"))
        self.btn_diag_copy.setText(tr("diag_report_btn"))
        self.btn_log_save.setText(tr("diag_save_btn"))
        self.lbl_log_hint.setText(tr("diag_hint"))
        # WayVR Design
        self.btn_wayvr_install.setText(tr("wayvr_install_btn"))
        self.btn_wayvr_reset.setText(tr("wayvr_reset_btn"))
        # Mikrofon / Audio-Quelle
        self.btn_mic_refresh.setText(tr("mic_refresh_btn"))
        self.btn_mic_refresh.setToolTip(tr("mic_refresh_tip"))
        self.btn_mic_set.setText(tr("mic_set_btn"))
        self.btn_mic_reset.setText(tr("mic_reset_btn"))
        # Custom Kill Commands (kompakte Liste)
        self._killcmd_head_label.setText(tr("killcmd_col_label"))
        self._killcmd_head_cmd.setText(tr("killcmd_col_command"))
        self.btn_killcmd_add.setText(tr("killcmd_add_btn"))
        self.btn_killcmd_save.setText(tr("killcmd_save_btn"))
        for row in getattr(self, "killcmd_rows", []):
            row["input_label"].setPlaceholderText(tr("killcmd_placeholder_lbl"))
            row["input_cmd"].setPlaceholderText(tr("killcmd_placeholder_cmd"))
            row["btn_del"].setToolTip(tr("killcmd_del_tooltip"))

        # --- Controls-Tab ---
        if hasattr(self, "lbl_controls_title"):
            self.lbl_controls_title.setText(tr("controls_title"))
            self.lbl_controls_subtitle.setText(tr("controls_subtitle"))
            for key, row in self.controls_rows.items():
                row["lbl_title"].setText(tr(row["title_key"]))
                row["lbl_desc"].setText(tr(row["desc_key"]))
                row["btn_start"].setText(tr("controls_start_btn"))
            self.btn_obah_expand.setText(tr("obah_panel_title").replace("&", "&&"))
            if hasattr(self, "xrbinder_card"):
                self.xrbinder_card.retranslate()
                self.btn_xr_reset_all.setText(tr("xrb_reset_all"))
                self.btn_xr_reset_all.setToolTip(tr("xrb_reset_all_tip"))
                self.btn_xr_template.setText(tr("xrb_template"))
                self.btn_xr_template.setToolTip(tr("xrb_template_tip"))
            self.btn_obah_refresh.setText(tr("obah_refresh_btn"))
            self.btn_obah_pick_manifest.setText(tr("obah_pick_manifest"))
            self.btn_obah_pick_manifest.setToolTip(tr("obah_pick_manifest_tip"))
            self.btn_obah_clear_manifest.setToolTip(tr("obah_clear_manifest_tip"))
            self.btn_obah_layout_reset.setText(tr("obah_layout_reset"))
            self.btn_obah_deadzone.setText("◎  " + tr("xrd_deadzone"))
            self.btn_obah_deadzone.setToolTip(tr("dzd_button_tip"))
            self.btn_obah_tidy.setText(tr("obah_tidy"))
            self.btn_obah_tidy.setToolTip(tr("obah_tidy_tip"))
            self.btn_obah_discard.setText(tr("obah_discard"))
            for lbl, key in self.obah_step_labels:
                lbl.setText(tr(key))
            self.btn_obah_aux_expand.setText(tr("obah_aux_section"))
            for entry in self.obah_aux_lists.values():
                entry["head"].setText(tr(entry["title_key"]))
            self.lbl_obah_profile.setText(tr("obah_profile_label"))
            self.btn_obah_profile_load.setText(tr("obah_profile_load"))
            self.btn_obah_profile_save.setText(tr("obah_profile_save"))
            self.btn_obah_profile_delete.setText(tr("obah_profile_delete"))

        # --- Tools-Tab (nur, wenn schon gebaut) ---
        if self._tools_built:
            self._retranslate_tools_tab()

    def _retranslate_tools_tab(self):
        self.lbl_tools_title.setText(tr("tools_title"))
        self.lbl_tools_subtitle.setText(tr("tools_subtitle"))
        self.btn_tools_check.setText(tr("tools_check_btn"))
        self.lbl_tools_list_ver.setText(
            f"{tr('tools_list_version_label')} {programs.tools_list_version()}")
        self.btn_tools_list_update.setText(tr("tools_list_update_btn"))
        if hasattr(self, "tools_subtabs"):
            for i, page in enumerate(programs.TOOL_PAGES):
                self.tools_subtabs.setTabText(i, tr(f"tools_{page}"))
        for card in self.tool_cards.values():
            if "btn_copy" in card:
                card["btn_copy"].setText(tr("tools_copy"))
            if "btn_start" in card:
                card["btn_start"].setText(tr("tools_start_btn"))
                card["btn_start"].setToolTip(tr("tools_start_tip"))

    def _build_lh_rows(self, tracking_layout):
        """SteamVR-Lighthouse: Begrenzen, Schieberegler, Neustart-Hinweis
        (wie in der Rust-Version, Werte in WiVRns config.json)."""
        self.lh_clamp_row = QWidget()
        clamp = QHBoxLayout(self.lh_clamp_row)
        clamp.setContentsMargins(24, 0, 0, 0)
        clamp.setSpacing(6)
        self.chk_lh_clamp = QCheckBox(tr("dashboard_lh_clamp"))
        clamp.addWidget(self.chk_lh_clamp)
        clamp.addWidget(self._info_button(lambda: tr("dashboard_lh_clamp_hint")))
        clamp.addStretch()
        tracking_layout.addWidget(self.lh_clamp_row)

        self.lh_extrapolation_row = QWidget()
        extra = QHBoxLayout(self.lh_extrapolation_row)
        extra.setContentsMargins(48, 0, 0, 0)
        extra.setSpacing(8)
        self.lbl_lh_extrapolation = QLabel(tr("dashboard_lh_extrapolation"))
        self.lbl_lh_extrapolation.setStyleSheet("color:#d8dee9;")
        extra.addWidget(self.lbl_lh_extrapolation)
        self.slider_lh_extrapolation = QSlider(Qt.Horizontal)
        self.slider_lh_extrapolation.setRange(0, 100)
        self.slider_lh_extrapolation.setSingleStep(1)
        self.slider_lh_extrapolation.setPageStep(10)
        self.slider_lh_extrapolation.setFixedWidth(220)
        extra.addWidget(self.slider_lh_extrapolation)
        self.lbl_lh_extrapolation_value = QLabel("50 ms")
        self.lbl_lh_extrapolation_value.setMinimumWidth(50)
        self.lbl_lh_extrapolation_value.setStyleSheet("color:#d8dee9;")
        extra.addWidget(self.lbl_lh_extrapolation_value)
        self.btn_lh_extrapolation_reset = QPushButton("↺")
        self.btn_lh_extrapolation_reset.setCursor(Qt.PointingHandCursor)
        self.btn_lh_extrapolation_reset.setFixedWidth(34)
        self.btn_lh_extrapolation_reset.setStyleSheet("""
            QPushButton { background-color:#3b4252; color:#d8dee9; border:none;
                          border-radius:4px; padding:5px 0; font-weight:bold; }
            QPushButton:hover { background-color:#4c566a; }
        """)
        extra.addWidget(self.btn_lh_extrapolation_reset)
        extra.addWidget(self._info_button(lambda: tr("dashboard_lh_extrapolation_hint")))
        extra.addStretch()
        tracking_layout.addWidget(self.lh_extrapolation_row)

        self.lh_deadzone_row = QWidget()
        dz = QHBoxLayout(self.lh_deadzone_row)
        dz.setContentsMargins(24, 0, 0, 0)
        dz.setSpacing(8)
        self.lbl_lh_deadzone = QLabel(tr("dashboard_lh_deadzone"))
        self.lbl_lh_deadzone.setStyleSheet("color:#d8dee9;")
        dz.addWidget(self.lbl_lh_deadzone)
        self.slider_lh_deadzone = QSlider(Qt.Horizontal)
        self.slider_lh_deadzone.setRange(0, 18)
        self.slider_lh_deadzone.setSingleStep(1)
        self.slider_lh_deadzone.setPageStep(2)
        self.slider_lh_deadzone.setTickPosition(QSlider.TicksBelow)
        self.slider_lh_deadzone.setTickInterval(1)
        self.slider_lh_deadzone.setFixedWidth(220)
        dz.addWidget(self.slider_lh_deadzone)
        self.lbl_lh_deadzone_value = QLabel("0.00")
        self.lbl_lh_deadzone_value.setMinimumWidth(40)
        self.lbl_lh_deadzone_value.setStyleSheet("color:#d8dee9;")
        dz.addWidget(self.lbl_lh_deadzone_value)
        dz.addWidget(self._info_button(lambda: tr("dashboard_lh_deadzone_hint")))
        dz.addStretch()
        tracking_layout.addWidget(self.lh_deadzone_row)

        self.lh_restart_row = QWidget()
        restart = QHBoxLayout(self.lh_restart_row)
        restart.setContentsMargins(0, 0, 0, 0)
        restart.setSpacing(8)
        self.lbl_lh_restart = QLabel("⚠ " + tr("dashboard_wivrn_restart_hint"))
        self.lbl_lh_restart.setStyleSheet("color:#ebcb8b;")
        restart.addWidget(self.lbl_lh_restart)
        self.btn_lh_restart = QPushButton(tr("dashboard_wivrn_restart"))
        self.btn_lh_restart.setCursor(Qt.PointingHandCursor)
        self.btn_lh_restart.setStyleSheet("""
            QPushButton { background-color:#3b4252; color:#eceff4; border:none;
                          border-radius:4px; padding:6px 12px; }
            QPushButton:hover { background-color:#4c566a; }
            QPushButton:disabled { background-color:#2e3440; color:#4c566a; }
        """)
        restart.addWidget(self.btn_lh_restart)
        restart.addStretch()
        self.lh_restart_row.setVisible(False)
        tracking_layout.addWidget(self.lh_restart_row)

    @staticmethod
    def _install_card():
        """Karte im Stil der WiVRn-APK-Karte (Installations-Tab)."""
        card = QFrame()
        card.setObjectName("settingsCard")
        card.setStyleSheet("""
            QFrame#settingsCard {
                background-color: #21252b;
                border: 1px solid #2e3440;
                border-radius: 6px;
            }
        """)
        box = QVBoxLayout(card)
        box.setContentsMargins(12, 10, 12, 12)
        box.setSpacing(8)
        return card

    def setup_installation_tab(self):
        # Scrollbereich: Sonst wird der Inhalt bei kleinem Fenster gestaucht und
        # der Willkommenstext verschwindet hinter der APK-Karte.
        from PySide6.QtWidgets import QScrollArea
        from ui.auto_height_text import AutoHeightTextEdit
        from ui.collapsible import CollapsibleHeader
        page_layout = QVBoxLayout(self.tab_installation)
        page_layout.setContentsMargins(0, 0, 0, 0)
        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setFrameShape(QFrame.NoFrame)
        scroll.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff)
        scroll.setStyleSheet("QScrollArea { border: none; background: transparent; }")
        page_layout.addWidget(scroll)
        install_page = QWidget()
        scroll.setWidget(install_page)
        layout = QVBoxLayout(install_page)
        layout.setContentsMargins(20, 20, 20, 20)

        self.lbl_install_title = QLabel(tr("install_title"))
        self.lbl_install_title.setStyleSheet("font-size: 18px; font-weight: bold; margin-bottom: 10px;")
        # App-Version oben rechts, damit man sie bei Fragen gleich findet
        import version as _app_version
        title_row = QHBoxLayout()
        title_row.addWidget(self.lbl_install_title)
        title_row.addStretch()
        self.lbl_install_version = QLabel(f"yakuda-connect v{_app_version.VERSION}")
        self.lbl_install_version.setStyleSheet(
            "color:#7b88a1; font-size:12px; font-weight:bold; margin-bottom: 10px;")
        title_row.addWidget(self.lbl_install_version, 0, Qt.AlignTop)
        layout.addLayout(title_row)

        self.pkg_group = QGroupBox(tr("install_deps_title"))
        self.pkg_layout = QFormLayout(self.pkg_group)
        layout.addWidget(self.pkg_group)

        btn_layout = QHBoxLayout()
        self.combo_install_method = QComboBox()
        self.combo_install_method.setFixedHeight(30)
        self.combo_install_method.setStyleSheet("""
            QComboBox { background-color: #2e3440; color: #d8dee9; font-size: 11px;
                        border: 1px solid #3b4252; border-radius: 4px; padding: 0px 8px; }
            QComboBox:hover { border-color: #5e81ac; }
            QComboBox QAbstractItemView { background-color: #2e3440; color: #d8dee9;
                        selection-background-color: #5e81ac; }
        """)
        self.combo_install_method.setVisible(False)
        btn_layout.addWidget(self.combo_install_method)

        self.btn_install = QPushButton(tr("install_btn"))
        self.btn_install.setFixedHeight(30)
        self.btn_install.setStyleSheet("""
            QPushButton { background-color: #5e81ac; color: white; font-weight: bold;
                          font-size: 11px; border-radius: 4px; border: none; }
            QPushButton:hover { background-color: #81a1c1; }
        """)
        self.btn_update = QPushButton(tr("update_btn"))
        self.btn_update.setFixedHeight(30)
        self.btn_update.setStyleSheet("""
            QPushButton { background-color: #3b4252; color: #d8dee9; font-weight: bold;
                          font-size: 11px; border-radius: 4px; border: none; }
            QPushButton:hover { background-color: #4c566a; }
        """)
        btn_layout.addWidget(self.btn_install)
        btn_layout.addWidget(self.btn_update)
        layout.addLayout(btn_layout)

        self.lbl_worker_status = QLabel(tr("install_ready"))
        self.lbl_worker_status.setStyleSheet("color: #7b88a1; font-style: italic; margin-top: 5px;")
        layout.addWidget(self.lbl_worker_status)

        # Hilfe fuer Linux-Neulinge (z. B. von Windows): was im Terminal bei
        # einer AUR-Installation (yay/paru) passiert und welche Taste man
        # drueckt. Nur auf Arch-basierten Systemen — nur dort gibt es das AUR.
        from ui.install_help import help_html
        self.lbl_aur_help = QLabel(help_html(tr("install_aur_help")))
        self.lbl_aur_help.setWordWrap(True)
        self.lbl_aur_help.setTextFormat(Qt.RichText)
        self.lbl_aur_help.setStyleSheet("""
            QLabel { background-color: #1e222a; border: none;
                     border-left: 3px solid #88c0d0; border-radius: 3px;
                     padding: 4px 4px 4px 6px; color: #d8dee9; font-size: 11px; }
        """)
        aur_help_box = self._install_card()
        aur_help_layout = aur_help_box.layout()
        self.aur_help_header = CollapsibleHeader("install_aur_help", self.lbl_aur_help)
        self.aur_help_header.setText(tr("install_aur_help_title"))
        self.aur_help_header.setToolTip(tr("welcome_toggle_tip"))
        aur_help_layout.addWidget(self.aur_help_header, 0, Qt.AlignLeft)
        aur_help_layout.addWidget(self.lbl_aur_help)
        try:
            from appimage_installer import is_arch_based
            aur_help_box.setVisible(is_arch_based())
        except Exception as exc:
            log.debug("AUR-Hilfe: Distro-Erkennung fehlgeschlagen — %s", exc)
        layout.addWidget(aur_help_box)

        layout.addSpacing(20)

# --- INFO-KASTEN ---

        self.info_group = self._install_card()
        info_layout = self.info_group.layout()

        # So hoch wie der Text: gescrollt wird die ganze Seite.
        self.txt_free_info = AutoHeightTextEdit()
        self.txt_free_info.setReadOnly(True)

        # Cursor-Interaktion deaktivieren
        self.txt_free_info.setTextInteractionFlags(Qt.TextSelectableByMouse)

        # Styling
        self.txt_free_info.setStyleSheet("""
            QTextEdit {
                background-color: #1e222a;
                border: none;
                border-left: 3px solid #88c0d0;
                border-radius: 3px;
                padding: 10px 12px;
                color: #d8dee9;
                font-size: 13px;
            }
        """)

        # Kopfzeile „▸ Willkommen bei Yakuda Connect!“ im gleichen Stil wie die
        # WiVRn-APK-Karte. Der Zustand wird zusaetzlich in welcome_collapsed
        # gemerkt (main.py), das bleibt fuer bestehende Configs gueltig.
        self.btn_welcome_toggle = CollapsibleHeader("install_welcome", self.txt_free_info)
        self.btn_welcome_toggle.setText(tr("welcome_title"))
        self.btn_welcome_toggle.setToolTip(tr("welcome_toggle_tip"))
        info_layout.addWidget(self.btn_welcome_toggle, 0, Qt.AlignLeft)
        info_layout.addWidget(self.txt_free_info)

        layout.addWidget(self.info_group)
        layout.addSpacing(10)
        # ------------------------------------------------------------

        # --- WiVRn-APK auf dem Headset installieren (Umzug aus Settings) ---
        # Widget-Namen bleiben identisch (btn_apk_install, lbl_apk_status, ...),
        # damit die APK-Logik in main.py unverändert weiterläuft.
        apk_card = QFrame()
        apk_card.setObjectName("settingsCard")
        apk_card.setStyleSheet("""
            QFrame#settingsCard {
                background-color: #21252b;
                border: 1px solid #2e3440;
                border-radius: 6px;
            }
        """)
        apk_card_box = QVBoxLayout(apk_card)
        apk_card_box.setContentsMargins(12, 10, 12, 12)
        apk_card_box.setSpacing(8)
        apk_body = QWidget()
        apk_box = QVBoxLayout(apk_body)
        apk_box.setContentsMargins(0, 0, 0, 0)
        apk_box.setSpacing(8)
        self.apk_header = CollapsibleHeader("install_wivrn_apk", apk_body)
        self.apk_header.setText(tr("dashboard_apk_title"))
        self.apk_header.setToolTip(tr("welcome_toggle_tip"))
        apk_card_box.addWidget(self.apk_header, 0, Qt.AlignLeft)
        apk_card_box.addWidget(apk_body)

        self.apk_info_lbl = QLabel(tr("dashboard_apk_info"))
        self.apk_info_lbl.setStyleSheet("color: #d8dee9; font-size: 11px;")
        self.apk_info_lbl.setWordWrap(True)
        apk_box.addWidget(self.apk_info_lbl)

        apk_btn_row = QHBoxLayout()
        self.btn_apk_install = QPushButton(tr_amp("dashboard_apk_btn"))
        self.btn_apk_install.setStyleSheet("""
            QPushButton { background-color: #5e81ac; color: white; font-weight: bold;
                          padding: 7px 14px; border-radius: 4px; border: none; }
            QPushButton:hover { background-color: #81a1c1; }
            QPushButton:disabled { background-color: #3b4252; color: #4c566a; }
        """)
        # Zweiter Knopf: NUR herunterladen, nicht installieren. Fuer alle,
        # die die APK per SideQuest aufspielen, sie auf einen USB-Stick legen
        # oder schlicht kein USB-Debugging aktivieren wollen. Bewusst
        # unauffaelliger gestylt als der Hauptknopf — der Normalfall bleibt
        # "herunterladen UND installieren".
        self.btn_apk_download = QPushButton(tr_amp("dashboard_apk_download_btn"))
        self.btn_apk_download.setToolTip(tr("dashboard_apk_download_tip"))
        self.btn_apk_download.setStyleSheet("""
            QPushButton { background-color: #434c5e; color: #eceff4; font-weight: bold;
                          padding: 7px 14px; border-radius: 4px; border: none; }
            QPushButton:hover { background-color: #5e81ac; }
            QPushButton:disabled { background-color: #3b4252; color: #4c566a; }
        """)

        self.btn_apk_cancel = QPushButton(tr("dashboard_apk_cancel"))
        self.btn_apk_cancel.setVisible(False)
        self.btn_apk_cancel.setStyleSheet("""
            QPushButton { background-color: #bf616a; color: white; font-weight: bold;
                          padding: 7px 14px; border-radius: 4px; border: none; }
            QPushButton:hover { background-color: #d08770; }
        """)
        apk_btn_row.addWidget(self.btn_apk_install)
        apk_btn_row.addWidget(self.btn_apk_download)
        apk_btn_row.addWidget(self.btn_apk_cancel)
        apk_btn_row.addStretch()
        apk_box.addLayout(apk_btn_row)

        self.lbl_apk_status = QLabel("")
        self.lbl_apk_status.setStyleSheet("color: #88c0d0; font-size: 11px;")
        self.lbl_apk_status.setWordWrap(True)
        apk_box.addWidget(self.lbl_apk_status)

        # Eigene Zeile fuer die Versions-Warnung: sie muss stehen bleiben,
        # waehrend die Statuszeile darueber im Sekundentakt weiterlaeuft.
        # In derselben Zeile waere genau die wichtigste Meldung diejenige,
        # die vom naechsten Fortschrittstext ueberschrieben wird.
        self.lbl_apk_warn = QLabel("")
        self.lbl_apk_warn.setStyleSheet("color: #ebcb8b; font-size: 11px; font-weight: bold;")
        self.lbl_apk_warn.setWordWrap(True)
        self.lbl_apk_warn.setVisible(False)
        apk_box.addWidget(self.lbl_apk_warn)

        # --- Alternative fuer Meta-Nutzer --------------------------------
        # Der Weg per adb setzt USB-Debugging und einen Entwickler-Account
        # voraus. Auf Quest-Brillen gibt es WiVRn inzwischen regulaer im
        # Meta-Store — ein Klick statt Kabel, Treiber und Freigabe.
        self.lbl_apk_meta = QLabel(tr("dashboard_apk_meta"))
        self.lbl_apk_meta.setStyleSheet("color: #a3be8c; font-size: 11px;")
        self.lbl_apk_meta.setWordWrap(True)
        apk_box.addSpacing(6)
        apk_box.addWidget(self.lbl_apk_meta)
        self.btn_apk_meta = QPushButton(tr("dashboard_apk_meta_link"))
        self.btn_apk_meta.setCursor(Qt.PointingHandCursor)
        self.btn_apk_meta.setStyleSheet("""
            QPushButton { background-color: #434c5e; color: #eceff4; border: none;
                          font-weight: bold; border-radius: 4px; padding: 8px 14px; }
            QPushButton:hover { background-color: #4c566a; }
        """)
        self.btn_apk_meta.clicked.connect(self.open_meta_store)
        meta_row = QHBoxLayout()
        meta_row.addWidget(self.btn_apk_meta)
        meta_row.addStretch()
        apk_box.addLayout(meta_row)

        layout.addWidget(apk_card)

        layout.addStretch()
        # ------------------------------------------------------------

        layout.addStretch()



    def setup_dashboard_tab(self):
        from PySide6.QtWidgets import QScrollArea

        from ui.advanced_panel import AdvancedBox
        from ui.server_fix import ServerFixBox

        scroll = QScrollArea(self.tab_dashboard)
        scroll.setWidgetResizable(True)
        scroll.setStyleSheet("QScrollArea { border: none; background: transparent; }")
        outer = QVBoxLayout(self.tab_dashboard)
        outer.setContentsMargins(0, 0, 0, 0)
        outer.addWidget(scroll)

        container = QWidget()
        scroll.setWidget(container)
        layout = QVBoxLayout(container)
        layout.setContentsMargins(20, 20, 20, 20)

        version_layout = QHBoxLayout()
        # Kein fester Versionstext hier! Die Versionsnummer kommt aus
        # main.py (self.APP_VERSION) via _refresh_app_version_label().
        # Nur ein Platzhalter, bis main.py ihn direkt nach dem Setup setzt.
        self.lbl_app_ver = QLabel("<b>App Version:</b> …")
        self.lbl_app_ver.setStyleSheet("color: #81a1c1;")
        self.lbl_wivrn_ver = QLabel("<b>WiVRn Version:</b> " + tr("tools_checking"))
        self.lbl_wivrn_ver.setStyleSheet("color: #81a1c1;")

        # Die Sprachauswahl ist in die Einstellungen (Allgemein) umgezogen —
        # dort sucht man sie, und die Liste waechst mit jeder locales/*.json.

        # Kleiner Update-Pfeil direkt neben der App-Version.
        # Standardmäßig unsichtbar; main.py blendet ihn nur ein, wenn auf GitHub
        # eine neuere yakuda-connect-Version gefunden wurde. Klick -> Selbst-Update.
        self.btn_app_update = QPushButton("⬆")
        self.btn_app_update.setCursor(Qt.PointingHandCursor)
        self.btn_app_update.setFixedSize(26, 22)
        self.btn_app_update.setVisible(False)
        self.btn_app_update.setStyleSheet("""
            QPushButton {
                background-color: #a3be8c; color: #2e3440;
                border: none; border-radius: 4px;
                font-size: 12px; font-weight: bold; padding: 0px;
            }
            QPushButton:hover  { background-color: #b4cfa0; }
            QPushButton:pressed { background-color: #8faa78; }
            QPushButton:disabled { background-color: #4c566a; color: #7b88a1; }
        """)

        version_layout.addWidget(self.lbl_app_ver)
        version_layout.addWidget(self.btn_app_update)
        version_layout.addStretch()
        version_layout.addWidget(self.lbl_wivrn_ver)
        layout.addLayout(version_layout)

        self.server_group = QGroupBox(tr("dashboard_server"))
        server_layout = QVBoxLayout(self.server_group)

        # Schiebeschalter Start/Stop (links = aus, rechts = an) + Statusanzeige (oben).
        top_row = QHBoxLayout()
        self.toggle_server = ToggleSwitch()

        self.lbl_status_text = QLabel(tr("dashboard_inactive"))
        self.lbl_status_text.setStyleSheet("font-weight: bold; color: #7b88a1;")
        self.lbl_status_dot = QLabel("●")
        self.lbl_status_dot.setStyleSheet("color: #bf616a; font-size: 24px; margin-left: 10px;")

        top_row.addWidget(self.toggle_server)
        top_row.addSpacing(10)
        top_row.addWidget(self.lbl_status_text)
        top_row.addWidget(self.lbl_status_dot)
        top_row.addStretch()
        server_layout.addLayout(top_row)

        # Untere Reihe: Firewall-Button + Server-Check NEBENEINANDER (aufgeräumter).
        action_row = QHBoxLayout()

        # Firewall + Netzwerkpuffer liegen jetzt unter Einstellungen ->
        # VR & OpenXR (Karte unter dem Steam-Fix). Hier bleibt nur der
        # Performance-Setup-Knopf, der alle Fixes auf einmal anbietet
        # (core/tabs/dashboard_optimize_mixin.py).
        self.btn_performance_setup = QPushButton(tr_amp("dashboard_perf_setup"))
        self.btn_performance_setup.setCursor(Qt.PointingHandCursor)
        self.btn_performance_setup.setToolTip(tr("dashboard_perf_setup_tip"))
        self.btn_performance_setup.setStyleSheet(
            "QPushButton { background-color:#5e81ac; color:#eceff4; border:none;"
            " font-weight:bold; border-radius:4px; padding:6px 12px; }"
            " QPushButton:hover { background-color:#81a1c1; }")

        self.btn_server_check = QPushButton(tr("dashboard_check"))
        self.btn_server_check.setStyleSheet("""
            QPushButton { background-color: #434c5e; color: #eceff4; border: none; font-weight: bold; border-radius: 4px; padding: 6px; }
            QPushButton:hover { background-color: #4c566a; }
        """)

        # Leuchtet gruen, solange der Timer laeuft. Ein Klick oeffnet das Popup
        # (ui/server_check_dialog.py), deshalb kein Umschaltknopf.
        self._server_timer_state = (False, 30)
        self.btn_server_timer = QPushButton(tr("dashboard_timer_check"))
        self.btn_server_timer.setCursor(Qt.PointingHandCursor)
        self.btn_server_timer.setToolTip(tr("dashboard_timer_check_tip"))
        self.btn_server_timer.setStyleSheet("""
            QPushButton { background-color: #434c5e; color: #eceff4; border: none; font-weight: bold; border-radius: 4px; padding: 6px; }
            QPushButton:hover { background-color: #4c566a; }
            QPushButton[timerOn="true"] { background-color: #a3be8c; color: #2e3440; }
            QPushButton[timerOn="true"]:hover { background-color: #b5cda0; }
        """)

        action_row.addWidget(self.btn_performance_setup)
        action_row.addWidget(self.btn_server_check)
        action_row.addWidget(self.btn_server_timer)
        action_row.addStretch()
        server_layout.addLayout(action_row)
        self.server_fix = ServerFixBox()
        server_layout.addWidget(self.server_fix)
        server_layout.addWidget(AdvancedBox("server"))
        layout.addWidget(self.server_group)

        # --- Sprungknopf: OpenXR/SteamVR-Fixes & Performance ---------------
        # Fuehrt direkt zu Einstellungen -> VR & OpenXR. Dort liegen
        # Runtime-Umschaltung, Steam-Fix ("invalid Elf handle"), VR-Prioritaet
        # und der OSCQuery-Fix. Vom Dashboard aus fand die bisher niemand.
        shortcut_row = QHBoxLayout()
        self.btn_openxr_shortcut = QPushButton(tr_amp("dashboard_openxr_btn"))
        self.btn_openxr_shortcut.setCursor(Qt.PointingHandCursor)
        self.btn_openxr_shortcut.setToolTip(tr("dashboard_openxr_btn_tip"))
        self.btn_openxr_shortcut.setStyleSheet("""
            QPushButton { background-color: #3b4252; color: #eceff4; border: 1px solid #4c566a;
                          font-weight: bold; border-radius: 6px; padding: 8px 16px; text-align: left; }
            QPushButton:hover { background-color: #434c5e; border-color: #5e81ac; }
        """)
        shortcut_row.addWidget(self.btn_openxr_shortcut)

        # --- VRCVideoCacher starten/stoppen --------------------------------
        # Bewusst ein Knopf und KEIN Autostart ueber VRChats Startparameter:
        # der Wrapper dort war in der Praxis unzuverlaessig (Steams Quoting,
        # das Zeitfenster bis der yt-dlp-Austausch steht). Hier startet das
        # Programm im eigenen Prozess, sichtbar und jederzeit stoppbar.
        self.btn_vrcvideocacher = QPushButton(tr_amp("dashboard_vci_btn"))
        self.btn_vrcvideocacher.setCursor(Qt.PointingHandCursor)
        self.btn_vrcvideocacher.setToolTip(tr("dashboard_vci_btn_tip"))
        self.btn_vrcvideocacher.setStyleSheet(self.btn_openxr_shortcut.styleSheet())
        shortcut_row.addWidget(self.btn_vrcvideocacher)

        shortcut_row.addStretch()
        layout.addLayout(shortcut_row)

        # --- APK INSTALLATION ---
        self.tracking_group = QGroupBox(tr_amp("dashboard_tracking"))
        tracking_layout = QVBoxLayout(self.tracking_group)

        # Hand Tracking / Full Body Tracking standen frueher hier. Sie sind
        # entfernt: beides muss im Headset selbst aktiviert werden, der
        # Schalter in der App hat in der Praxis nichts bewirkt und hat nur
        # den Eindruck erweckt, es sei damit getan. Die Config-Schluessel
        # bleiben erhalten (siehe core/config_manager.py), damit bestehende
        # Konfigurationen unveraendert weiterlaufen.
        self.chk_steamvr_tracker = QCheckBox(tr("dashboard_steamvr_lh"))

        # --- Auto-Connect per USB ---------------------------------------
        # Entspricht "Auto connect from USB" im WiVRn-Dashboard. Der Wert
        # liegt NICHT in config.json, sondern in wivrn-dashboard.conf
        # (Qt-Einstellungen) — siehe core/wivrn_dashboard.py.
        self.check_usb_autoconnect = QCheckBox(tr("streaming_usb_autoconnect"))
        self.check_usb_autoconnect.setToolTip(tr("streaming_usb_autoconnect_tip"))

        # Der Hinweis "das WiVRn-Dashboard laeuft gerade und schreibt seine
        # Einstellungen beim Beenden zurueck" stand frueher als gelbe Zeile
        # darunter. Er gilt nur in einem Sonderfall und hat dauerhaft Platz
        # gekostet — jetzt haengt er im Tooltip des Hakens und wird von
        # main.py._update_usb_tooltip() bei Bedarf ergaenzt.

        self.lbl_tracker_note = QLabel(tr("dashboard_steam_hint"))
        self.lbl_tracker_note.setStyleSheet("color: #d08770; font-style: italic; font-weight: bold; margin-bottom: 5px;")

        # --- Bildwiederholrate: reine Information -------------------------
        # WiVRns Server-Konfiguration kennt KEINEN refresh_rate-Schluessel
        # (nachgesehen in server/driver/configuration.cpp, zurueck bis v0.22;
        # in docs/configuration.md stand er ebenfalls nie). Die Rate waehlt
        # der Client IM HEADSET und schickt sie an den Server — seit WiVRn
        # 25.12 gilt das fuer alle Video-Einstellungen.
        #
        # Ein Auswahlfeld an dieser Stelle haette also nur so getan, als
        # wuerde es wirken. Stattdessen steht hier, was die erkannte Brille
        # kann und wo man es einstellt. Der frueher hier geschriebene
        # Config-Wert bleibt in unserer eigenen Config erhalten (siehe
        # core/config_manager.py), damit nichts verloren geht.
        refresh_layout = QHBoxLayout()
        self.lbl_refresh = QLabel(tr("dashboard_refresh"))
        self.lbl_refresh_value = QLabel("")
        self.lbl_refresh_value.setStyleSheet(
            "color:#88c0d0; font-weight:bold; font-size:12px;")
        refresh_layout.addWidget(self.lbl_refresh)
        refresh_layout.addWidget(self.lbl_refresh_value)
        refresh_layout.addStretch()

        self.lbl_refresh_hint = QLabel(tr("refresh_where"))
        self.lbl_refresh_hint.setWordWrap(True)
        self.lbl_refresh_hint.setStyleSheet("color:#7b88a1; font-size:11px;")

        tracking_layout.addWidget(self.check_usb_autoconnect)
        lh_row = QHBoxLayout()
        lh_row.setSpacing(6)
        lh_row.addWidget(self.chk_steamvr_tracker)
        lh_row.addWidget(self._info_button(lambda: tr("dashboard_steamvr_lh_hint")))
        lh_row.addStretch()
        tracking_layout.addLayout(lh_row)
        self._build_lh_rows(tracking_layout)
        self.lbl_tracker_note.setVisible(False)
        tracking_layout.addWidget(self.lbl_tracker_note)
        tracking_layout.addLayout(refresh_layout)
        tracking_layout.addWidget(self.lbl_refresh_hint)
        layout.addWidget(self.tracking_group)

        self.pairing_group = QGroupBox(tr("dashboard_pairing"))
        pairing_layout = QHBoxLayout(self.pairing_group)
        self.chk_pairing = QCheckBox(tr("dashboard_pair_chk"))
        self.txt_code = QLineEdit()
        self.txt_code.setPlaceholderText(tr("dashboard_pair_gen"))
        self.txt_code.setFixedWidth(150)
        self.txt_code.setReadOnly(True)

        self.lbl_pair_code = QLabel(tr("dashboard_pair_code"))
        pairing_layout.addWidget(self.chk_pairing)
        pairing_layout.addWidget(self.lbl_pair_code)
        pairing_layout.addWidget(self.txt_code)
        pairing_layout.addStretch()
        layout.addWidget(self.pairing_group)

        # Titel steht in der Klapp-Kopfzeile (unten, nach vr_page) — mit
        # Anzahl der Programme, damit man auch zugeklappt sieht, was drin ist.
        self.autostart_group = QGroupBox("")
        self.autostart_group.setObjectName("headerlessGroup")
        autostart_layout = QVBoxLayout(self.autostart_group)

        # Kopfzeile: Label + Zähler links, kompakte Aktions-Buttons rechts.
        count_row = QHBoxLayout()
        self.lbl_app_count = QLabel(tr("dashboard_app_count"))
        self.num_apps = QLineEdit("1")
        self.num_apps.setFixedWidth(50)
        self.num_apps.setAlignment(Qt.AlignCenter)
        # Zaehler bleibt als Speicherwert (autostart_count), bedient wird
        # aber per „+ Programm“ / ✕ wie in den Profil-Tabs.
        self.lbl_app_count.setVisible(False)
        self.num_apps.setVisible(False)
        count_row.addWidget(self.lbl_app_count)
        count_row.addWidget(self.num_apps)
        # „+ Programm“ oben links ueber den Zeilen — dort war sonst nur Leere.
        self.btn_autostart_add_vr_row = QPushButton(tr("autostart_profile_add_row"))
        self.btn_autostart_add_vr_row.setCursor(Qt.PointingHandCursor)
        self.btn_autostart_add_vr_row.setStyleSheet(
            "QPushButton { background-color:#434c5e; color:#eceff4; border:none;"
            " font-weight:bold; border-radius:4px; padding:4px 12px; }"
            "QPushButton:hover { background-color:#5e81ac; }")
        self.lbl_vr_hint = QLabel(tr("autostart_vr_hint"))
        self.lbl_vr_hint.setStyleSheet("color:#7b88a1; font-size:11px;")
        count_row.addWidget(self.btn_autostart_add_vr_row)
        count_row.addSpacing(10)
        count_row.addWidget(self.lbl_vr_hint)
        count_row.addStretch()

        # Timer neu scharfschalten (kompakt, rechts neben dem Zähler).
        self.btn_autostart_reset = QPushButton(tr("dashboard_autostart_reset"))
        self.btn_autostart_reset.setStyleSheet("""
            QPushButton { background-color: #434c5e; color: #eceff4; border: none; font-weight: bold; border-radius: 4px; padding: 4px 12px; }
            QPushButton:hover { background-color: #5e81ac; }
        """)

        # Besen-Button: laufende Autostart-Apps sofort beenden (Clean-Up).
        self.btn_autostart_kill = QPushButton(tr("dashboard_autostart_kill"))
        self.btn_autostart_kill.setToolTip(tr("autostart_kill_tip"))
        self.btn_autostart_kill.setStyleSheet("""
            QPushButton { background-color: #bf616a; color: #eceff4; border: none; font-weight: bold; border-radius: 4px; padding: 4px 12px; }
            QPushButton:hover { background-color: #d08770; }
        """)

        # Programme von Hand starten — zum Testen, ohne Headset (Gegenstueck
        # zu „Apps schliessen“, steht direkt daneben). Neutral wie „Timer
        # zuruecksetzen“: im Alltag selten gebraucht. Ausgegraut ohne Programme.
        self.btn_autostart_start = QPushButton(tr("dashboard_autostart_start"))
        self.btn_autostart_start.setToolTip(tr("autostart_start_tip"))
        self.btn_autostart_start.setCursor(Qt.PointingHandCursor)
        self.btn_autostart_start.setStyleSheet("""
            QPushButton { background-color: #434c5e; color: #eceff4; border: none; font-weight: bold; border-radius: 4px; padding: 4px 12px; }
            QPushButton:hover { background-color: #5e81ac; }
            QPushButton:disabled { background-color: #3b4252; color: #4c566a; }
        """)
        count_row.addWidget(self.btn_autostart_reset)
        count_row.addWidget(self.btn_autostart_start)
        count_row.addWidget(self.btn_autostart_kill)

        # Das Dashboard zeigt nur den festen VR-Autostart (startet beim
        # Headset-Verbinden). Die Autostart-PROFILE (Bedingung „Spiel laeuft“)
        # liegen im Streaming-Tab — siehe core/tabs/autostart_profiles_mixin.py.
        vr_page = QWidget()
        vr_layout = QVBoxLayout(vr_page)
        vr_layout.setContentsMargins(0, 0, 0, 0)
        vr_layout.addLayout(count_row)

        self.autostart_container = QWidget()
        self.autostart_container_layout = QVBoxLayout(self.autostart_container)
        self.autostart_container_layout.setContentsMargins(0, 0, 0, 0)
        self.autostart_container_layout.setSpacing(6)
        vr_layout.addWidget(self.autostart_container)

        autostart_layout.addWidget(vr_page)
        from ui.collapsible import CollapsibleHeader
        self.autostart_header = CollapsibleHeader("dashboard_autostart", vr_page)
        header_row = QHBoxLayout()
        header_row.setSpacing(4)
        header_row.addWidget(self.autostart_header)
        header_row.addWidget(self._info_button(lambda: tr("autostart_info")))
        header_row.addStretch()
        autostart_layout.insertLayout(0, header_row)
        # Einmaliger Hinweis, siehe _show_autostart_notice_once.
        self.lbl_autostart_notice = QLabel(tr("autostart_disconnect_notice"))
        self.lbl_autostart_notice.setWordWrap(True)
        self.lbl_autostart_notice.setStyleSheet("color:#ebcb8b; font-size:11px;")
        self.lbl_autostart_notice.setVisible(False)
        autostart_layout.insertWidget(1, self.lbl_autostart_notice)
        self._autostart_count = 0
        self.update_autostart_header(0)
        layout.addWidget(self.autostart_group)

        # --- Gekoppelte Headsets ------------------------------------------
        # Hier steht auch der USB-Zustand: haengt eine erkannte Brille am
        # Kabel, bekommt ihr Eintrag in der Liste ein "· USB" angehaengt.
        # Eine eigene Ampel-Zeile unter "Automatisch per USB verbinden" gab
        # es frueher — sie hat viel Platz fuer eine Information gebraucht,
        # die hier direkt am Geraet steht. Uebrig bleibt die Statuszeile
        # unten, und die zeigt sich NUR, wenn es etwas zu sagen gibt
        # (Kabel steckt, aber USB-Debugging fehlt o. ae.).
        self.headset_group = QGroupBox(tr("dashboard_headsets"))
        headset_box = QVBoxLayout(self.headset_group)
        headset_box.setContentsMargins(9, 9, 9, 9)
        headset_box.setSpacing(6)
        headset_row = QWidget()
        headset_layout = QHBoxLayout(headset_row)
        headset_layout.setContentsMargins(0, 0, 0, 0)

        self.list_headsets = QListWidget()
        self.list_headsets.setMinimumHeight(80)
        self.list_headsets.setStyleSheet("""
            QListWidget { background-color: #1e222a; color: #d8dee9; border: 1px solid #3b4252; border-radius: 4px; }
            QListWidget::item { padding: 6px; border-bottom: 1px solid #2e3440; }
            QListWidget::item:selected { background-color: #3b4252; color: #bf616a; font-weight: bold; }
        """)

        right_btn_layout = QVBoxLayout()

        # "Verbinden" steht ganz oben, weil es die haeufigste Handlung ist.
        # Aktiv wird er nur, wenn eine Brille per adb erreichbar IST und der
        # Server laeuft — main.py._update_connect_button() entscheidet das.
        # Startzustand deshalb: aus. Ein Knopf, der sichtbar nichts tut, ist
        # schlimmer als keiner.
        self.btn_connect_headset = QPushButton(tr("dashboard_connect_btn"))
        self.btn_connect_headset.setEnabled(False)
        self.btn_connect_headset.setToolTip(tr("dashboard_connect_tip"))
        self.btn_connect_headset.setStyleSheet("""
            QPushButton { background-color: #a3be8c; border: none; color: #2e3440;
                          font-weight: bold; }
            QPushButton:hover { background-color: #b9d0a4; }
            QPushButton:disabled { background-color: #3b4252; color: #4c566a; }
        """)

        self.btn_refresh_list = QPushButton(tr("dashboard_list_btn"))
        self.btn_remove_headset = QPushButton(tr("dashboard_remove_btn"))
        self.btn_remove_headset.setStyleSheet("QPushButton { background-color: #bf616a; border: none; color: white; font-weight: bold; } QPushButton:hover { background-color: #d08770; }")
        self.btn_disconnect_headset = QPushButton(tr("dashboard_disconnect"))
        self.btn_disconnect_headset.setStyleSheet("QPushButton { background-color: #d08770; border: none; color: white; font-weight: bold; } QPushButton:hover { background-color: #ebcb8b; color: #2e3440; }")

        right_btn_layout.addWidget(self.btn_connect_headset)
        right_btn_layout.addWidget(self.btn_refresh_list)
        right_btn_layout.addWidget(self.btn_remove_headset)
        right_btn_layout.addWidget(self.btn_disconnect_headset)
        right_btn_layout.addStretch()

        headset_layout.addWidget(self.list_headsets, 75)
        headset_layout.addLayout(right_btn_layout, 25)
        headset_box.addWidget(headset_row)

        # Kompakte USB-Statuszeile: standardmaessig unsichtbar.
        usb_state_row = QHBoxLayout()
        usb_state_row.setContentsMargins(0, 0, 0, 0)
        self.lbl_usb_led = QLabel("●")
        self.lbl_usb_led.setStyleSheet("color:#4c566a; font-size:14px;")
        self.lbl_usb_state = QLabel("")
        self.lbl_usb_state.setWordWrap(True)
        self.lbl_usb_state.setStyleSheet("color:#d8dee9; font-size:11px;")
        # Reparatur-Knopf direkt in der Statuszeile: er erscheint nur, wenn
        # adb klemmt (main.py._render_usb_state entscheidet das). Ein
        # dauerhaft sichtbarer Knopf "adb reparieren" wuerde suggerieren,
        # dass regelmaessig etwas zu reparieren ist.
        self.btn_usb_repair = QPushButton(tr("adb_fix_btn"))
        self.btn_usb_repair.setVisible(False)
        self.btn_usb_repair.setToolTip(tr("adb_fix_tip"))
        self.btn_usb_repair.setStyleSheet("""
            QPushButton { background-color: #5e81ac; color: white; border: none;
                          padding: 3px 10px; border-radius: 4px; font-size: 11px; }
            QPushButton:hover { background-color: #81a1c1; }
            QPushButton:disabled { background-color: #3b4252; color: #4c566a; }
        """)

        usb_state_row.addWidget(self.lbl_usb_led)
        usb_state_row.addWidget(self.lbl_usb_state, 1)
        usb_state_row.addWidget(self.btn_usb_repair)
        self.usb_state_widget = QWidget()
        self.usb_state_widget.setLayout(usb_state_row)
        self.usb_state_widget.setVisible(False)
        headset_box.addWidget(self.usb_state_widget)

        layout.addWidget(self.headset_group)

        layout.addStretch()

    def setup_streaming_tab(self):
        # Beibehalten der Methode für Abwärtskompatibilität, falls von extern aufgerufen,
        # aber leer gelassen oder nicht in setupUi ausgeführt, damit main.py das Layout setzen kann.
        pass

    def setup_games_tab(self):
        """
        Games-Tab: oben "Spiele scannen"-Button + kleines (i) für die
        Anleitung (Proton-Version/Startparameter in Steam ändern), darunter
        ALLE erkannten VR-Spiele als kompakte Kacheln in zwei Sektionen:
        "Getestete VR-Spiele" (kuratierte Profile) und "Ungetestete
        VR-Spiele" (automatische Proton-Empfehlung). Klick auf eine Kachel
        klappt das Detail-Panel INLINE direkt unter der Kachel-Reihe auf
        (klebt am Spiel, keine Listenverschiebung ans Seitenende). Kacheln
        und Panels baut main.py dynamisch in games_grid_tested /
        games_grid_untested.
        """
        from PySide6.QtWidgets import QScrollArea

        outer = QVBoxLayout(self.tab_games)
        outer.setContentsMargins(0, 0, 0, 0)

        scroll = QScrollArea(self.tab_games)
        scroll.setWidgetResizable(True)
        scroll.setStyleSheet("QScrollArea { border: none; background: transparent; }")
        outer.addWidget(scroll)

        container = QWidget()
        scroll.setWidget(container)
        layout = QVBoxLayout(container)
        layout.setContentsMargins(20, 20, 20, 20)
        layout.setSpacing(14)

        # --- Kopfzeile: Titel + Scan-Button + Info (i) ---
        head_row = QHBoxLayout()
        head_row.setSpacing(10)

        self.lbl_games_title = QLabel(tr("games_title"))
        self.lbl_games_title.setStyleSheet("font-size: 18px; font-weight: bold;")
        head_row.addWidget(self.lbl_games_title)
        head_row.addStretch()

        # games.json-Version + Update-Button (Button nur sichtbar, wenn eine
        # neuere Spiele-DB auf GitHub liegt — main.py prüft das im Hintergrund).
        self.lbl_games_db_ver = QLabel("")
        self.lbl_games_db_ver.setStyleSheet("color: #7b88a1; font-size: 11px;")
        head_row.addWidget(self.lbl_games_db_ver)

        self.btn_games_db_update = QPushButton(tr("games_db_update_btn"))
        self.btn_games_db_update.setCursor(Qt.PointingHandCursor)
        self.btn_games_db_update.setVisible(False)
        self.btn_games_db_update.setStyleSheet("""
            QPushButton { background-color: #a3be8c; color: #2e3440; border: none;
                          font-weight: bold; padding: 6px 12px; border-radius: 6px; font-size: 11px; }
            QPushButton:hover { background-color: #b6d0a0; }
            QPushButton:disabled { background-color: #3b4252; color: #7b88a1; }
        """)
        head_row.addWidget(self.btn_games_db_update)

        # "+ Spiel hinzufügen": das Ventil neben der automatischen Erkennung.
        # Die richtet sich nach Steams VR-Kennzeichnung und ist bewusst
        # streng — was dort fehlt (Beta-Zweige, nachgerüsteter VR-Modus,
        # alles außerhalb von Steam), trägt der Nutzer hier selbst ein.
        self.btn_games_add = QPushButton(tr("games_add_btn"))
        self.btn_games_add.setCursor(Qt.PointingHandCursor)
        self.btn_games_add.setToolTip(tr("games_add_tip"))
        self.btn_games_add.setStyleSheet("""
            QPushButton { background-color: #2e3440; color: #d8dee9; border: 1px solid #4c566a;
                          font-weight: bold; padding: 8px 14px; border-radius: 6px; font-size: 12px; }
            QPushButton:hover { background-color: #3b4252; border-color: #88c0d0; color: #eceff4; }
        """)
        head_row.addWidget(self.btn_games_add)

        self.btn_games_scan = QPushButton(tr("games_scan_btn"))
        self.btn_games_scan.setCursor(Qt.PointingHandCursor)
        self.btn_games_scan.setStyleSheet("""
            QPushButton { background-color: #5e81ac; color: white; border: none;
                          font-weight: bold; padding: 8px 16px; border-radius: 6px; font-size: 12px; }
            QPushButton:hover { background-color: #81a1c1; }
            QPushButton:disabled { background-color: #3b4252; color: #7b88a1; }
        """)
        head_row.addWidget(self.btn_games_scan)

        # Kleines rundes (i): erklärt, WO man in Steam Proton-Version und
        # Startparameter einträgt — Handler in main.py (show_games_info).
        self.btn_games_info = QPushButton("i")
        self.btn_games_info.setCursor(Qt.PointingHandCursor)
        self.btn_games_info.setFixedSize(28, 28)
        self.btn_games_info.setToolTip(tr("games_info_tooltip"))
        self.btn_games_info.setStyleSheet("""
            QPushButton { background-color: #2e3440; color: #88c0d0; border: 1px solid #4c566a;
                          font-weight: bold; font-size: 15px; padding: 0px; margin: 0px;
                          border-radius: 14px; }
            QPushButton:hover { background-color: #3b4252; border-color: #88c0d0; color: #eceff4; }
        """)
        head_row.addWidget(self.btn_games_info)
        layout.addLayout(head_row)

        # --- Untertitel + Statuszeile ("Scanne ...", "N Spiele gefunden") ---
        self.lbl_games_subtitle = QLabel(tr("games_subtitle"))
        self.lbl_games_subtitle.setStyleSheet("color: #d8dee9; font-size: 12px;")
        self.lbl_games_subtitle.setWordWrap(True)
        sub_row = QHBoxLayout()
        sub_text = QVBoxLayout()
        sub_text.addWidget(self.lbl_games_subtitle)
        sub_row.addLayout(sub_text, 1)

        self.lbl_games_hint = QLabel(tr("games_click_hint"))
        self.lbl_games_hint.setStyleSheet("color: #7b88a1; font-size: 11px; font-style: italic;")
        self.lbl_games_hint.setWordWrap(True)
        sub_text.addWidget(self.lbl_games_hint)

        # Proton-Reste deinstallierter Spiele: öffnet YC-cleanup im Terminal.
        # Unter der Kopfzeile, weil die bei schmalem Fenster schon voll ist.
        self.btn_games_cleanup = QPushButton(tr("games_cleanup_btn"))
        self.btn_games_cleanup.setCursor(Qt.PointingHandCursor)
        self.btn_games_cleanup.setToolTip(tr("games_cleanup_tip"))
        self.btn_games_cleanup.setStyleSheet("""
            QPushButton { background-color: #2e3440; color: #d8dee9; border: 1px solid #4c566a;
                          font-weight: bold; padding: 8px 14px; border-radius: 6px; font-size: 12px; }
            QPushButton:hover { background-color: #3b4252; border-color: #88c0d0; color: #eceff4; }
        """)
        sub_row.addWidget(self.btn_games_cleanup, 0, Qt.AlignTop)
        layout.addLayout(sub_row)

        self.lbl_games_status = QLabel("")
        self.lbl_games_status.setStyleSheet("color: #88c0d0; font-size: 12px; font-weight: bold;")
        self.lbl_games_status.setWordWrap(True)
        layout.addWidget(self.lbl_games_status)

        # --- Zwei Kachel-Sektionen untereinander:
        #     1) Getestete VR-Spiele (kuratierte Profile in core/games.py)
        #     2) Ungetestete VR-Spiele (automatische Proton-Empfehlung)
        #     Jedes Spiel ist ein kompaktes Viereck (Cover + Name); Klick
        #     klappt darunter die Detail-Sektion auf (Akkordeon). Kacheln
        #     und Details baut main.py dynamisch. Die Überschriften blendet
        #     main.py aus, wenn eine Sektion leer ist. ---

        self.lbl_games_tested_header = QLabel(tr("games_section_tested"))
        self.lbl_games_tested_header.setStyleSheet(
            "color: #a3be8c; font-size: 13px; font-weight: bold; margin-top: 4px;")
        self.lbl_games_tested_header.setVisible(False)
        layout.addWidget(self.lbl_games_tested_header)

        self.games_grid_tested = QGridLayout()
        self.games_grid_tested.setSpacing(12)
        self.games_grid_tested.setAlignment(Qt.AlignLeft | Qt.AlignTop)
        layout.addLayout(self.games_grid_tested)

        self.lbl_games_untested_header = QLabel(tr("games_section_untested"))
        self.lbl_games_untested_header.setStyleSheet(
            "color: #ebcb8b; font-size: 13px; font-weight: bold; margin-top: 10px;")
        self.lbl_games_untested_header.setVisible(False)
        layout.addWidget(self.lbl_games_untested_header)

        self.games_grid_untested = QGridLayout()
        self.games_grid_untested.setSpacing(12)
        self.games_grid_untested.setAlignment(Qt.AlignLeft | Qt.AlignTop)
        layout.addLayout(self.games_grid_untested)

        # --- Sektion 3: eigene Spiele (alles, was nicht über Steam läuft) ---
        # Eigener Abschnitt statt Einsortieren in "Ungetestet": diese Einträge
        # haben keine AppID, kein Proton und keine Steam-Startparameter. Sie
        # in dieselbe Sektion zu mischen hieße, überall Sonderfälle in der
        # Anzeige zu haben — und der Nutzer sähe nicht, warum ein Spiel kein
        # Proton-Panel hat.
        self.lbl_games_local_header = QLabel(tr("games_section_local"))
        self.lbl_games_local_header.setStyleSheet(
            "color: #88c0d0; font-size: 13px; font-weight: bold; margin-top: 10px;")
        self.lbl_games_local_header.setVisible(False)
        layout.addWidget(self.lbl_games_local_header)

        self.games_grid_local = QGridLayout()
        self.games_grid_local.setSpacing(12)
        self.games_grid_local.setAlignment(Qt.AlignLeft | Qt.AlignTop)
        layout.addLayout(self.games_grid_local)

        # HINWEIS: Das Detail-Panel ist KEIN globales Element mehr — main.py
        # setzt es inline direkt unter die Reihe der angeklickten Kachel
        # (in games_grid_tested / games_grid_untested: Kacheln auf geraden
        # Grid-Zeilen, Panels auf den ungeraden dazwischen).

        layout.addStretch()

    # ==================================================================
    #  Settings-Tab — kompaktes Dashboard mit Sub-Tabs
    #
    #  Aufbau nach UI/UX-Überarbeitung:
    #    * Sub-Tab-Navigation (QTabWidget) statt einer langen Scroll-Liste:
    #        General & Updates | Design | VR & OpenXR | Audio | Advanced / System
    #    * Lange Erklärungstexte liegen NICHT mehr dauerhaft im Layout, sondern
    #      hinter einem (ⓘ)-Info-Icon neben der Sektionsüberschrift
    #      (Tooltip beim Hovern, Popover beim Klicken).
    #    * 2-Spalten-Zeilen: Titel + Info links, Action-Buttons rechts.
    #    * Kurze Statuszeilen (Status: OK …) bleiben sichtbar.
    #
    #  WICHTIG: Die konkreten Widget-Namen (btn_*, lbl_*_status, combo_mic_source,
    #  killcmd_rows/-container, openxr_manual_widget, txt_openxr_*) bleiben exakt
    #  erhalten — die gesamte Logik in main.py hängt daran und bleibt unverändert.
    # ==================================================================

    # ---- Wiederverwendbare Button-Styles (Nord) ----
    _CSS_PRIMARY = ("QPushButton { background-color:#5e81ac; color:white; border:none;"
                    " font-weight:bold; padding:8px 16px; border-radius:6px; font-size:12px; }"
                    " QPushButton:hover { background-color:#81a1c1; }"
                    " QPushButton:disabled { background-color:#3b4252; color:#7b88a1; }")
    _CSS_SECONDARY = ("QPushButton { background-color:#2e3440; color:#eceff4; border:1px solid #4c566a;"
                      " font-weight:bold; padding:8px 16px; border-radius:6px; font-size:12px; }"
                      " QPushButton:hover { background-color:#3b4252; border-color:#5e81ac; }"
                      " QPushButton:disabled { background-color:#3b4252; color:#7b88a1; }")
    _CSS_DANGER = ("QPushButton { background-color:#2e3440; color:#eceff4; border:1px solid #4c566a;"
                   " font-weight:bold; padding:8px 16px; border-radius:6px; font-size:12px; }"
                   " QPushButton:hover { background-color:#bf616a; border-color:#bf616a; color:white; }"
                   " QPushButton:disabled { background-color:#3b4252; color:#7b88a1; }")

    # Firewall-Knopf im Dashboard. Der linke Innenabstand ist kein Geschmack,
    # sondern noetig: dort sitzt das (ⓘ) im Knopf (siehe ButtonWithInfo).
    # Beide Zustaende muessen ihn haben, sonst rutscht die Beschriftung nach
    # dem Umschalten auf "erledigt" unter das Symbol.
    _CSS_FIREWALL_IDLE = (
        "QPushButton { background-color:#4c566a; color:#eceff4; border:none;"
        f" font-weight:bold; border-radius:4px; padding:6px 12px 6px {ButtonWithInfo.PADDING_LEFT}px; }}"
        " QPushButton:hover { background-color:#5e81ac; }")
    _CSS_FIREWALL_DONE = (
        "QPushButton { background-color:#a3be8c; color:#2e3440; border:none;"
        f" font-weight:bold; border-radius:4px; padding:6px 12px 6px {ButtonWithInfo.PADDING_LEFT}px;"
        " margin-top:5px; }")
    # Das (ⓘ) im Knopf braucht auf dem gruenen "erledigt"-Grund eine dunkle
    # Farbe, sonst steht Hellgrau auf Hellgruen. Stand vorher als Literal in
    # _mark_firewall_done; seit es zwei solche Knoepfe gibt (Firewall,
    # Netzwerkpuffer), liegt es hier bei den anderen Stilen.
    _CSS_INFO_ON_DONE = (
        "QToolButton { color:#2e3440; background:transparent; border:none;"
        " font-size:14px; padding:0; }"
        " QToolButton:hover { color:#3b4252; }")
    # Ruhezustand des (ⓘ), wie in _info_button(). Gebraucht, wenn ein Knopf
    # von "erledigt" wieder zurueck auf Ruhe geht (WLAN-Energiesparen).
    _CSS_INFO_IDLE = (
        "QToolButton { color:#7b88a1; background:transparent; border:none;"
        " font-size:14px; padding:0 2px; }"
        " QToolButton:hover { color:#88c0d0; }")

    def _settings_card(self):
        """Eine Karte (QFrame) im Nord-Card-Look. Gibt (frame, vbox) zurück."""
        card = QFrame()
        # Selektor mit Objektnamen statt schlichtem 'QFrame': QLabel erbt von
        # QFrame, ein blankes 'QFrame { ... }' faerbt also JEDES Label in der
        # Karte mit. Bei deckender Farbe faellt das nicht auf — sobald die
        # Karte fuer ein Hintergrundbild halbdurchsichtig wird, malt jedes
        # Label die Farbe ein zweites Mal darueber und steht als dunkler
        # Kasten im Bild.
        card.setObjectName("ykcard")
        card.setStyleSheet("QFrame#ykcard { background-color:#21252b; border-radius:10px; }")
        v = QVBoxLayout(card)
        v.setContentsMargins(16, 14, 16, 14)
        v.setSpacing(10)
        return card, v

    def _info_button(self, tooltip_fn):
        """Ein (ⓘ)-Symbol, dessen langer Erklaertext im Tooltip steckt.

        Beim Ueberfahren erscheint der gewohnte Tooltip. Beim KLICK oeffnet
        sich stattdessen ein Popover, das stehen bleibt — nur so sind Links
        im Text erreichbar. Vorher schloss sich der Tooltip auf dem Weg zum
        Link (auf GitHub gemeldet, siehe ui/info_popover.py).

        Der Knopf wird in self._settings_info vermerkt, damit retranslate_ui()
        seinen Text bei einem Sprachwechsel neu setzen kann.
        """
        info = QToolButton()
        info.setText("\u24d8")  # ⓘ
        info.setCursor(Qt.PointingHandCursor)
        info.setToolTip(tooltip_fn())
        info.setStyleSheet(
            "QToolButton { color:#7b88a1; background:transparent; border:none;"
            " font-size:14px; padding:0 2px; }"
            " QToolButton:hover { color:#88c0d0; }")

        def _show(_checked=False, b=info):
            from ui.info_popover import show_info_popover
            show_info_popover(b, b.toolTip())

        info.clicked.connect(_show)
        if not hasattr(self, "_settings_info"):
            self._settings_info = []
        self._settings_info.append((info, tooltip_fn))
        return info

    def _settings_header(self, title_key, tooltip_fn=None):
        """Sektionskopf: fetter Titel + optionales (ⓘ)-Info-Icon.

        Der lange Erklärungstext steckt NUR im Tooltip/Popover, nicht im Layout.
        Rückgabe: (row_layout, title_label, info_button_or_None). Der Aufrufer
        kann Action-Widgets an row_layout anhängen — sie landen rechts (2-Spalten).
        """
        row = QHBoxLayout()
        row.setSpacing(6)
        lbl = QLabel(tr(title_key))
        lbl.setStyleSheet("color:#eceff4; font-size:13px; font-weight:bold;")
        row.addWidget(lbl)

        info = None
        if tooltip_fn is not None:
            info = self._info_button(tooltip_fn)
            row.addWidget(info)

        row.addStretch()
        self._settings_headers.append((lbl, title_key))
        return row, lbl, info

    def _settings_new_page(self, top_gap=0):
        """Scrollbare Sub-Tab-Seite. Gibt (scrollarea, content_vbox) zurück.

        top_gap: fester Abstand (px) zwischen Reiterleiste und Scrollbereich.
        Anders als der obere Innenrand des Inhalts scrollt er NICHT mit —
        hochgescrollte Karten verschwinden also mit etwas Luft unter den
        Reitern, statt direkt an ihrer Unterkante zu kleben.
        """
        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setStyleSheet("QScrollArea { border:none; background:transparent; }")
        if top_gap:
            scroll.setViewportMargins(0, top_gap, 0, 0)
        page = QWidget()
        scroll.setWidget(page)
        v = QVBoxLayout(page)
        v.setContentsMargins(2, 0 if top_gap else 6, 6, 6)
        v.setSpacing(14)
        return scroll, v

    def setup_settings_tab(self):
        from ui.advanced_panel import AdvancedBox

        # Merklisten fürs Retranslaten (Sektionsköpfe + Info-Tooltips)
        self._settings_headers = []   # [(QLabel, title_key), ...]
        # NICHT neu anlegen: der Dashboard-Tab wird vorher aufgebaut und hat
        # seinen Firewall-(ⓘ) bereits eingetragen. Ein '= []' hier wuerde ihn
        # aus der Liste werfen — er bliebe beim Sprachwechsel englisch.
        self._settings_info = getattr(self, "_settings_info", [])

        outer = QVBoxLayout(self.tab_settings)
        outer.setContentsMargins(20, 20, 20, 10)
        outer.setSpacing(12)

        self.lbl_settings_title = QLabel(tr("settings_title"))
        self.lbl_settings_title.setStyleSheet("font-size:18px; font-weight:bold; margin-bottom:2px;")
        outer.addWidget(self.lbl_settings_title)

        # ---- Sub-Tab-Navigation ----
        self.settings_subtabs = QTabWidget()
        # Die Flaeche der Sub-Tabs bleibt durchsichtig statt eigener Farbe.
        # Sichtbar aendert das nichts — dahinter liegt der Seitenstapel in
        # exakt derselben Farbe. Es ist aber die Voraussetzung dafuer, dass ein
        # Hintergrundbild hier ueberhaupt durchscheinen KANN: eine eigene
        # Hintergrundfarbe am Widget schlaegt jede Regel von weiter oben.
        self.settings_subtabs.setStyleSheet("""
            QTabWidget::pane { border:none; background:transparent; top:-1px; }
            QTabBar { qproperty-drawBase:0; }
            QTabBar::tab {
                background:#21252b; color:#7b88a1; padding:8px 18px;
                border-radius:6px; margin-right:6px; font-size:12px; font-weight:bold;
            }
            QTabBar::tab:selected { background:#5e81ac; color:white; }
            QTabBar::tab:hover:!selected { background:#2e3440; color:#d8dee9; }
        """)
        outer.addWidget(self.settings_subtabs)

        # ==============================================================
        #  SEITE 1 — General & Updates
        # ==============================================================
        page_gen, gen_v = self._settings_new_page()

        # -- Sprache --
        # Ganz oben: wer die Sprache nicht versteht, soll sie sofort finden.
        # Die Liste kommt aus locales/*.json (Anzeigename = "language_name"),
        # eine neue Sprache braucht also keine Code-Aenderung.
        from translations import TRANSLATIONS
        card, cv = self._settings_card()
        head, _, _ = self._settings_header("language_group", lambda: tr("language_desc"))
        self.combo_language = QComboBox()
        self.combo_language.setMinimumWidth(200)
        langs = sorted(TRANSLATIONS.items(),
                       key=lambda kv: (kv[0] != "en", kv[1].get("language_name", kv[0]).lower()))
        for code, texts in langs:
            self.combo_language.addItem(texts.get("language_name", code), code)
        head.addWidget(self.combo_language)
        cv.addLayout(head)
        gen_v.addWidget(card)

        # -- Community & Updates --
        card, cv = self._settings_card()
        head, _, _ = self._settings_header("community_group")
        self.btn_community_check = QPushButton(tr("community_check_btn"))
        self.btn_community_check.setCursor(Qt.PointingHandCursor)
        self.btn_community_check.setStyleSheet(self._CSS_PRIMARY)
        self.btn_community_discord = QPushButton(tr("community_discord_btn"))
        self.btn_community_discord.setCursor(Qt.PointingHandCursor)
        self.btn_community_discord.setStyleSheet(self._CSS_SECONDARY)
        self.btn_community_donate = QPushButton(tr("community_donate_btn"))
        self.btn_community_donate.setCursor(Qt.PointingHandCursor)
        self.btn_community_donate.setStyleSheet(self._CSS_DANGER)
        # Zweite Reihe: Changelog und Highlights stehen genau unter "Nach
        # Updates suchen" und "Discord". Ein Raster statt zweier Zeilen, damit
        # die Knoepfe spaltenweise gleich breit sind und nicht je nach
        # Beschriftung versetzt stehen.
        self.btn_changelog = QPushButton(tr("changelog_btn"))
        self.btn_changelog.setCursor(Qt.PointingHandCursor)
        self.btn_changelog.setToolTip(tr("changelog_tip"))
        self.btn_changelog.setStyleSheet(self._CSS_SECONDARY)
        self.btn_highlights = QPushButton(tr("highlights_btn"))
        self.btn_highlights.setCursor(Qt.PointingHandCursor)
        self.btn_highlights.setToolTip(tr("highlights_tip"))
        self.btn_highlights.setStyleSheet(self._CSS_SECONDARY)
        community_grid = QGridLayout()
        community_grid.setHorizontalSpacing(6)
        community_grid.setVerticalSpacing(6)
        community_grid.addWidget(self.btn_community_check, 0, 0)
        community_grid.addWidget(self.btn_community_discord, 0, 1)
        community_grid.addWidget(self.btn_community_donate, 0, 2)
        community_grid.addWidget(self.btn_changelog, 1, 0)
        community_grid.addWidget(self.btn_highlights, 1, 1)
        # Tour durch die App jederzeit erneut starten (kommt sonst nur einmal).
        self.btn_tour = QPushButton(tr("tour_btn"))
        self.btn_tour.setCursor(Qt.PointingHandCursor)
        self.btn_tour.setToolTip(tr("tour_btn_tip"))
        self.btn_tour.setStyleSheet(self._CSS_SECONDARY)
        community_grid.addWidget(self.btn_tour, 1, 2)
        head.addLayout(community_grid)
        cv.addLayout(head)
        self.lbl_community_version = QLabel("")
        self.lbl_community_version.setStyleSheet("color:#7b88a1; font-size:11px;")
        cv.addWidget(self.lbl_community_version)
        cv.addWidget(AdvancedBox("update_check"))
        gen_v.addWidget(card)

        # -- Diagnose / Logdatei --
        # Beim Start ueber das Desktop-Symbol gibt es keine Konsole. Ohne diese
        # Knoepfe muesste ein Nutzer im Supportfall wissen, wo
        # ~/.cache/yakuda-connect/app.log liegt — die wenigsten wissen das.
        card, cv = self._settings_card()
        head, _, _ = self._settings_header("diag_title")
        self.btn_log_open = QPushButton(tr("diag_open_btn"))
        self.btn_log_open.setCursor(Qt.PointingHandCursor)
        self.btn_log_open.setStyleSheet(self._CSS_PRIMARY)
        self.btn_log_copy = QPushButton(tr("diag_copy_btn"))
        self.btn_log_copy.setCursor(Qt.PointingHandCursor)
        self.btn_log_copy.setStyleSheet(self._CSS_SECONDARY)
        # Speichern: Kopieren reicht nicht immer — ein langes Log passt in
        # keine Discord-Nachricht, und im Fehlerfall soll man die Datei
        # anhaengen koennen, ohne zu wissen, wo ~/.cache liegt. Gespeichert
        # wird ein Bericht aus Log + Systemangaben (siehe main.py).
        self.btn_log_save = QPushButton(tr("diag_save_btn"))
        self.btn_log_save.setCursor(Qt.PointingHandCursor)
        self.btn_log_save.setStyleSheet(self._CSS_SECONDARY)
        # Diagnose kopieren: derselbe Bericht wie beim Speichern, aber direkt
        # in der Zwischenablage. Fuer den Regelfall "jemand fragt im Chat,
        # welche Versionen du hast" ist eine Datei zu umstaendlich.
        self.btn_diag_copy = QPushButton(tr("diag_report_btn"))
        self.btn_diag_copy.setCursor(Qt.PointingHandCursor)
        self.btn_diag_copy.setStyleSheet(self._CSS_SECONDARY)
        head.addWidget(self.btn_log_open)
        head.addWidget(self.btn_log_copy)
        head.addWidget(self.btn_diag_copy)
        head.addWidget(self.btn_log_save)
        cv.addLayout(head)
        self.lbl_log_hint = QLabel(tr("diag_hint"))
        self.lbl_log_hint.setWordWrap(True)
        self.lbl_log_hint.setStyleSheet("color:#7b88a1; font-size:11px;")
        cv.addWidget(self.lbl_log_hint)
        cv.addWidget(AdvancedBox("diagnostics"))
        gen_v.addWidget(card)

        # -- App-Profile --
        card, cv = self._settings_card()
        head, _, _ = self._settings_header("app_profiles_group", lambda: tr("app_profiles_desc"))
        cv.addLayout(head)
        self.lbl_app_profiles_hint = QLabel(tr("app_profiles_hint"))
        self.lbl_app_profiles_hint.setWordWrap(True)
        self.lbl_app_profiles_hint.setStyleSheet("color:#7b88a1; font-size:11px;")
        cv.addWidget(self.lbl_app_profiles_hint)
        self.app_profile_buttons = {}
        for row_keys in (("open", "rename", "copy", "delete"), ("export", "import")):
            row = QHBoxLayout()
            row.setSpacing(8)
            for key in row_keys:
                btn = QPushButton(tr(f"app_profiles_btn_{key}"))
                btn.setCursor(Qt.PointingHandCursor)
                btn.setStyleSheet(self._CSS_DANGER if key == "delete" else self._CSS_SECONDARY)
                self.app_profile_buttons[key] = btn
                row.addWidget(btn)
            row.addStretch()
            cv.addLayout(row)
        autosave_row = QHBoxLayout()
        self.toggle_app_profile_autosave = ToggleSwitch()
        self.lbl_app_profile_autosave = QLabel(tr("app_profiles_autosave"))
        self.lbl_app_profile_autosave.setWordWrap(True)
        autosave_row.addWidget(self.toggle_app_profile_autosave, 0, Qt.AlignVCenter)
        autosave_row.addWidget(self.lbl_app_profile_autosave, 1)
        cv.addLayout(autosave_row)
        gen_v.addWidget(card)

        # -- Backup --
        card, cv = self._settings_card()
        head, _, _ = self._settings_header("backup_title")
        self.btn_vr_backup = QPushButton(tr("backup_create_btn"))
        self.btn_vr_backup.setCursor(Qt.PointingHandCursor)
        self.btn_vr_backup.setStyleSheet(self._CSS_PRIMARY)
        self.btn_vr_restore = QPushButton(tr("backup_restore_btn"))
        self.btn_vr_restore.setCursor(Qt.PointingHandCursor)
        self.btn_vr_restore.setStyleSheet(self._CSS_SECONDARY)
        self.btn_vr_restore_github = QPushButton(tr("backup_sync_github_btn"))
        self.btn_vr_restore_github.setCursor(Qt.PointingHandCursor)
        self.btn_vr_restore_github.setToolTip(tr("backup_sync_github_tip"))
        self.btn_vr_restore_github.setStyleSheet(self._CSS_SECONDARY)
        head.addWidget(self.btn_vr_backup)
        head.addWidget(self.btn_vr_restore)
        head.addWidget(self.btn_vr_restore_github)
        cv.addLayout(head)
        cv.addWidget(AdvancedBox("backup_create"))
        cv.addWidget(AdvancedBox("backup_restore"))
        gen_v.addWidget(card)

        gen_v.addStretch()
        self.settings_subtabs.addTab(page_gen, tr_amp("settings_sub_general"))

        # ==============================================================
        #  SEITE 2 — Design
        # ==============================================================
        # Eigene Seite statt einer weiteren Karte unter "Allgemein": die
        # Themenkacheln brauchen Platz, und wer am Aussehen schraubt, will
        # dabei nicht durch Netzwerk- und Update-Einstellungen scrollen.
        from ui.customization_widget import CustomizationWidget
        page_design, design_v = self._settings_new_page()
        card, cv = self._settings_card()
        head, _, _ = self._settings_header("design_group", lambda: tr("design_desc"))
        cv.addLayout(head)
        self.customization_widget = CustomizationWidget()
        cv.addWidget(self.customization_widget)
        design_v.addWidget(card)
        design_v.addStretch()
        self.settings_subtabs.addTab(page_design, tr("settings_sub_design"))

        # ==============================================================
        #  SEITE 3 — VR & OpenXR
        # ==============================================================
        page_vr, vr_v = self._settings_new_page()

        # -- WayVR Design --
        card, cv = self._settings_card()
        head, _, _ = self._settings_header("wayvr_group", lambda: tr("wayvr_desc"))
        self.btn_wayvr_install = QPushButton(tr("wayvr_install_btn"))
        self.btn_wayvr_install.setCursor(Qt.PointingHandCursor)
        self.btn_wayvr_install.setStyleSheet(self._CSS_PRIMARY)
        self.btn_wayvr_reset = QPushButton(tr("wayvr_reset_btn"))
        self.btn_wayvr_reset.setCursor(Qt.PointingHandCursor)
        self.btn_wayvr_reset.setStyleSheet(self._CSS_DANGER)
        head.addWidget(self.btn_wayvr_install)
        head.addWidget(self.btn_wayvr_reset)
        cv.addLayout(head)
        self.lbl_wayvr_status = QLabel("")
        self.lbl_wayvr_status.setStyleSheet("color:#7b88a1; font-size:11px;")
        self.lbl_wayvr_status.setWordWrap(True)
        cv.addWidget(self.lbl_wayvr_status)
        cv.addWidget(AdvancedBox("wayvr_design"))
        vr_v.addWidget(card)

        # -- OpenXR-Runtime umschalten + VR-Prioritaet (aus dem Streaming-Tab) --
        from ui.vr_runtime_widget import VrRuntimeWidget
        self.vr_runtime_widget = VrRuntimeWidget()
        vr_v.addWidget(self.vr_runtime_widget)

        # -- OpenXR Runtime (Steam-Fix) --
        card, cv = self._settings_card()
        head, _, _ = self._settings_header("openxr_group", lambda: tr("openxr_desc"))
        self.btn_openxr_fix = QPushButton(tr("openxr_fix_btn"))
        self.btn_openxr_fix.setCursor(Qt.PointingHandCursor)
        self.btn_openxr_fix.setStyleSheet(self._CSS_PRIMARY)
        self.btn_openxr_manual_toggle = QPushButton(tr("openxr_manual_show"))
        self.btn_openxr_manual_toggle.setCursor(Qt.PointingHandCursor)
        self.btn_openxr_manual_toggle.setStyleSheet(self._CSS_SECONDARY)
        head.addWidget(self.btn_openxr_fix)
        head.addWidget(self.btn_openxr_manual_toggle)
        cv.addLayout(head)
        # Kurze Statuszeile bleibt sichtbar
        self.lbl_openxr_status = QLabel("")
        self.lbl_openxr_status.setStyleSheet("color:#7b88a1; font-size:11px; font-weight:bold;")
        self.lbl_openxr_status.setWordWrap(True)
        cv.addWidget(self.lbl_openxr_status)

        # Ausklappbarer manueller Bereich (Pfad + Datei-Inhalt, kopierbar)
        _copy_css = ("QPushButton { background-color:#5e81ac; color:white; border:none;"
                     " font-weight:bold; padding:6px 10px; border-radius:4px; font-size:12px; }"
                     " QPushButton:hover { background-color:#81a1c1; }")
        self.openxr_manual_widget = QWidget()
        manual_layout = QVBoxLayout(self.openxr_manual_widget)
        manual_layout.setContentsMargins(0, 4, 0, 0)
        manual_layout.setSpacing(8)

        self.lbl_openxr_manual_hint = QLabel(tr("openxr_manual_hint"))
        self.lbl_openxr_manual_hint.setStyleSheet("color:#ebcb8b; font-size:11px; font-style:italic;")
        self.lbl_openxr_manual_hint.setWordWrap(True)
        manual_layout.addWidget(self.lbl_openxr_manual_hint)

        self.lbl_openxr_path_title = QLabel(tr("openxr_path_title"))
        self.lbl_openxr_path_title.setStyleSheet(
            "color:#eceff4; font-size:11px; font-weight:bold; padding-top:4px;")
        manual_layout.addWidget(self.lbl_openxr_path_title)

        openxr_path_row = QHBoxLayout()
        self.txt_openxr_path = QLineEdit()
        self.txt_openxr_path.setReadOnly(True)
        openxr_path_row.addWidget(self.txt_openxr_path)
        self.btn_openxr_copy_path = QPushButton(tr("openxr_copy_btn"))
        self.btn_openxr_copy_path.setStyleSheet(_copy_css)
        openxr_path_row.addWidget(self.btn_openxr_copy_path)
        manual_layout.addLayout(openxr_path_row)

        self.lbl_openxr_content_title = QLabel(tr("openxr_content_title"))
        self.lbl_openxr_content_title.setStyleSheet(
            "color:#eceff4; font-size:11px; font-weight:bold; padding-top:6px;")
        manual_layout.addWidget(self.lbl_openxr_content_title)

        self.txt_openxr_content = QPlainTextEdit()
        self.txt_openxr_content.setReadOnly(True)
        self.txt_openxr_content.setFixedHeight(140)
        self.txt_openxr_content.setStyleSheet("font-family:monospace; font-size:11px;")
        manual_layout.addWidget(self.txt_openxr_content)

        self.btn_openxr_copy_content = QPushButton(tr("openxr_copy_btn"))
        self.btn_openxr_copy_content.setStyleSheet(_copy_css)
        manual_layout.addWidget(self.btn_openxr_copy_content)

        self.openxr_manual_widget.setVisible(False)  # eingeklappt, main.py toggelt
        cv.addWidget(self.openxr_manual_widget)
        # Der manuelle Bereich BLEIBT wie er ist — der Technik-Kasten kommt
        # zusaetzlich dazu, er ersetzt ihn nicht.
        cv.addWidget(AdvancedBox("openxr_fix"))
        vr_v.addWidget(card)

        # -- Firewall + Netzwerkpuffer (vorher im Dashboard) --
        # Gleiche Attributnamen wie vorher, damit main.py (Signale,
        # _mark_firewall_done, _mark_netbuffers_done) unveraendert bleibt.
        card, cv = self._settings_card()
        head, _, _ = self._settings_header("network_group", lambda: tr("network_desc"))
        cv.addLayout(head)
        net_row = QHBoxLayout()
        self.btn_port_status = ButtonWithInfo(tr_amp("dashboard_firewall"))
        self.btn_port_status.setStyleSheet(self._CSS_FIREWALL_IDLE)
        self.btn_firewall_info = self._info_button(lambda: tr("firewall_info"))
        self.btn_port_status.attach_info(self.btn_firewall_info)
        self.btn_netbuffers = ButtonWithInfo(tr_amp("dashboard_netbuffers"))
        self.btn_netbuffers.setStyleSheet(self._CSS_FIREWALL_IDLE)
        self.btn_netbuffers_info = self._info_button(lambda: tr("netbuffers_info"))
        self.btn_netbuffers.attach_info(self.btn_netbuffers_info)
        self.btn_wifipower = ButtonWithInfo(tr_amp("dashboard_wifipower"))
        self.btn_wifipower.setStyleSheet(self._CSS_FIREWALL_IDLE)
        self.btn_wifipower_info = self._info_button(lambda: tr("wifipower_info"))
        self.btn_wifipower.attach_info(self.btn_wifipower_info)
        net_row.addWidget(self.btn_port_status)
        net_row.addWidget(self.btn_netbuffers)
        net_row.addWidget(self.btn_wifipower)
        net_row.addStretch()
        cv.addLayout(net_row)
        cv.addWidget(AdvancedBox("firewall"))
        vr_v.addWidget(card)

        # -- Quick OSC Query Fix (eigenes Widget) --
        from ui.queryfix_widget import QueryFixWidget
        self.oscquery_widget = QueryFixWidget()
        vr_v.addWidget(self.oscquery_widget)

        vr_v.addStretch()
        self.settings_subtabs.addTab(page_vr, tr_amp("settings_sub_vr"))
        self.page_settings_vr = page_vr
        self.page_settings_design = page_design
        self.page_settings_general = page_gen

        # ==============================================================
        #  SEITE 3 — Audio
        # ==============================================================
        page_audio, audio_v = self._settings_new_page()

        card, cv = self._settings_card()
        head, _, _ = self._settings_header("mic_group", lambda: tr("mic_desc"))
        cv.addLayout(head)

        # Control-Zeile: Dropdown (links, dehnt) + [Refresh][Set][Reset] (rechts)
        mic_row = QHBoxLayout()
        mic_row.setSpacing(10)
        self.combo_mic_source = QComboBox()
        self.combo_mic_source.setStyleSheet("""
            QComboBox { background-color:#3b4252; color:#d8dee9; border:1px solid #4c566a;
                        border-radius:4px; padding:6px 8px; font-size:12px; }
            QComboBox:hover { border-color:#5e81ac; }
            QComboBox::drop-down { border:none; }
            QComboBox QAbstractItemView { background-color:#2e3440; color:#d8dee9;
                        selection-background-color:#5e81ac; }
        """)
        mic_row.addWidget(self.combo_mic_source, 1)

        self.btn_mic_refresh = QPushButton(tr("mic_refresh_btn"))
        self.btn_mic_refresh.setCursor(Qt.PointingHandCursor)
        self.btn_mic_refresh.setToolTip(tr("mic_refresh_tip"))
        self.btn_mic_refresh.setStyleSheet(self._CSS_SECONDARY)
        mic_row.addWidget(self.btn_mic_refresh)

        self.btn_mic_set = QPushButton(tr("mic_set_btn"))
        self.btn_mic_set.setCursor(Qt.PointingHandCursor)
        self.btn_mic_set.setStyleSheet(self._CSS_PRIMARY)
        mic_row.addWidget(self.btn_mic_set)

        self.btn_mic_reset = QPushButton(tr("mic_reset_btn"))
        self.btn_mic_reset.setCursor(Qt.PointingHandCursor)
        self.btn_mic_reset.setStyleSheet(self._CSS_DANGER)
        mic_row.addWidget(self.btn_mic_reset)
        cv.addLayout(mic_row)

        self.lbl_mic_status = QLabel("")
        self.lbl_mic_status.setStyleSheet("color:#7b88a1; font-size:11px;")
        self.lbl_mic_status.setWordWrap(True)
        cv.addWidget(self.lbl_mic_status)
        audio_v.addWidget(card)

        audio_v.addStretch()
        self.settings_subtabs.addTab(page_audio, tr("settings_sub_audio"))

        # ==============================================================
        #  SEITE 4 — Advanced / System
        # ==============================================================
        page_adv, adv_v = self._settings_new_page()

        # -- App beenden --
        # Standard AN: wer yakuda-connect schliesst, geht davon aus, dass
        # damit auch VR aus ist. Ein weiterlaufender Server blockiert den
        # Encoder, haelt das Audiogeraet und laesst das Headset sich weiter
        # verbinden. Wie das bei jeder Art des Beendens klappt (auch per
        # pkill oder Taskmanager): siehe core/exit_guard.py.
        card, cv = self._settings_card()
        head, _, _ = self._settings_header("exit_group", lambda: tr("exit_group_desc"))
        cv.addLayout(head)
        self.chk_start_server_with_app = QCheckBox(tr("start_server_label"))
        self.chk_start_server_with_app.setCursor(Qt.PointingHandCursor)
        self.chk_start_server_with_app.setToolTip(tr("start_server_tip"))
        self.chk_start_server_with_app.setStyleSheet("color:#d8dee9; font-size:12px;")
        cv.addWidget(self.chk_start_server_with_app)
        self.chk_check_server_on_start = QCheckBox(tr("check_server_start_label"))
        self.chk_check_server_on_start.setCursor(Qt.PointingHandCursor)
        self.chk_check_server_on_start.setToolTip(tr("check_server_start_tip"))
        self.chk_check_server_on_start.setStyleSheet("color:#d8dee9; font-size:12px;")
        cv.addWidget(self.chk_check_server_on_start)
        self.chk_autostart_external_server = QCheckBox(tr("autostart_external_label"))
        self.chk_autostart_external_server.setCursor(Qt.PointingHandCursor)
        self.chk_autostart_external_server.setToolTip(tr("autostart_external_tip"))
        self.chk_autostart_external_server.setStyleSheet("color:#d8dee9; font-size:12px;")
        cv.addWidget(self.chk_autostart_external_server)
        self.chk_stop_server_with_app = QCheckBox(tr("exit_stop_server_label"))
        self.chk_stop_server_with_app.setCursor(Qt.PointingHandCursor)
        self.chk_stop_server_with_app.setToolTip(tr("exit_stop_server_tip"))
        self.chk_stop_server_with_app.setStyleSheet("color:#d8dee9; font-size:12px;")
        cv.addWidget(self.chk_stop_server_with_app)
        adv_v.addWidget(card)

        # -- Autostart-Liste --
        card, cv = self._settings_card()
        head, _, _ = self._settings_header("autostart_icons_group")
        cv.addLayout(head)
        self.chk_show_autostart_icons = QCheckBox(tr("autostart_icons_label"))
        self.chk_show_autostart_icons.setCursor(Qt.PointingHandCursor)
        self.chk_show_autostart_icons.setToolTip(tr("autostart_icons_tip"))
        self.chk_show_autostart_icons.setStyleSheet("color:#d8dee9; font-size:12px;")
        cv.addWidget(self.chk_show_autostart_icons)
        self.chk_stop_apps_on_disconnect = QCheckBox(tr("autostart_stop_disconnect_label"))
        self.chk_stop_apps_on_disconnect.setCursor(Qt.PointingHandCursor)
        self.chk_stop_apps_on_disconnect.setToolTip(tr("autostart_stop_disconnect_tip"))
        self.chk_stop_apps_on_disconnect.setStyleSheet("color:#d8dee9; font-size:12px;")
        cv.addWidget(self.chk_stop_apps_on_disconnect)
        self.chk_restart_on_poweroff = QCheckBox(tr("autostart_restart_poweroff_label"))
        self.chk_restart_on_poweroff.setCursor(Qt.PointingHandCursor)
        self.chk_restart_on_poweroff.setToolTip(tr("autostart_restart_poweroff_tip"))
        self.chk_restart_on_poweroff.setStyleSheet("color:#d8dee9; font-size:12px;")
        cv.addWidget(self.chk_restart_on_poweroff)
        self.chk_audio_return = QCheckBox(tr("audio_return_label"))
        self.chk_audio_return.setCursor(Qt.PointingHandCursor)
        self.chk_audio_return.setToolTip(tr("audio_return_tip"))
        self.chk_audio_return.setStyleSheet("color:#d8dee9; font-size:12px;")
        cv.addWidget(self.chk_audio_return)
        adv_v.addWidget(card)

        # -- Terminal-Modus --
        # Direkt unter "App beenden": beides betrifft, wie die App laeuft.
        # Der Terminal-Modus (core/cli.py) laedt kein Qt und spart so RAM.
        card, cv = self._settings_card()
        head, _, _ = self._settings_header("cli_group", lambda: tr("cli_group_desc"))
        self.btn_cli_setup = QPushButton(tr("cli_setup_btn"))
        self.btn_cli_setup.setCursor(Qt.PointingHandCursor)
        self.btn_cli_setup.setToolTip(tr("cli_setup_tip"))
        self.btn_cli_setup.setStyleSheet(self._CSS_SECONDARY)
        head.addWidget(self.btn_cli_setup)
        self.btn_cli_open = QPushButton(tr("cli_open_btn"))
        self.btn_cli_open.setCursor(Qt.PointingHandCursor)
        self.btn_cli_open.setToolTip(tr("cli_open_tip"))
        self.btn_cli_open.setStyleSheet(self._CSS_PRIMARY)
        head.addWidget(self.btn_cli_open)
        cv.addLayout(head)
        adv_v.addWidget(card)

        # -- Spiele --
        # Bis v1.2.9 unter "Allgemein & Updates". Der Schalter aendert, wie
        # die App sich verhaelt, und das Zuruecksetzen greift in die Config
        # ein — beides gehoert zu "Erweitert / System", nicht neben Updates
        # und Diagnose. Direkt unter "App beenden": zwei kurze Karten mit je
        # einem Schalter oben, die lange Kill-Befehl-Liste darunter.
        # Der Auto-Scan ist der einzige Schalter, der hier hingehört: er
        # entscheidet, ob der Games-Tab beim Öffnen von selbst nachsieht.
        # Standard AN — genau weil so viele Nutzer den Scan-Knopf übersehen
        # haben und vor einer leeren Liste standen.
        card, cv = self._settings_card()
        head, _, _ = self._settings_header("games_group", lambda: tr("games_group_desc"))
        # Holt Spiele zurueck, die im Games-Tab ueber "Entfernen" aus der
        # Liste genommen wurden. Steht hier und nicht im Tab selbst: dort
        # waere es ein Knopf, der fast nie gebraucht wird, aber dauerhaft
        # Platz neben den haeufigen Aktionen belegt.
        self.btn_games_reset = QPushButton(tr("games_reset_btn"))
        self.btn_games_reset.setCursor(Qt.PointingHandCursor)
        self.btn_games_reset.setToolTip(tr("games_reset_tip"))
        self.btn_games_reset.setStyleSheet(self._CSS_SECONDARY)
        head.addWidget(self.btn_games_reset)
        cv.addLayout(head)
        self.chk_games_autoscan = QCheckBox(tr("games_autoscan_label"))
        self.chk_games_autoscan.setCursor(Qt.PointingHandCursor)
        self.chk_games_autoscan.setToolTip(tr("games_autoscan_tip"))
        self.chk_games_autoscan.setStyleSheet("color:#d8dee9; font-size:12px;")
        cv.addWidget(self.chk_games_autoscan)
        adv_v.addWidget(card)

        # -- Eigene Kill-Befehle (kompakte Liste) --
        # Nur noch fuer alte Eintraege, die keiner Autostart-Zeile zugeordnet
        # werden konnten — neu: Haken „Kill“ an der Zeile im Dashboard.
        # -- Erst-Einrichtung zuruecksetzen (nur im Advanced Mode sichtbar) --
        fr_card, fr_cv = self._settings_card()
        self.firstrun_card = fr_card
        fr_head, _, _ = self._settings_header("firstrun_group", lambda: tr("firstrun_desc"))
        self.btn_firstrun_reset = QPushButton(tr("firstrun_reset_btn"))
        self.btn_firstrun_reset.setCursor(Qt.PointingHandCursor)
        self.btn_firstrun_reset.setStyleSheet(self._CSS_DANGER)
        fr_head.addWidget(self.btn_firstrun_reset)
        fr_cv.addLayout(fr_head)
        self.lbl_firstrun_hint = QLabel(tr("firstrun_hint"))
        self.lbl_firstrun_hint.setWordWrap(True)
        self.lbl_firstrun_hint.setStyleSheet("color:#7b88a1; font-size:11px;")
        fr_cv.addWidget(self.lbl_firstrun_hint)
        fr_card.setVisible(False)
        adv_v.addWidget(fr_card)

        # -- App zuruecksetzen --
        card, cv = self._settings_card()
        head, _, _ = self._settings_header("app_reset_group", lambda: tr("app_reset_desc"))
        self.btn_app_reset = QPushButton(tr("app_reset_btn"))
        self.btn_app_reset.setCursor(Qt.PointingHandCursor)
        self.btn_app_reset.setStyleSheet(self._CSS_DANGER)
        head.addWidget(self.btn_app_reset)
        cv.addLayout(head)
        adv_v.addWidget(card)

        card, cv = self._settings_card()
        self.killcmd_card = card
        head, _, _ = self._settings_header(
            "killcmd_group",
            lambda: tr("killcmd_desc") + "<br><br>" + tr("killcmd_warn"))
        self.btn_killcmd_add = QPushButton(tr("killcmd_add_btn"))
        self.btn_killcmd_add.setCursor(Qt.PointingHandCursor)
        self.btn_killcmd_add.setStyleSheet(
            "QPushButton { background-color:#2e3440; color:#eceff4; border:1px solid #4c566a;"
            " font-weight:bold; padding:6px 12px; border-radius:4px; font-size:12px; }"
            " QPushButton:hover { background-color:#3b4252; border-color:#a3be8c; }")
        self.btn_killcmd_save = QPushButton(tr("killcmd_save_btn"))
        self.btn_killcmd_save.setCursor(Qt.PointingHandCursor)
        self.btn_killcmd_save.setStyleSheet(
            "QPushButton { background-color:#5e81ac; color:white; border:none;"
            " font-weight:bold; padding:6px 14px; border-radius:4px; font-size:12px; }"
            " QPushButton:hover { background-color:#81a1c1; }")
        head.addWidget(self.btn_killcmd_add)
        head.addWidget(self.btn_killcmd_save)
        cv.addLayout(head)

        # Kompakte Spaltenüberschrift
        killcmd_head = QHBoxLayout()
        killcmd_head.setSpacing(6)
        head_label = QLabel(tr("killcmd_col_label"))
        head_label.setStyleSheet("color:#7b88a1; font-size:10px; font-weight:bold;")
        head_label.setFixedWidth(180)
        killcmd_head.addWidget(head_label)
        head_cmd = QLabel(tr("killcmd_col_command"))
        head_cmd.setStyleSheet("color:#7b88a1; font-size:10px; font-weight:bold;")
        killcmd_head.addWidget(head_cmd, 1)
        head_spacer = QLabel("")
        head_spacer.setFixedWidth(30)
        killcmd_head.addWidget(head_spacer)
        cv.addLayout(killcmd_head)
        self._killcmd_head_label = head_label
        self._killcmd_head_cmd = head_cmd

        # Container für die dynamischen Zeilen (main.py füllt ihn)
        self.killcmd_rows_container = QVBoxLayout()
        self.killcmd_rows_container.setSpacing(6)
        cv.addLayout(self.killcmd_rows_container)
        self.killcmd_rows = []
        adv_v.addWidget(card)

        adv_v.addStretch()
        self.settings_subtabs.addTab(page_adv, tr("settings_sub_advanced"))
        self.page_settings_advanced = page_adv

    # Reihenfolge = Reihenfolge im Tab. key = Schluessel in tools.json.
    CONTROLS_ENTRIES = [
        ("xr-hotas", "controls_xrhotas_title", "controls_xrhotas_desc"),
        ("obah",     "controls_obah_title",    "controls_obah_desc"),
    ]

    def setup_controls_tab(self):
        """
        Controls-Tab: je Werkzeug ein Schalter. Die Logik (Installations-
        pruefung, Rueckfrage, Installation ueber den Tools-Tab) steckt in
        core/tabs/controls_mixin.py — hier nur der Aufbau.
        """
        from PySide6.QtWidgets import QFrame

        outer = QVBoxLayout(self.tab_controls)
        outer.setContentsMargins(20, 20, 20, 10)
        outer.setSpacing(10)

        self.lbl_controls_title = QLabel(tr("controls_title"))
        self.lbl_controls_title.setStyleSheet("font-size: 18px; font-weight: bold; margin-bottom: 2px;")
        outer.addWidget(self.lbl_controls_title)

        self.lbl_controls_subtitle = QLabel(tr("controls_subtitle"))
        self.lbl_controls_subtitle.setStyleSheet("color: #7b88a1; font-style: italic;")
        self.lbl_controls_subtitle.setWordWrap(True)
        outer.addWidget(self.lbl_controls_subtitle)

        # Alles darunter scrollt: die Bindings-Ansicht wird schnell hoeher
        # als das Fenster. Titel und Untertitel bleiben stehen.
        page_title_layout = outer
        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setStyleSheet("QScrollArea { border:none; background:transparent; }")
        scroll.setViewportMargins(0, 4, 0, 0)
        scroll.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff)
        page = QWidget()
        scroll.setWidget(page)
        outer = QVBoxLayout(page)
        outer.setContentsMargins(0, 0, 6, 6)
        outer.setSpacing(10)
        page_title_layout.addWidget(scroll, 1)
        self.controls_scroll = scroll

        self.controls_rows = {}
        for key, title_key, desc_key in self.CONTROLS_ENTRIES:
            card = QFrame()
            card.setObjectName("controlcard")
            card.setStyleSheet("""
                QFrame#controlcard {
                    background-color: #21252b;
                    border-radius: 6px;
                    border: 1px solid #2e3440;
                }
            """)
            row = QHBoxLayout(card)
            row.setContentsMargins(12, 10, 12, 10)
            row.setSpacing(12)

            toggle = ToggleSwitch()
            row.addWidget(toggle, 0, Qt.AlignVCenter)

            text_col = QVBoxLayout()
            text_col.setSpacing(2)
            lbl_title = QLabel(tr(title_key))
            lbl_title.setStyleSheet("font-size: 13px; font-weight: bold; color: #eceff4;")
            text_col.addWidget(lbl_title)
            lbl_desc = QLabel(tr(desc_key))
            lbl_desc.setWordWrap(True)
            lbl_desc.setStyleSheet("color: #a6b2c0; font-size: 12px;")
            text_col.addWidget(lbl_desc)
            row.addLayout(text_col, 1)

            lbl_status = QLabel("")
            lbl_status.setStyleSheet("color: #7b88a1; font-size: 12px; font-style: italic;")
            row.addWidget(lbl_status, 0, Qt.AlignVCenter)

            btn_start = QPushButton(tr("controls_start_btn"))
            btn_start.setCursor(Qt.PointingHandCursor)
            btn_start.setFixedHeight(28)
            btn_start.setStyleSheet("""
                QPushButton { background-color: #5e81ac; color: white; font-size: 11px;
                              font-weight: bold; padding: 0px 14px; border-radius: 4px; border: none; }
                QPushButton:hover { background-color: #81a1c1; }
            """)
            btn_start.setVisible(False)
            row.addWidget(btn_start, 0, Qt.AlignVCenter)

            outer.addWidget(card)
            self.controls_rows[key] = {
                "card": card, "toggle": toggle, "lbl_title": lbl_title,
                "lbl_desc": lbl_desc, "lbl_status": lbl_status,
                "btn_start": btn_start, "title_key": title_key, "desc_key": desc_key,
            }

        # xrBinder: eigene Karte im selben Stil, direkt ueber dem Bereich
        # „Controls per obah & xrBinder“ (OpenXR-Spiele stehen dort mit in der
        # Spieleliste, siehe core/tabs/xr_controls_mixin.py).
        from xrbinder_session import XrBinderSession
        from ui.xrbinder_panel import XrBinderCard
        self.xrbinder_session = XrBinderSession()
        self.xrbinder_card = XrBinderCard(self.xrbinder_session)
        outer.addWidget(self.xrbinder_card)

        outer.addWidget(self._build_obah_panel())
        outer.addStretch()

    def _build_obah_panel(self):
        """
        Einklappbarer Bereich „Controls per obah“: die drei Auswahlschritte
        von obah (Spiel -> Controller -> Bindings laden) als Dropdowns.
        Befuellt wird er von core/tabs/controls_mixin.py.
        """
        from PySide6.QtWidgets import QFrame, QComboBox, QGridLayout, QToolButton

        panel = QFrame()
        panel.setObjectName("obahpanel")
        self.obah_panel = panel
        panel.setStyleSheet("""
            QFrame#obahpanel { background-color: #21252b; border-radius: 6px;
                               border: 1px solid #2e3440; }
        """)
        v = QVBoxLayout(panel)
        v.setContentsMargins(12, 8, 12, 10)
        v.setSpacing(8)

        head = QHBoxLayout()
        self.btn_obah_expand = QToolButton()
        self.btn_obah_expand.setCheckable(True)
        self.btn_obah_expand.setCursor(Qt.PointingHandCursor)
        self.btn_obah_expand.setToolButtonStyle(Qt.ToolButtonTextBesideIcon)
        self.btn_obah_expand.setArrowType(Qt.RightArrow)
        self.btn_obah_expand.setText(tr("obah_panel_title").replace("&", "&&"))
        self.btn_obah_expand.setStyleSheet("""
            QToolButton { background: transparent; border: none; color: #eceff4;
                          font-size: 13px; font-weight: bold; padding: 2px; }
            QToolButton:hover { color: #88c0d0; }
        """)
        head.addWidget(self.btn_obah_expand)
        head.addStretch()
        self.btn_obah_refresh = QPushButton(tr("obah_refresh_btn"))
        self.btn_obah_refresh.setCursor(Qt.PointingHandCursor)
        self.btn_obah_refresh.setFixedHeight(26)
        self.btn_obah_refresh.setStyleSheet("""
            QPushButton { background-color: #3b4252; color: #88c0d0; font-size: 11px;
                          padding: 0px 12px; border-radius: 4px; border: none; }
            QPushButton:hover { background-color: #4c566a; }
            QPushButton:disabled { background-color: #2e3440; color: #4c566a; }
        """)
        self.btn_obah_refresh.setVisible(False)
        head.addWidget(self.btn_obah_refresh)
        v.addLayout(head)

        # ---- Hinweis: obah und/oder xrBinder fehlen (controls_mixin.
        #      update_controls_notice blendet die Zeilen ein/aus)
        self.obah_notice = QFrame()
        self.obah_notice.setObjectName("obahnotice")
        self.obah_notice.setStyleSheet("""
            QFrame#obahnotice { background-color: #2e2a22; border-radius: 5px;
                                border: 1px solid #5c4d2e; }
            QLabel { color: #ebcb8b; font-size: 12px; background: transparent; border: none; }
            QPushButton { background-color: #5e81ac; color: white; font-size: 11px;
                          font-weight: bold; padding: 0px 14px; border-radius: 4px; border: none; }
            QPushButton:hover { background-color: #81a1c1; }
            QPushButton:disabled { background-color: #3b4252; color: #7b88a1; }
        """)
        notice_v = QVBoxLayout(self.obah_notice)
        notice_v.setContentsMargins(12, 8, 12, 8)
        notice_v.setSpacing(6)
        self.obah_notice_rows = {}
        for key in ("obah", "xrbinder"):
            row_w = QWidget()
            row_h = QHBoxLayout(row_w)
            row_h.setContentsMargins(0, 0, 0, 0)
            row_h.setSpacing(10)
            lbl = QLabel()
            lbl.setWordWrap(True)
            row_h.addWidget(lbl, 1)
            btn = QPushButton()
            btn.setCursor(Qt.PointingHandCursor)
            btn.setFixedHeight(26)
            row_h.addWidget(btn, 0, Qt.AlignVCenter)
            notice_v.addWidget(row_w)
            self.obah_notice_rows[key] = {"row": row_w, "label": lbl, "button": btn}
        self.obah_notice.setVisible(False)
        v.addWidget(self.obah_notice)

        self.obah_body = QWidget()
        self.obah_body.setVisible(False)
        body_v = QVBoxLayout(self.obah_body)
        body_v.setContentsMargins(0, 0, 0, 0)
        body_v.setSpacing(10)

        # ---- Profile: Anordnung UND Belegung unter eigenem Namen sichern
        prof_css = """
            QPushButton { background-color:#3b4252; color:#d8dee9; font-size:11px;
                          padding:5px 12px; border-radius:4px; border:none; }
            QPushButton:hover { background-color:#4c566a; }
            QPushButton:disabled { background-color:#2e3440; color:#4c566a; }
        """
        prof_row = QHBoxLayout()
        prof_row.setContentsMargins(22, 0, 0, 0)
        prof_row.setSpacing(8)
        self.lbl_obah_profile = QLabel(tr("obah_profile_label"))
        self.lbl_obah_profile.setStyleSheet("color:#d8dee9; font-size:12px; font-weight:bold;")
        self.lbl_obah_profile.setMinimumWidth(130)
        prof_row.addWidget(self.lbl_obah_profile)
        from ui.opaque_combo import make_opaque as _mk
        self.combo_obah_profile = _mk(QComboBox())
        self.combo_obah_profile.setMinimumWidth(240)
        self.combo_obah_profile.setStyleSheet("""
            QComboBox { background:#1c1f26; color:#d8dee9; border:1px solid #3b4252;
                        border-radius:4px; padding:5px 10px; font-size:12px; }
            QComboBox:hover { border-color:#5e81ac; }
            QComboBox:disabled { color:#4c566a; border-color:#2e3440; }
        """)
        prof_row.addWidget(self.combo_obah_profile, 1)
        self.btn_obah_profile_load = QPushButton(tr("obah_profile_load"))
        self.btn_obah_profile_save = QPushButton(tr("obah_profile_save"))
        self.btn_obah_profile_delete = QPushButton(tr("obah_profile_delete"))
        for b in (self.btn_obah_profile_load, self.btn_obah_profile_save,
                  self.btn_obah_profile_delete):
            b.setCursor(Qt.PointingHandCursor)
            b.setStyleSheet(prof_css)
            prof_row.addWidget(b)
        body_v.addLayout(prof_row)

        grid_host = QWidget()
        body_v.addWidget(grid_host)
        grid = QGridLayout(grid_host)
        grid.setContentsMargins(22, 0, 0, 0)
        grid.setHorizontalSpacing(12)
        grid.setVerticalSpacing(8)
        grid.setColumnStretch(2, 1)

        combo_css = """
            QComboBox { background:#1c1f26; color:#d8dee9; border:1px solid #3b4252;
                        border-radius:4px; padding:5px 10px; font-size:12px; }
            QComboBox:hover { border-color:#5e81ac; }
            QComboBox:disabled { color:#4c566a; border-color:#2e3440; }
            QComboBox QAbstractItemView { background:#1c1f26; color:#d8dee9;
                        selection-background-color:#3b4252; selection-color:#88c0d0;
                        border:1px solid #3b4252; outline:none; }
        """
        self.obah_step_labels = []
        combos = []
        for row, key in enumerate(("obah_step_game", "obah_step_controller", "obah_step_source")):
            num = QLabel(str(row + 1))
            num.setFixedSize(22, 22)
            num.setAlignment(Qt.AlignCenter)
            num.setStyleSheet("background:#5e81ac; color:white; border-radius:11px;"
                              " font-size:11px; font-weight:bold;")
            grid.addWidget(num, row, 0)
            lbl = QLabel(tr(key))
            lbl.setStyleSheet("color:#d8dee9; font-size:12px; font-weight:bold;")
            lbl.setMinimumWidth(130)
            grid.addWidget(lbl, row, 1)
            self.obah_step_labels.append((lbl, key))
            from ui.opaque_combo import make_opaque
            combo = make_opaque(QComboBox())
            combo.setStyleSheet(combo_css)
            combo.setMinimumWidth(320)
            combo.setEnabled(False)
            grid.addWidget(combo, row, 2)
            combos.append(combo)
        self.combo_obah_game, self.combo_obah_controller, self.combo_obah_source = combos

        # Action-Datei von Hand waehlen (wenn die Suche nichts findet)
        small_css = """
            QPushButton { background-color: #3b4252; color: #88c0d0; font-size: 11px;
                          padding: 0px 10px; border-radius: 4px; border: none; }
            QPushButton:hover { background-color: #4c566a; }
            QPushButton:disabled { background-color: #2e3440; color: #4c566a; }
        """
        manifest_row = QHBoxLayout()
        manifest_row.setSpacing(6)
        self.btn_obah_pick_manifest = QPushButton(tr("obah_pick_manifest"))
        self.btn_obah_pick_manifest.setToolTip(tr("obah_pick_manifest_tip"))
        self.btn_obah_clear_manifest = QPushButton("✕")
        self.btn_obah_clear_manifest.setToolTip(tr("obah_clear_manifest_tip"))
        for b in (self.btn_obah_pick_manifest, self.btn_obah_clear_manifest):
            b.setCursor(Qt.PointingHandCursor)
            b.setFixedHeight(28)
            b.setStyleSheet(small_css)
            b.setEnabled(False)
            manifest_row.addWidget(b)
        self.btn_obah_clear_manifest.setVisible(False)
        grid.addLayout(manifest_row, 0, 3)

        self.lbl_obah_hint = QLabel("")
        self.lbl_obah_hint.setWordWrap(True)
        self.lbl_obah_hint.setTextInteractionFlags(Qt.TextSelectableByMouse)
        self.lbl_obah_hint.setStyleSheet("color:#7b88a1; font-size:11px; font-style:italic;")
        grid.addWidget(self.lbl_obah_hint, 3, 1, 1, 2)
        v.addWidget(self.obah_body)

        # ---- Bindings-Ansicht: Action Sets als Tabs, darunter beide Hände
        from PySide6.QtWidgets import QTabBar
        from ui.controller_view import ControllerBindingView

        self.obah_editor = QWidget()
        self.obah_editor.setVisible(False)
        ev = QVBoxLayout(self.obah_editor)
        ev.setContentsMargins(0, 6, 0, 0)
        ev.setSpacing(8)

        sep = QFrame()
        sep.setFrameShape(QFrame.HLine)
        sep.setStyleSheet("color:#2e3440; background:#2e3440; max-height:1px;")
        ev.addWidget(sep)

        self.obah_set_tabs = QTabBar()
        self.obah_set_tabs.setExpanding(False)
        self.obah_set_tabs.setDrawBase(False)
        self.obah_set_tabs.setUsesScrollButtons(True)
        self.obah_set_tabs.setCursor(Qt.PointingHandCursor)
        self.obah_set_tabs.setStyleSheet("""
            QTabBar::tab { background:#2e3440; color:#a6b2c0; padding:6px 14px;
                           margin-right:4px; border-radius:5px; font-size:12px; }
            QTabBar::tab:hover:!selected { background:#3b4252; color:#d8dee9; }
            QTabBar::tab:selected { background:#5e81ac; color:white; font-weight:bold; }
        """)
        set_row = QHBoxLayout()
        set_row.setSpacing(10)
        set_row.addWidget(self.obah_set_tabs)
        # Deadzone gut sichtbar neben den Action Sets — neue Nutzer suchen
        # sie sonst lange (Joystick-Karte -> Tab „Deadzone“).
        self.btn_obah_deadzone = QPushButton("◎  " + tr("xrd_deadzone"))
        self.btn_obah_deadzone.setCursor(Qt.PointingHandCursor)
        self.btn_obah_deadzone.setToolTip(tr("dzd_button_tip"))
        self.btn_obah_deadzone.setStyleSheet("""
            QPushButton { background:#3b4f63; color:#eceff4; padding:6px 14px;
                          border:1px solid #5e81ac; border-radius:5px; font-size:12px;
                          font-weight:bold; }
            QPushButton:hover { background:#4c6a85; }
            QPushButton:disabled { background:#2e3440; color:#4c566a; border-color:#3b4252; }
        """)
        set_row.addWidget(self.btn_obah_deadzone)
        set_row.addStretch()
        ev.addLayout(set_row)

        status_row = QHBoxLayout()
        status_row.setSpacing(8)
        # rechts etwas Luft, sonst stoesst der Pfeil des Speichern-Knopfes
        # an den Rand des Kastens
        status_row.setContentsMargins(0, 0, 6, 0)
        self.lbl_obah_editor_status = QLabel("")
        self.lbl_obah_editor_status.setWordWrap(True)
        self.lbl_obah_editor_status.setStyleSheet("color:#7b88a1; font-size:11px;")
        status_row.addWidget(self.lbl_obah_editor_status, 1)

        from PySide6.QtWidgets import QToolButton as _QToolButton, QMenu as _QMenu
        small_css = """
            QPushButton, QToolButton { background-color:#3b4252; color:#d8dee9; font-size:11px;
                          padding:5px 12px; border-radius:4px; border:none; }
            QPushButton:hover, QToolButton:hover { background-color:#4c566a; }
            QPushButton:disabled, QToolButton:disabled { background-color:#2e3440; color:#4c566a; }
        """
        # Aufgeraeumter Modus: die Karten zeigen nur noch den Namen der Taste.
        # Eingerastet = alle zu. Einzelne Karten gehen per Rechtsklick.
        self.btn_obah_tidy = QPushButton(tr("obah_tidy"))
        self.btn_obah_tidy.setCheckable(True)
        self.btn_obah_tidy.setCursor(Qt.PointingHandCursor)
        self.btn_obah_tidy.setToolTip(tr("obah_tidy_tip"))
        self.btn_obah_tidy.setStyleSheet(small_css + """
            QPushButton:checked { background-color:#5e81ac; color:white; font-weight:bold; }
            QPushButton:checked:hover { background-color:#81a1c1; }
        """)
        status_row.addWidget(self.btn_obah_tidy)

        self.btn_obah_layout_reset = QPushButton(tr("obah_layout_reset"))
        self.btn_obah_layout_reset.setCursor(Qt.PointingHandCursor)
        self.btn_obah_layout_reset.setStyleSheet(small_css)
        status_row.addWidget(self.btn_obah_layout_reset)
        self.btn_obah_discard = QPushButton(tr("obah_discard"))
        self.btn_obah_discard.setCursor(Qt.PointingHandCursor)
        self.btn_obah_discard.setStyleSheet(small_css)
        status_row.addWidget(self.btn_obah_discard)
        # Nur bei OpenXR-Spielen (xrBinder): alle Umbelegungen zuruecknehmen
        self.btn_xr_reset_all = QPushButton(tr("xrb_reset_all"))
        self.btn_xr_reset_all.setToolTip(tr("xrb_reset_all_tip"))
        self.btn_xr_reset_all.setCursor(Qt.PointingHandCursor)
        self.btn_xr_reset_all.setStyleSheet(small_css)
        self.btn_xr_reset_all.setVisible(False)
        status_row.addWidget(self.btn_xr_reset_all)
        # Nur bei OpenXR-Spielen ohne gemeldete Tasten (z. B. VRChat ueber xrizer)
        self.btn_xr_template = QPushButton(tr("xrb_template"))
        self.btn_xr_template.setToolTip(tr("xrb_template_tip"))
        self.btn_xr_template.setCursor(Qt.PointingHandCursor)
        self.btn_xr_template.setStyleSheet(small_css)
        self.btn_xr_template.setVisible(False)
        status_row.addWidget(self.btn_xr_template)
        # Speichern: Klick = Standardziel, Pfeil = Ziel waehlen (wie obahs Dialog)
        self.btn_obah_save = _QToolButton()
        self.btn_obah_save.setPopupMode(_QToolButton.MenuButtonPopup)
        self.btn_obah_save.setCursor(Qt.PointingHandCursor)
        self.btn_obah_save.setStyleSheet(small_css.replace("#3b4252", "#5e81ac", 1)
                                         + " QToolButton { color:white; font-weight:bold; }")
        self.menu_obah_save = _QMenu(self.btn_obah_save)
        self.menu_obah_save.setStyleSheet(
            "QMenu { background:#21252b; color:#d8dee9; border:1px solid #3b4252; }"
            " QMenu::item { padding:6px 18px; }"
            " QMenu::item:selected { background:#3b4252; color:#88c0d0; }")
        self.btn_obah_save.setMenu(self.menu_obah_save)
        status_row.addWidget(self.btn_obah_save)
        ev.addLayout(status_row)

        from ui.controller_view import ControllerPair
        self.obah_view_left = ControllerBindingView()
        self.obah_view_right = ControllerBindingView()
        # nebeneinander, bei schmalem Fenster untereinander
        self.obah_hands = ControllerPair(self.obah_view_left, self.obah_view_right)
        ev.addWidget(self.obah_hands)

        # ---- Posen/Haptik/Skelett und Chords (obah: "Other" / "Chords")
        # Eigener Aufklapp-Abschnitt: die beiden Kaesten brauchen viel Hoehe,
        # werden aber selten angefasst. Standardmaessig sind sie zu.
        self.btn_obah_aux_expand = QToolButton()
        self.btn_obah_aux_expand.setCheckable(True)
        self.btn_obah_aux_expand.setCursor(Qt.PointingHandCursor)
        self.btn_obah_aux_expand.setToolButtonStyle(Qt.ToolButtonTextBesideIcon)
        self.btn_obah_aux_expand.setArrowType(Qt.RightArrow)
        self.btn_obah_aux_expand.setText(tr("obah_aux_section"))
        self.btn_obah_aux_expand.setStyleSheet("""
            QToolButton { background: transparent; border: none; color: #d8dee9;
                          font-size: 12px; font-weight: bold; padding: 2px; }
            QToolButton:hover { color: #88c0d0; }
        """)
        aux_head = QHBoxLayout()
        aux_head.setContentsMargins(0, 2, 0, 0)
        aux_head.addWidget(self.btn_obah_aux_expand)
        aux_head.addStretch()
        ev.addLayout(aux_head)

        self.obah_aux_body = QWidget()
        self.obah_aux_body.setVisible(False)
        aux_row = QHBoxLayout(self.obah_aux_body)
        aux_row.setContentsMargins(0, 0, 0, 0)
        aux_row.setSpacing(16)
        self.obah_aux_lists = {}
        for key, title_key in (("paths", "obah_aux_title"), ("chords", "obah_chords_title")):
            box = QFrame()
            box.setObjectName("auxbox")
            box.setStyleSheet("""
                QFrame#auxbox { background-color:#21252b; border-radius:6px;
                                border:1px solid #2e3440; }
            """)
            bv = QVBoxLayout(box)
            bv.setContentsMargins(12, 10, 12, 10)
            bv.setSpacing(6)
            head = QLabel(tr(title_key))
            head.setStyleSheet("color:#7b88a1; font-size:11px; font-weight:bold;")
            bv.addWidget(head)
            host = QWidget()
            host.setStyleSheet("background:transparent;")
            rows = QVBoxLayout(host)
            rows.setContentsMargins(0, 0, 0, 0)
            rows.setSpacing(4)
            bv.addWidget(host)
            bv.addStretch()          # Inhalt oben halten, nicht mittig
            aux_row.addWidget(box, 1)
            self.obah_aux_lists[key] = {"box": box, "head": head, "rows": rows,
                                        "title_key": title_key}
        ev.addWidget(self.obah_aux_body)
        v.addWidget(self.obah_editor)
        return panel

    def ensure_tools_tab(self):
        """Tools-Tab beim ersten Bedarf bauen. True = gerade eben gebaut."""
        if self._tools_built:
            return False
        self._tools_built = True
        self.setup_tools_tab()
        return True

    def reset_tools_tab(self):
        """Inhalt des Tools-Tabs verwerfen; ensure_tools_tab() baut ihn neu."""
        if not self._tools_built:
            return
        # Layout samt Widgets an ein Wegwerf-Widget geben: ein QWidget nimmt
        # kein zweites Layout an, solange das alte noch daran haengt.
        trash = QWidget()
        trash.setLayout(self.tab_tools.layout())
        trash.deleteLater()
        self.tool_cards = {}
        self._tools_built = False

    def set_tools_list_update(self, version):
        """Neuere Werkzeugliste auf GitHub? Pfeil am Tools-Eintrag der
        Seitenleiste (auch vom Dashboard aus zu sehen) und Knopf im Tab.
        Leerer Text = kein Update."""
        self._tools_list_update = version
        tip = tr("tools_list_update_available").format(version=version) if version else ""
        item = self.sidebar.item(self.pages.indexOf(self.tab_tools))
        if item:
            item.setText(tr("nav_tools") + ("  ⬆" if version else ""))
            item.setToolTip(tip)
        if self._tools_built:
            self.btn_tools_list_update.setVisible(bool(version))
            self.btn_tools_list_update.setToolTip(tip)

    def setup_tools_tab(self):
        outer = QVBoxLayout(self.tab_tools)
        outer.setContentsMargins(20, 20, 20, 10)
        outer.setSpacing(10)

        self.lbl_tools_title = QLabel(tr("tools_title"))
        self.lbl_tools_title.setStyleSheet("font-size: 18px; font-weight: bold; margin-bottom: 2px;")
        outer.addWidget(self.lbl_tools_title)

        # Untertitel + Update-Check-Button in einer Zeile (kompakt)
        sub_row = QHBoxLayout()
        self.lbl_tools_subtitle = QLabel(tr("tools_subtitle"))
        self.lbl_tools_subtitle.setStyleSheet("color: #7b88a1; font-style: italic;")
        self.lbl_tools_subtitle.setWordWrap(True)
        sub_row.addWidget(self.lbl_tools_subtitle, 1)
        self.lbl_tools_list_ver = QLabel(
            f"{tr('tools_list_version_label')} {programs.tools_list_version()}")
        self.lbl_tools_list_ver.setStyleSheet("color: #7b88a1; font-size: 11px;")
        self.lbl_tools_list_ver.setFixedHeight(28)
        sub_row.addWidget(self.lbl_tools_list_ver, 0, Qt.AlignTop)
        self.btn_tools_list_update = QPushButton(tr("tools_list_update_btn"))
        self.btn_tools_list_update.setFixedHeight(28)
        self.btn_tools_list_update.setCursor(Qt.PointingHandCursor)
        self.btn_tools_list_update.setStyleSheet("""
            QPushButton { background-color: #a3be8c; color: #2e3440; font-size: 11px;
                          font-weight: bold; padding: 0px 12px; border-radius: 4px; border: none; }
            QPushButton:hover { background-color: #b6d0a0; }
            QPushButton:disabled { background-color: #3b4252; color: #7b88a1; }
        """)
        sub_row.addWidget(self.btn_tools_list_update, 0, Qt.AlignTop)
        self.btn_tools_check = QPushButton(tr("tools_check_btn"))
        self.btn_tools_check.setFixedHeight(28)
        self.btn_tools_check.setCursor(Qt.PointingHandCursor)
        self.btn_tools_check.setStyleSheet("""
            QPushButton { background-color: #3b4252; color: #88c0d0; font-size: 11px;
                          padding: 0px 12px; border-radius: 4px; border: none; }
            QPushButton:hover { background-color: #4c566a; }
            QPushButton:disabled { background-color: #2e3440; color: #4c566a; }
        """)
        sub_row.addWidget(self.btn_tools_check, 0, Qt.AlignTop)
        outer.addLayout(sub_row)

        self.tool_cards = {}

        # ---- Filterleiste (Suche / Kategorie / Installationsstatus) ----
        # Die Liste waechst mit jedem Release; ab etwa einem Dutzend Karten
        # scrollt man mehr als man liest. Gefiltert wird ueber Sichtbarkeit
        # der bestehenden Karten, nicht durch Neuaufbau: die Karten haengen
        # an Signalen und am Status-Cache, ein Neubau wuerde beides wegwerfen.
        from PySide6.QtWidgets import QComboBox as _QComboBox
        filter_row = QHBoxLayout()
        filter_row.setSpacing(8)

        self.tools_search = QLineEdit()
        self.tools_search.setPlaceholderText(tr("tools_search_placeholder"))
        self.tools_search.setClearButtonEnabled(True)
        self.tools_search.setStyleSheet("""
            QLineEdit { background:#21252b; color:#d8dee9; border:1px solid #2e3440;
                        border-radius:4px; padding:4px 8px; font-size:12px; }
            QLineEdit:focus { border-color:#5e81ac; }
        """)
        filter_row.addWidget(self.tools_search, 1)

        combo_css = """
            QComboBox { background:#21252b; color:#d8dee9; border:1px solid #2e3440;
                        border-radius:4px; padding:4px 8px; font-size:12px; }
            QComboBox:hover { border-color:#5e81ac; }
        """
        self.tools_filter_category = _QComboBox()
        self.tools_filter_category.setStyleSheet(combo_css)
        self.tools_filter_category.setMinimumWidth(150)
        filter_row.addWidget(self.tools_filter_category)

        self.tools_filter_status = _QComboBox()
        self.tools_filter_status.setStyleSheet(combo_css)
        self.tools_filter_status.setMinimumWidth(150)
        filter_row.addWidget(self.tools_filter_status)

        self.lbl_tools_count = QLabel("")
        self.lbl_tools_count.setStyleSheet("color:#7b88a1; font-size:11px;")
        filter_row.addWidget(self.lbl_tools_count)
        outer.addLayout(filter_row)

        # ---- Sub-Tab-Navigation (wie im Settings-Tab) ----
        # Fester Abstand unter den Reitern „Anwendungen“/„OSC-Apps“/„Modding“.
        TOOLS_TAB_GAP = 10
        self.tools_subtabs = QTabWidget()
        # Durchsichtig wie im Settings-Tab (gleicher Grund, siehe dort).
        self.tools_subtabs.setStyleSheet("""
            QTabWidget::pane { border:none; background:transparent; top:-1px; }
            QTabBar { qproperty-drawBase:0; }
            QTabBar::tab {
                background:#21252b; color:#7b88a1; padding:8px 18px;
                border-radius:6px; margin-right:6px; font-size:12px; font-weight:bold;
            }
            QTabBar::tab:selected { background:#5e81ac; color:white; }
            QTabBar::tab:hover:!selected { background:#2e3440; color:#d8dee9; }
        """)
        outer.addWidget(self.tools_subtabs)

        # Eine Seite je Unterreiter: Anwendungen, OSC-Apps, Modding
        self.tools_empty_labels = {}
        for page in programs.TOOL_PAGES:
            widget, page_v = self._settings_new_page(top_gap=TOOLS_TAB_GAP)
            for tool in programs.tools_for_page(page):
                page_v.addWidget(self._build_tool_card(tool, page=page))
            # Hinweis, wenn der Filter auf dieser Seite nichts uebrig laesst —
            # sonst sieht der Nutzer eine leere Flaeche und haelt es fuer einen Fehler.
            lbl_empty = QLabel(tr("tools_filter_empty"))
            lbl_empty.setStyleSheet(
                "color:#7b88a1; font-size:12px; font-style:italic; padding:16px;")
            lbl_empty.setWordWrap(True)
            lbl_empty.setVisible(False)
            page_v.addWidget(lbl_empty)
            page_v.addStretch()
            self.tools_empty_labels[page] = lbl_empty
            self.tools_subtabs.addTab(widget, tr(f"tools_{page}"))
        self.set_tools_list_update(self._tools_list_update)

    def _build_tool_card(self, tool, page="apps"):
        """Baut eine einzelne Tool-Karte — kompaktes Design."""
        from PySide6.QtWidgets import QFrame

        card = QFrame()
        card.setObjectName("toolcard")
        featured = bool(tool.get("featured"))
        if featured:
            # Hervorgehobene Karte: kräftigerer Rahmen + leicht abgesetzter
            # Hintergrund in der Nord-Frost-Akzentfarbe.
            card.setStyleSheet("""
                QFrame#toolcard {
                    background-color: #252b34;
                    border-radius: 6px;
                    border: 1px solid #88c0d0;
                }
            """)
        else:
            card.setStyleSheet("""
                QFrame#toolcard {
                    background-color: #21252b;
                    border-radius: 6px;
                    border: 1px solid #2e3440;
                }
            """)
        card_layout = QVBoxLayout(card)
        card_layout.setContentsMargins(8, 6, 8, 6)
        card_layout.setSpacing(3)

        # Zeile 1: Name + Version + Update + Status + Link
        top_row = QHBoxLayout()
        top_row.setSpacing(4)

        lbl_name = QLabel(tool["name"])
        lbl_name.setStyleSheet("font-size: 12px; font-weight: bold; color: #eceff4;")
        top_row.addWidget(lbl_name)

        # ★-Badge für hervorgehobene (eigene) Tools direkt hinter dem Namen.
        if featured:
            lbl_badge = QLabel("★")
            lbl_badge.setToolTip(tr("tools_featured_tip"))
            lbl_badge.setStyleSheet("color: #ebcb8b; font-size: 12px; font-weight: bold;")
            top_row.addWidget(lbl_badge)

        lbl_version = QLabel("")
        lbl_version.setStyleSheet("color: #4c566a; font-size: 10px; font-family: monospace;")
        top_row.addWidget(lbl_version)

        top_row.addStretch()

        lbl_update = QLabel("")
        lbl_update.setStyleSheet("color: #ebcb8b; font-size: 10px; font-weight: bold;")
        top_row.addWidget(lbl_update)

        lbl_status = QLabel(tr("tools_unknown"))
        lbl_status.setStyleSheet("color: #7b88a1; font-size: 10px; font-style: italic;")
        top_row.addWidget(lbl_status)

        if tool.get("link"):
            btn_link = QPushButton("🌐")
            btn_link.setFixedSize(24, 24)
            btn_link.setStyleSheet("""
                QPushButton { background-color: #3b4252; color: #88c0d0; font-size: 11px;
                              border-radius: 4px; border: none; padding: 0px; }
                QPushButton:hover { background-color: #4c566a; }
            """)
            btn_link.setToolTip(tool["link"])
            btn_link.clicked.connect(lambda _, url=tool["link"]: self._open_url(url))
            top_row.addWidget(btn_link)

        card_layout.addLayout(top_row)

        # Zeile 2: Beschreibung — lesbar, bricht um
        # Sprache beachten: beim Aufbau der Karte muss schon die gewaehlte
        # Sprache gelten, nicht erst nach einem Sprachwechsel.
        lang = get_language()
        lbl_desc = QLabel(tool_text(tool, "desc", lang))
        lbl_desc.setStyleSheet("color: #d8dee9; font-size: 11px;")
        lbl_desc.setWordWrap(True)
        lbl_desc.setMinimumWidth(0)
        card_layout.addWidget(lbl_desc)

        # Zeile 2b: Optionaler Hinweis (z. B. Installations-Info für Nicht-Arch-
        # Nutzer bei Tools ohne AppImage/Flatpak) — klein, kursiv, gelb.
        lbl_note = None
        if tool.get("note"):
            lbl_note = QLabel(tool_text(tool, "note", lang))
            lbl_note.setStyleSheet("color: #ebcb8b; font-size: 10px; font-style: italic;")
            lbl_note.setWordWrap(True)
            lbl_note.setMinimumWidth(0)
            lbl_note.setTextInteractionFlags(Qt.TextSelectableByMouse)
            card_layout.addWidget(lbl_note)

        # Zeile 3: Startbefehl (nur wenn installiert)
        cmd_row = QHBoxLayout()
        cmd_row.setSpacing(4)

        txt_cmd = QLineEdit(tool["start_cmd"])
        txt_cmd.setReadOnly(True)
        txt_cmd.setFixedHeight(22)
        txt_cmd.setStyleSheet("""
            QLineEdit {
                background-color: #1e222a; border: 1px solid #3b4252;
                border-radius: 3px; padding: 0px 6px;
                color: #a3be8c; font-family: monospace; font-size: 10px;
            }
        """)

        btn_copy = QPushButton(tr("tools_copy"))
        btn_copy.setFixedHeight(22)
        btn_copy.setFixedWidth(65)
        btn_copy.setStyleSheet("""
            QPushButton { background-color: #3b4252; color: #d8dee9; font-size: 10px;
                          padding: 0px; border-radius: 3px; border: none; }
            QPushButton:hover { background-color: #4c566a; }
        """)
        btn_copy.clicked.connect(lambda _, t=tool["start_cmd"]: self._copy_to_clipboard(t))

        # Starten direkt aus der Karte. Steht in derselben Zeile wie der
        # Startbefehl und ist damit automatisch nur sichtbar, wenn das
        # Werkzeug installiert ist (cmd_widget).
        btn_start = QPushButton(tr("tools_start_btn"))
        btn_start.setCursor(Qt.PointingHandCursor)
        btn_start.setFixedHeight(22)
        btn_start.setFixedWidth(80)
        btn_start.setToolTip(tr("tools_start_tip"))
        btn_start.setStyleSheet("""
            QPushButton { background-color: #4c6a4c; color: #eceff4; font-size: 10px;
                          padding: 0px; border-radius: 3px; border: none; }
            QPushButton:hover { background-color: #5e8158; }
            QPushButton:disabled { background-color: #2e3440; color: #4c566a; }
        """)

        cmd_row.addWidget(txt_cmd)
        cmd_row.addWidget(btn_start)
        cmd_row.addWidget(btn_copy)

        cmd_widget = QWidget()
        cmd_widget.setLayout(cmd_row)
        cmd_widget.setVisible(False)
        card_layout.addWidget(cmd_widget)

        # Zeile 4: Methoden-Auswahl (AppImage / yay / paru) — nur sichtbar, wenn >1 Option
        combo_method = QComboBox()
        combo_method.setFixedHeight(24)
        combo_method.setStyleSheet("""
            QComboBox { background-color: #2e3440; color: #d8dee9; font-size: 10px;
                        border: 1px solid #3b4252; border-radius: 3px; padding: 0px 6px; }
            QComboBox:hover { border-color: #5e81ac; }
            QComboBox QAbstractItemView { background-color: #2e3440; color: #d8dee9;
                        selection-background-color: #5e81ac; }
        """)
        combo_method.setVisible(False)
        card_layout.addWidget(combo_method)

        # Zeile 5: Install-Button — kompakt
        btn_install = QPushButton(tr("tools_install_btn"))
        btn_install.setFixedHeight(26)
        btn_install.setStyleSheet("""
            QPushButton { background-color: #5e81ac; color: white; font-weight: bold;
                          font-size: 11px; border-radius: 4px; border: none; }
            QPushButton:hover { background-color: #81a1c1; }
            QPushButton:disabled { background-color: #3b4252; color: #4c566a; }
        """)
        btn_replace = None
        if tool.get("replaces"):
            btn_replace = QPushButton(tr("tools_replace_btn").format(name=tool["replaces"]))
            btn_replace.setCursor(Qt.PointingHandCursor)
            btn_replace.setFixedHeight(26)
            btn_replace.setToolTip(tr("tools_replace_tip"))
            btn_replace.setStyleSheet("""
                QPushButton { background-color: #b48ead; color: white; font-weight: bold;
                              font-size: 11px; border-radius: 4px; border: none; }
                QPushButton:hover { background-color: #c9a6c2; }
                QPushButton:disabled { background-color: #3b4252; color: #4c566a; }
            """)
            btn_replace.setVisible(False)
            install_row = QHBoxLayout()
            install_row.setSpacing(6)
            install_row.addWidget(btn_install, 1)
            install_row.addWidget(btn_replace, 1)
            card_layout.addLayout(install_row)
        else:
            card_layout.addWidget(btn_install)

        # Tools ohne jeden Installationsweg von hier aus (XR HOTAS: nur ueber
        # cargo, VIVE Hub: nur als Tarball von HTC) bekommen statt des toten
        # Install-Knopfes einen Knopf zum Repository. Der Hinweistext darueber
        # nennt den echten Weg, und von dort kommt man mit einem Klick hin,
        # statt die URL aus dem kleinen 🌐-Knopf fischen zu muessen.
        btn_github = None
        if not tool.get("install_methods", ["aur"]) and tool.get("link"):
            btn_install.setVisible(False)
            btn_github = QPushButton("  " + tr("tools_open_github"))
            btn_github.setCursor(Qt.PointingHandCursor)
            btn_github.setFixedHeight(26)
            gh_icon = os.path.join(os.path.dirname(__file__), "..",
                                   "assets", "github-mark.svg")
            if os.path.exists(gh_icon):
                from PySide6.QtGui import QIcon
                btn_github.setIcon(QIcon(gh_icon))
                btn_github.setIconSize(QSize(14, 14))
            btn_github.setStyleSheet("""
                QPushButton { background-color: #3b4252; color: #d8dee9; font-weight: bold;
                              font-size: 11px; border-radius: 4px; border: 1px solid #4c566a; }
                QPushButton:hover { background-color: #4c566a; border-color: #88c0d0; }
            """)
            btn_github.setToolTip(tool["link"])
            btn_github.clicked.connect(lambda _, url=tool["link"]: self._open_url(url))
            card_layout.addWidget(btn_github)

        self.tool_cards[tool["key"]] = {
            "pkg":          tool["pkg"],
            "tool":         tool,
            "card":         card,
            "page":         page,
            "category":     tool.get("category", "misc"),
            "lbl_status":   lbl_status,
            "lbl_version":  lbl_version,
            "lbl_update":   lbl_update,
            "lbl_desc":     lbl_desc,
            "lbl_note":     lbl_note,
            "btn_install":  btn_install,
            "btn_replace":  btn_replace,
            "btn_copy":     btn_copy,
            "btn_start":    btn_start,
            "cmd_widget":   cmd_widget,
            "combo_method": combo_method,
            "start_cmd":    tool["start_cmd"],
        }

        return card

    def _open_url(self, url):
        import subprocess
        subprocess.Popen(["xdg-open", url])

    def _copy_to_clipboard(self, text):
        from PySide6.QtWidgets import QApplication
        QApplication.clipboard().setText(text)
