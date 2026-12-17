#!/usr/bin/env python3
"""
core/tabs/tools_mixin.py — Tools-Tab
====================================
Ausgelagert aus core/main.py (siehe games_mixin.py fuer die Begruendung).

Zustaendig fuer: Statuskarten der VR-Zusatzprogramme (WayVR, VRCX,
ProtonPlus, OSC-DreamChatbox, OSC Leash ...), Installation und Entfernung
ueber AppImage, Flatpak oder Paketmanager, sowie den Update-Check.

Auch das ist ein MIXIN — self.ui und die Worker-Attribute stammen aus VRApp.
"""

import os

from PySide6.QtWidgets import QMessageBox
from PySide6.QtCore import QThread, Signal as QtSignal

import appimage_installer as appimg
import programs
import paths
import steam_tools
import tool_icons
from appimage_installer import AppImageInstallWorker
import cargo_installer
from cargo_installer import CargoInstallWorker
from script_installer import ScriptInstallWorker
import source_installer
from source_installer import SourceInstallWorker
from install_worker import InstallWorker, RemoveWorker, RpmInstallWorker, ToolsListWorker
from jsonio import read_json, update_json, write_json_atomic
from translations import tr, get_language

from logging_setup import get_logger

log = get_logger("tools_tab")


# --------------------------------------------------------------------------- #
#  Hintergrund-Worker des Tools-Tabs
# --------------------------------------------------------------------------- #
# Umgezogen aus core/main.py — siehe games_mixin.py zur Begruendung.

ROOT_DIR = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


class IconFetchWorker(QThread):
    """Laedt ein Tool-Icon, damit das Fenster dabei bedienbar bleibt."""
    done = QtSignal(str, bool, bool)         # key, Erfolg, manuell

    def __init__(self, tool, manual):
        super().__init__()
        self._tool = tool
        self._manual = manual

    def run(self):
        self.done.emit(self._tool["key"], tool_icons.download(self._tool), self._manual)


class ToolsStatusWorker(QThread):
    """Prüft den Status aller Tools im Hintergrund — ein Signal pro Tool (voller Bericht)."""
    result_signal = QtSignal(str, object)  # key, status-dict

    def __init__(self, tools: dict):
        super().__init__()
        self.tools = tools  # {key: tool_dict}

    def run(self):
        import appimage_installer as appimg
        for key, tool in self.tools.items():
            try:
                status = appimg.compute_status(tool)
            except Exception:
                status = {}
            self.result_signal.emit(key, status)


class ToolsTabMixin:
    """Alles rund um den Tools-Tab. Wird von VRApp geerbt."""

    # ------------------------------------------------------------------ #
    #  Filter: Suche / Kategorie / Installationsstatus
    # ------------------------------------------------------------------ #
    # Reihenfolge der Status-Auswahl. Der interne Schluessel wird ueber
    # QComboBox.currentData transportiert, damit ein Sprachwechsel die
    # getroffene Auswahl nicht verliert (die Beschriftung aendert sich, die
    # Daten nicht).
    TOOL_STATUS_FILTERS = ("all", "installed", "missing", "update")

    def setup_tools_filter(self):
        """Fuellt die beiden Auswahlfelder und haengt die Signale an."""
        ui = self.ui
        if not hasattr(ui, "tools_search"):
            return

        # Kategorien kommen aus den Tools selbst, nicht aus einer festen
        # Liste: ein neues Tool mit neuer Kategorie in der tools.json soll
        # ohne Code-Aenderung im Filter auftauchen.
        cats = sorted({c.get("category", "misc") for c in ui.tool_cards.values()})
        ui.tools_filter_category.blockSignals(True)
        ui.tools_filter_category.clear()
        ui.tools_filter_category.addItem(tr("tools_cat_all"), "all")
        for c in cats:
            # Unbekannte Kategorien bekommen ihren Rohnamen statt eines
            # leeren Eintrags — tr() liefert fuer fehlende Schluessel sonst
            # nichts Brauchbares.
            label = tr(f"tools_cat_{c}") or c
            if label == f"tools_cat_{c}":
                label = c
            ui.tools_filter_category.addItem(label, c)
        ui.tools_filter_category.blockSignals(False)

        ui.tools_filter_status.blockSignals(True)
        ui.tools_filter_status.clear()
        for key in self.TOOL_STATUS_FILTERS:
            ui.tools_filter_status.addItem(tr(f"tools_status_{key}"), key)
        ui.tools_filter_status.blockSignals(False)

        ui.tools_search.textChanged.connect(self.apply_tools_filter)
        ui.tools_filter_category.currentIndexChanged.connect(self.apply_tools_filter)
        ui.tools_filter_status.currentIndexChanged.connect(self.apply_tools_filter)
        self.apply_tools_filter()

    def _tool_install_state(self, card):
        """'installed' | 'update' | 'missing' fuer eine Karte.

        Gelesen wird der Status, den _render_tool_card zuletzt gesetzt hat.
        Bewusst kein eigener Check: der wuerde bei jedem Tastendruck im
        Suchfeld ueber alle Tools laufen.
        """
        st = card.get("status") or {}
        installed = (st.get("appimage_installed") or st.get("pm_installed")
                     or st.get("flatpak_installed") or st.get("cargo_installed")
                     or st.get("source_installed") or st.get("steam_installed"))
        if not installed:
            return "missing"
        if (st.get("appimage_has_update") or st.get("pm_has_update")
                or st.get("cargo_has_update") or st.get("source_has_update")):
            return "update"
        return "installed"

    def apply_tools_filter(self):
        """Blendet die Tool-Karten nach Suchtext, Kategorie und Status ein/aus."""
        ui = self.ui
        if not hasattr(ui, "tools_search"):
            return
        needle = ui.tools_search.text().strip().lower()
        cat = ui.tools_filter_category.currentData() or "all"
        want = ui.tools_filter_status.currentData() or "all"
        lang = get_language()

        visible = {"apps": 0, "osc": 0}
        total = 0
        for key, card in ui.tool_cards.items():
            widget = card.get("card")
            if widget is None:
                continue
            total += 1
            tool = card.get("tool", {})

            # Gesucht wird ueber Name, Schluessel, Paketname UND Beschreibung.
            # Nur der Name waere zu wenig: wer "tracker" tippt, meint das
            # Thema, nicht ein Tool, das zufaellig so heisst.
            desc = programs.tool_text(tool, "desc", lang)
            haystack = " ".join([
                str(tool.get("name", "")), str(key), str(tool.get("pkg", "")),
                str(card.get("category", "")), str(desc),
            ]).lower()

            ok = (not needle or needle in haystack)
            if ok and cat != "all":
                ok = card.get("category", "misc") == cat
            if ok and want != "all":
                state = self._tool_install_state(card)
                # "Installiert" schliesst Karten mit verfuegbarem Update ein —
                # die sind ja installiert. "Update verfuegbar" ist die
                # engere Auswahl darunter.
                ok = (state in ("installed", "update")) if want == "installed" \
                    else (state == want)

            widget.setVisible(ok)
            if ok:
                visible[card.get("page", "apps")] = visible.get(card.get("page", "apps"), 0) + 1

        shown = sum(visible.values())
        ui.lbl_tools_count.setText(tr("tools_filter_count").format(shown=shown, total=total))
        if hasattr(ui, "lbl_tools_empty_apps"):
            ui.lbl_tools_empty_apps.setVisible(visible.get("apps", 0) == 0)
        if hasattr(ui, "lbl_tools_empty_osc"):
            ui.lbl_tools_empty_osc.setVisible(visible.get("osc", 0) == 0)
        self._show_tools_page_with_results(visible)

    def _show_tools_page_with_results(self, visible):
        """Ist der offene Unterreiter leer, zum anderen wechseln, wenn dort Treffer sind."""
        tabs = self.ui.tools_subtabs
        pages = ("apps", "osc")
        current = tabs.currentIndex()
        other = 1 - current
        if not visible.get(pages[current], 0) and visible.get(pages[other], 0):
            tabs.setCurrentIndex(other)

    def check_tools_status(self):
        """Lädt den Status aus dem Cache (programs.json) und zeigt ihn sofort an."""
        cache = self._load_programs_cache()
        for key, card in self.ui.tool_cards.items():
            entry = cache.get(key)
            if entry is None:
                card["lbl_status"].setText(tr("tools_unknown"))
                card["lbl_status"].setStyleSheet("color: #7b88a1; font-size: 12px; font-style: italic;")
                card["lbl_version"].setText("")
                card["lbl_update"].setText("")
                card["btn_install"].setText(tr("tools_install_btn"))
                card["btn_install"].setEnabled(bool(card.get("methods")))
                card["cmd_widget"].setVisible(False)
                card["status"] = {}
            else:
                self._render_tool_card(key, entry)
        # Der Status-Filter arbeitet auf card["status"], das gerade neu
        # gesetzt wurde — ohne diesen Aufruf zeigte "Nicht installiert"
        # weiter den Stand von vor dem Cache-Laden.
        self.apply_tools_filter()

    def _render_tool_card(self, key, status):
        """Zentrale UI-Logik einer Tool-Karte aus dem Status-Dict."""
        card = self.ui.tool_cards.get(key)
        if not card:
            return
        if not isinstance(status, dict):
            status = {}
        card["status"] = status

        appimage_inst = status.get("appimage_installed", False)
        appimage_ver  = status.get("appimage_version", "")
        appimage_upd  = status.get("appimage_has_update", False)
        pm_inst       = status.get("pm_installed", False)
        pm_helper     = status.get("pm_helper", "")
        pm_ver        = status.get("pm_version", "")
        pm_upd        = status.get("pm_has_update", False)
        flatpak_inst  = status.get("flatpak_installed", False)
        flatpak_ver   = status.get("flatpak_version", "")
        cargo_inst    = status.get("cargo_installed", False)
        cargo_ver     = status.get("cargo_version", "")
        cargo_upd     = status.get("cargo_has_update", False)
        source_inst   = status.get("source_installed", False)
        source_ver    = status.get("source_version", "")
        source_upd    = status.get("source_has_update", False)
        script_inst   = status.get("script_installed", False)
        steam_inst    = status.get("steam_installed", False)
        config_ok     = status.get("config_present", False)

        methods = card.get("methods") or []
        combo = card.get("combo_method")

        btn = card["btn_install"]
        st = card["lbl_status"]

        # Dropdown nur zeigen, wenn Auswahl besteht UND noch installiert/aktualisiert werden kann
        show_combo = (combo is not None and len(methods) >= 2
                      and not appimage_inst and not pm_inst and not flatpak_inst
                      and not cargo_inst and not source_inst and not script_inst
                      and not steam_inst)
        if combo is not None:
            combo.setVisible(show_combo)

        if appimage_inst:
            card["lbl_version"].setText(appimage_ver or "")
            st.setText(tr("tools_appimage_ok"))
            st.setStyleSheet("color: #a3be8c; font-size: 12px; font-weight: bold;")
            card["cmd_widget"].setVisible(True)
            if appimage_upd:
                card["lbl_update"].setText(tr("tools_update"))
                btn.setText(tr("tools_update_btn"))   # ⬆ Aktualisieren
            else:
                card["lbl_update"].setText("")
                btn.setText(tr("tools_delete"))         # 🗑 Löschen
            btn.setEnabled(True)

        elif cargo_inst:
            # Wie AppImage: liegt komplett im eigenen Tool-Ordner, also
            # Loeschen ohne sudo; bei neuer Version auf crates.io -> Update.
            card["lbl_version"].setText(f"v{cargo_ver}" if cargo_ver else "")
            st.setText(tr("tools_cargo_ok"))
            st.setStyleSheet("color: #a3be8c; font-size: 12px; font-weight: bold;")
            card["cmd_widget"].setVisible(True)
            if cargo_upd:
                card["lbl_update"].setText(tr("tools_update"))
                btn.setText(tr("tools_update_btn"))
            else:
                card["lbl_update"].setText("")
                btn.setText(tr("tools_delete"))
            btn.setEnabled(True)

        elif source_inst:
            # Wie Cargo: eigener Tool-Ordner, Loeschen ohne sudo; neuer
            # Commit im Branch -> Update (baut neu).
            card["lbl_version"].setText(source_ver)
            st.setText(tr("tools_source_ok"))
            st.setStyleSheet("color: #a3be8c; font-size: 12px; font-weight: bold;")
            card["cmd_widget"].setVisible(True)
            if source_upd:
                card["lbl_update"].setText(tr("tools_update"))
                btn.setText(tr("tools_update_btn"))
            else:
                card["lbl_update"].setText("")
                btn.setText(tr("tools_delete"))
            btn.setEnabled(True)

        elif script_inst:
            # Per Projekt-Skript installiert: Loeschen laeuft ueber dasselbe
            # Skript ("uninstall"), Updates bringt das Projekt selbst mit.
            card["lbl_version"].setText("")
            card["lbl_update"].setText("")
            st.setText(tr("tools_script_ok"))
            st.setStyleSheet("color: #a3be8c; font-size: 12px; font-weight: bold;")
            card["cmd_widget"].setVisible(True)
            btn.setText(tr("tools_delete"))
            btn.setEnabled(True)

        elif pm_inst:
            card["lbl_version"].setText(f"v{pm_ver}" if pm_ver else "")
            card["lbl_update"].setText(tr("tools_update") if pm_upd else "")
            st.setText(tr("tools_pm_ok").format(helper=pm_helper))
            st.setStyleSheet("color: #a3be8c; font-size: 12px; font-weight: bold;")
            # Per yay/paru installiert -> der Knopf wird zum Löschen-Knopf.
            # Nach dem Entfernen erkennt _refresh_single_tool (yay -Q) den
            # neuen Zustand und die Karte springt auf 'Nicht installiert'.
            btn.setText(tr("tools_delete"))
            btn.setEnabled(True)
            card["cmd_widget"].setVisible(True)

        elif flatpak_inst:
            card["lbl_version"].setText(flatpak_ver or "")
            card["lbl_update"].setText("")
            st.setText(tr("tools_flatpak_ok"))
            st.setStyleSheet("color: #a3be8c; font-size: 12px; font-weight: bold;")
            btn.setText(tr("tools_already"))
            btn.setEnabled(False)
            card["cmd_widget"].setVisible(True)

        elif steam_inst:
            # Entfernen und Updates laufen ueber Steam.
            card["lbl_version"].setText("")
            card["lbl_update"].setText("")
            st.setText(tr("tools_steam_ok"))
            st.setStyleSheet("color: #a3be8c; font-size: 12px; font-weight: bold;")
            btn.setText(tr("tools_delete"))
            btn.setEnabled(True)
            card["cmd_widget"].setVisible(True)

        elif config_ok:
            card["lbl_version"].setText("")
            card["lbl_update"].setText("")
            st.setText(tr("tools_native"))
            st.setStyleSheet("color: #ebcb8b; font-size: 12px; font-weight: bold;")
            btn.setText(tr("tools_install_btn"))
            btn.setEnabled(bool(methods))
            card["cmd_widget"].setVisible(True)

        else:
            card["lbl_version"].setText("")
            card["lbl_update"].setText("")
            if methods:
                st.setText(tr("tools_not_installed"))
                st.setStyleSheet("color: #7b88a1; font-size: 12px; font-style: italic;")
                btn.setText(tr("tools_install_btn"))
                btn.setEnabled(True)
            else:
                # keine Methode verfügbar (z. B. AUR-Tool ohne yay/paru / nicht Arch)
                st.setText(tr("tools_no_method"))
                st.setStyleSheet("color: #bf616a; font-size: 12px; font-style: italic;")
                btn.setText(tr("tools_install_btn"))
                btn.setEnabled(False)
            card["cmd_widget"].setVisible(False)

    def _apply_tool_status(self, key, status):
        """Vom Worker pro Tool aufgerufen: Cache aktualisieren + rendern."""
        card = self.ui.tool_cards.get(key)
        if not card:
            return
        if not isinstance(status, dict):
            status = {}
        cache = self._load_programs_cache()
        cache[key] = status
        self._save_programs_cache(cache)
        self._render_tool_card(key, status)
        self._update_replace_buttons()
        # Nach Installation/Entfernung kann die Karte aus dem aktiven
        # Status-Filter herausfallen (oder neu hineinfallen).
        self.apply_tools_filter()
        # Controls-Tab mitziehen (z. B. hier geloescht -> Schalter aus).
        if hasattr(self, "on_control_tool_status"):
            self.on_control_tool_status(key, status)

    def start_tools_update_check(self):
        """Startet den echten Versions-Check im Hintergrund."""
        import time
        if hasattr(self, '_tools_status_worker') and self._tools_status_worker is not None:
            if self._tools_status_worker.isRunning():
                return  # Läuft bereits
        self._last_tools_check_ts = time.time()

        self.ui.btn_tools_check.setEnabled(False)
        self.ui.btn_tools_check.setText("⏳ " + tr("tools_checking"))

        for key, card in self.ui.tool_cards.items():
            card["lbl_status"].setText(tr("tools_checking"))
            card["lbl_status"].setStyleSheet("color: #ebcb8b; font-size: 12px; font-style: italic;")

        tools = {key: card.get("tool", {"pkg": card["pkg"]})
                 for key, card in self.ui.tool_cards.items()}
        self._tools_status_worker = ToolsStatusWorker(tools)
        self._tools_status_worker.result_signal.connect(self._apply_tool_status)
        self._tools_status_worker.finished.connect(self._on_tools_check_done)
        self._tools_status_worker.start()

    def _on_tools_check_done(self):
        self.ui.btn_tools_check.setEnabled(True)
        self.ui.btn_tools_check.setText(tr("tools_check_btn"))
        self._tools_status_worker = None

    # ------------------------------------------------------------------ #
    #  Werkzeugliste (config/tools.json) von GitHub
    # ------------------------------------------------------------------ #
    def check_tools_list_update(self):
        """Stiller Check beim Start: liegt auf GitHub eine neuere Liste?"""
        from main import startup_netcheck_disabled
        if startup_netcheck_disabled():
            return
        self._tools_list_check_worker = ToolsListWorker(mode="check")
        self._tools_list_check_worker.check_result.connect(self._on_tools_list_checked)
        self._tools_list_check_worker.start()

    def _on_tools_list_checked(self, available, remote_version):
        """Pfeil in der Seitenleiste und Knopf im Tools-Tab ein-/ausblenden."""
        self.ui.set_tools_list_update(remote_version if available else "")

    def start_tools_list_update(self):
        """Klick auf „Tools-Liste aktualisieren“."""
        # Der Tab wird danach neu gebaut — nicht mitten in einer Installation,
        # deren Fortschritt auf einer der Karten steht.
        worker = getattr(self, "tool_worker", None)
        if worker is not None and worker.isRunning():
            QMessageBox.information(self, tr("tools_title"), tr("tools_list_busy"))
            return
        self.ui.btn_tools_list_update.setEnabled(False)
        self.ui.btn_tools_list_update.setText("⏳ " + tr("tools_list_updating"))
        self._tools_list_dl_worker = ToolsListWorker(mode="download")
        self._tools_list_dl_worker.apply_result.connect(self._on_tools_list_updated)
        self._tools_list_dl_worker.start()

    def _on_tools_list_updated(self, ok, _version):
        if not ok:
            self.ui.btn_tools_list_update.setEnabled(True)
            self.ui.btn_tools_list_update.setText(tr("tools_list_update_btn"))
            QMessageBox.warning(self, tr("tools_title"), tr("tools_list_update_failed"))
            return
        programs.reload_tools_config()
        self.ui.set_tools_list_update("")
        self.ui.reset_tools_tab()
        self._ensure_tools_ui()
        self.check_tools_status()

    def _load_programs_cache(self) -> dict:
        """Gemerkte Tool-Versionen (verhindert, dass beim Start alles neu
        vom Netz geprüft werden muss)."""
        data = read_json(paths.config_file("programs.json"), default={})
        return data if isinstance(data, dict) else {}

    def _save_programs_cache(self, data: dict):
        if not write_json_atomic(paths.config_file("programs.json"), data):
            log.warning("programs.json konnte nicht geschrieben werden.")

    def _populate_method_combo(self, card):
        """Füllt das Methoden-Dropdown einer Karte (AppImage/yay/paru) und wählt vor."""
        tool = card.get("tool", {})
        combo = card.get("combo_method")
        if combo is None:
            return
        methods = appimg.detect_install_methods(tool)
        card["methods"] = methods
        labels = {"appimage": "AppImage", "yay": "yay", "paru": "paru", "shelly": "Shelly",
                  "flatpak": "Flatpak", "rpm": "RPM (dnf)", "cargo": "Cargo",
                  "script": tr("tools_method_script"), "source": tr("tools_method_source"),
                  "steam": "Steam"}
        combo.blockSignals(True)
        combo.clear()
        for mthd in methods:
            combo.addItem(labels.get(mthd, mthd), mthd)
        default = appimg.default_method(methods)
        if default:
            idx = combo.findData(default)
            if idx >= 0:
                combo.setCurrentIndex(idx)
        combo.blockSignals(False)
        combo.setVisible(len(methods) >= 2)

    def _selected_method(self, card):
        """Aktuell im Dropdown gewählte Methode (oder die einzige verfügbare)."""
        combo = card.get("combo_method")
        methods = card.get("methods") or appimg.detect_install_methods(card.get("tool", {}))
        if combo is not None and combo.count() > 0:
            data = combo.currentData()
            if data:
                return data
        return appimg.default_method(methods)

    def on_tool_action(self, key):
        """Dispatcher des Karten-Buttons: Installieren / Aktualisieren / Löschen."""
        card = self.ui.tool_cards.get(key)
        if not card:
            return
        status = card.get("status", {}) or {}
        # AppImage installiert + kein Update -> Löschen
        if status.get("appimage_installed") and not status.get("appimage_has_update"):
            self.delete_tool(key)
        elif status.get("cargo_installed") and not status.get("cargo_has_update"):
            self.delete_tool(key)
        elif status.get("source_installed") and not status.get("source_has_update"):
            self.delete_tool(key)
        elif status.get("script_installed"):
            self.remove_tool_script(key)
        elif status.get("pm_installed"):
            # Per yay/paru installiert -> Paket entfernen
            self.remove_tool_pm(key)
        elif status.get("steam_installed"):
            self._open_in_steam(key, steam_tools.uninstall)
        else:
            # sonst Installieren bzw. Aktualisieren (per gewählter Methode)
            self.install_tool(key)

    def start_tool(self, key):
        """
        Installiertes Werkzeug aus seiner Karte heraus starten.

        Der Knopf sitzt in derselben Zeile wie der Startbefehl und ist damit
        nur zu sehen, wenn das Werkzeug installiert ist. Trotzdem kann der
        Befehl fehlen (per Hand geloescht, Paket kaputt) — dann kommt eine
        Meldung statt eines stillen Nichts.
        """
        import tool_launcher

        card = self.ui.tool_cards.get(key)
        if not card:
            return
        tool = card.get("tool", {})
        status = card.get("status", {}) or {}
        name = tool.get("name", key)

        terminal = None
        if tool_launcher.wants_terminal(tool):
            from install_worker import find_terminal
            terminal = find_terminal()

        try:
            tool_launcher.start(tool, status, terminal=terminal,
                                texts={"exit_code": tr("controls_exit_code"),
                                       "press_enter": tr("controls_press_enter")})
        except FileNotFoundError:
            QMessageBox.warning(self, name, tr("tools_start_missing").format(
                cmd=tool.get("start_cmd", key)))
        except RuntimeError:
            QMessageBox.warning(self, name, tr("tools_cargo_no_terminal"))
        except OSError as exc:
            log.warning("Start von %s fehlgeschlagen: %s", key, exc)
            QMessageBox.warning(self, name, str(exc))

    def install_tool(self, key):
        """Installiert/aktualisiert ein Tool — per gewählter Methode (AppImage/yay/paru)."""
        card = self.ui.tool_cards.get(key)
        if not card:
            return
        tool = card.get("tool", {})
        status = card.get("status", {}) or {}
        method = self._selected_method(card)
        if not method:
            QMessageBox.information(self, tool.get("name", key), tr("tools_no_method"))
            return

        updating = bool((status.get("appimage_installed") and status.get("appimage_has_update"))
                        or (status.get("cargo_installed") and status.get("cargo_has_update"))
                        or (status.get("source_installed") and status.get("source_has_update")))
        if status.get("cargo_installed"):
            # Update eines Cargo-Tools laeuft immer ueber Cargo — egal, was im
            # (dann ausgeblendeten) Dropdown steht.
            method = "cargo"
        elif status.get("source_installed"):
            method = "source"

        # AppImage, aber Config-Ordner schon vorhanden -> vorher warnen (Konflikte vermeiden)
        if method == "appimage" and status.get("config_present") and not status.get("appimage_installed"):
            name = tool.get("name", key)
            hint = appimg.config_path_hint(tool)
            path = f" ({hint})" if hint else ""
            reply = QMessageBox.question(
                self, tr("tools_native_title"),
                tr("tools_native_text").format(name=name, path=path),
                QMessageBox.Yes | QMessageBox.No
            )
            if reply != QMessageBox.Yes:
                self._render_tool_card(key, status)
                return

        if not updating and not self._confirm_install_notice(tool):
            self._render_tool_card(key, status)
            return

        if method == "steam":
            if self._confirm_steam_beta(tool):
                self._open_in_steam(key, steam_tools.install)
            return

        card["btn_install"].setEnabled(False)
        card["btn_install"].setText(tr("tools_updating") if updating else tr("tools_installing"))
        card["lbl_status"].setText("⏳ ...")
        card["lbl_status"].setStyleSheet("color: #ebcb8b; font-size: 12px;")

        if method == "appimage":
            self.tool_worker = AppImageInstallWorker(tool)
            self.tool_worker.status_signal.connect(
                lambda msg, k=key: self._set_tool_status(k, msg)
            )
            self.tool_worker.finished_signal.connect(
                lambda success, k=key: self.on_tool_installed(k, success)
            )
            self.tool_worker.start()
        elif method == "rpm":
            # Fedora: RPM aus dem neuesten GitHub-Release, Installation per dnf
            # im Terminal (root noetig).
            self.tool_worker = RpmInstallWorker(tool)
            self.tool_worker.status_signal.connect(
                lambda msg, k=key: self._set_tool_status(k, msg)
            )
            self.tool_worker.finished_signal.connect(
                lambda success, k=key: self.on_tool_installed(k, success)
            )
            self.tool_worker.start()
        elif method == "cargo":
            # Sichtbares Terminal: Compiler/Rust nachinstallieren, bauen,
            # verlinken. Bei Fehlern bleibt das Fenster offen.
            self.tool_worker = CargoInstallWorker(tool, lang=get_language())
            self.tool_worker.status_signal.connect(
                lambda msg, k=key: self._set_tool_status(k, msg)
            )
            self.tool_worker.finished_signal.connect(
                lambda success, k=key: self.on_tool_installed(k, success)
            )
            self.tool_worker.start()
        elif method == "source":
            # Wie Cargo: sichtbares Terminal, Build-Pakete nachinstallieren,
            # klonen, bauen, verlinken.
            self.tool_worker = SourceInstallWorker(tool, lang=get_language())
            self.tool_worker.status_signal.connect(
                lambda msg, k=key: self._set_tool_status(k, msg)
            )
            self.tool_worker.finished_signal.connect(
                lambda success, k=key: self.on_tool_installed(k, success)
            )
            self.tool_worker.start()
        elif method == "script":
            # Offizielles Installationsskript des Projekts im Terminal.
            self.tool_worker = ScriptInstallWorker(tool)
            self.tool_worker.status_signal.connect(
                lambda msg, k=key: self._set_tool_status(k, msg)
            )
            self.tool_worker.finished_signal.connect(
                lambda success, k=key: self.on_tool_installed(k, success)
            )
            self.tool_worker.start()
        elif method == "flatpak":
            self.tool_worker = InstallWorker([tool.get("flatpak_id", "")], helper="flatpak")
            self.tool_worker.finished_signal.connect(
                lambda success, k=key: self.on_tool_installed(k, success)
            )
            self.tool_worker.start()
        else:
            # method ist 'yay', 'paru', 'shelly' oder ein eigener AUR-Helfer
            self.tool_worker = InstallWorker([card["pkg"]], helper=method)
            self.tool_worker.finished_signal.connect(
                lambda success, k=key: self.on_tool_installed(k, success)
            )
            self.tool_worker.start()

    def delete_tool(self, key):
        """Entfernt eine AppImage-Installation; fragt zusätzlich nach dem Config-Ordner."""
        card = self.ui.tool_cards.get(key)
        if not card:
            return
        tool = card.get("tool", {})
        name = tool.get("name", key)
        hint = appimg.config_path_hint(tool)
        path = f" ({hint})" if hint else ""

        # Vor dem Löschen fragen, ob auch der Konfigurationsordner mit entfernt werden soll
        also_config = False
        if tool.get("config_dirs"):
            reply = QMessageBox.question(
                self, tr("tools_delete_config_title"),
                tr("tools_delete_config_text").format(name=name, path=path),
                QMessageBox.Yes | QMessageBox.No
            )
            also_config = (reply == QMessageBox.Yes)

        card["btn_install"].setEnabled(False)
        card["btn_install"].setText(tr("tools_deleting"))

        # Cargo-Tool: Ordner + Startbefehl. Sonst AppImage, Symlink und
        # Desktop-Eintrag.
        try:
            if (card.get("status") or {}).get("cargo_installed"):
                cargo_installer.uninstall(tool)
            elif (card.get("status") or {}).get("source_installed"):
                source_installer.uninstall(tool)
            else:
                appimg.uninstall(tool)
        except Exception as e:
            log.warning(f"[Tools] Löschen fehlgeschlagen: {e}")

        # Config-Ordner nur auf Wunsch
        if also_config:
            try:
                appimg.delete_config(tool)
            except Exception as e:
                log.warning(f"[AppImage] Config-Löschen fehlgeschlagen: {e}")

        # Status frisch berechnen und anzeigen
        self._refresh_single_tool(key)

    def remove_tool_script(self, key):
        """Entfernt ein per Projekt-Skript installiertes Tool (Skript mit 'uninstall')."""
        card = self.ui.tool_cards.get(key)
        if not card:
            return
        tool = card.get("tool", {})
        name = tool.get("name", key)
        reply = QMessageBox.question(
            self, tr("tools_script_remove_title"),
            tr("tools_script_remove_text").format(name=name),
            QMessageBox.Yes | QMessageBox.No, QMessageBox.No)
        if reply != QMessageBox.Yes:
            return
        card["btn_install"].setEnabled(False)
        card["btn_install"].setText(tr("tools_deleting"))
        self.tool_worker = ScriptInstallWorker(tool, uninstall=True)
        self.tool_worker.status_signal.connect(
            lambda msg, k=key: self._set_tool_status(k, msg))
        self.tool_worker.finished_signal.connect(
            lambda _ok, k=key: self._refresh_single_tool(k))
        self.tool_worker.start()

    def remove_tool_pm(self, key):
        """
        Entfernt ein per yay/paru installiertes Tool (Tools-Tab, 'Löschen').

        Öffnet ein Terminal mit '{helper} -Rns {pkg}' (sudo-Passwort + Übersicht
        für den Nutzer). Danach wird der Status neu berechnet — yay -Q schlägt
        dann fehl und die Karte springt auf 'Nicht installiert'.
        """
        card = self.ui.tool_cards.get(key)
        if not card:
            return
        tool = card.get("tool", {})
        status = card.get("status", {}) or {}
        name = tool.get("name", key)
        pkg = tool.get("pkg") or card.get("pkg")
        helper = status.get("pm_helper") or "yay"
        if not pkg:
            return

        # Bestätigung vor dem Entfernen
        reply = QMessageBox.question(
            self, tr("tools_pm_remove_title"),
            tr("tools_pm_remove_text").format(name=name, pkg=pkg, helper=helper),
            QMessageBox.Yes | QMessageBox.No, QMessageBox.No)
        if reply != QMessageBox.Yes:
            return

        # Optional den Config-Ordner mit entfernen (wie beim AppImage-Löschen)
        also_config = False
        if tool.get("config_dirs"):
            hint = appimg.config_path_hint(tool)
            path = f" ({hint})" if hint else ""
            reply = QMessageBox.question(
                self, tr("tools_delete_config_title"),
                tr("tools_delete_config_text").format(name=name, path=path),
                QMessageBox.Yes | QMessageBox.No)
            also_config = (reply == QMessageBox.Yes)

        card["btn_install"].setEnabled(False)
        card["btn_install"].setText(tr("tools_deleting"))
        card["lbl_status"].setText("⏳ ...")
        card["lbl_status"].setStyleSheet("color: #ebcb8b; font-size: 12px;")

        self.tool_worker = RemoveWorker([pkg], helper=helper)
        self.tool_worker.finished_signal.connect(
            lambda success, k=key, cfg=also_config: self._on_tool_removed(k, success, cfg)
        )
        self.tool_worker.start()

    def _on_tool_removed(self, key, success, also_config):
        """Callback nach dem Terminal-Entfernen: Config löschen (optional) + Status neu."""
        card = self.ui.tool_cards.get(key)
        if not card:
            return
        tool = card.get("tool", {})
        if success and also_config:
            try:
                appimg.delete_config(tool)
            except Exception as e:
                log.warning(f"[Tools] Config-Löschen fehlgeschlagen: {e}")
        # Immer neu prüfen — auch bei Abbruch im Terminal zeigt die Karte
        # danach den echten Zustand (yay -Q entscheidet, nicht der Returncode).
        self._refresh_single_tool(key)

    # ------------------------------------------------------------------
    #  Ersetzen (z. B. VRCX -> VRCX-0, Feld "replaces" in tools.json)
    # ------------------------------------------------------------------
    @staticmethod
    def _is_tool_installed(status):
        status = status or {}
        return any(status.get(k) for k in (
            "appimage_installed", "pm_installed", "flatpak_installed",
            "cargo_installed", "source_installed", "script_installed", "steam_installed"))

    def _update_replace_buttons(self):
        """Ersetzen-Knopf nur zeigen, wenn das alte Tool installiert ist."""
        for card in self.ui.tool_cards.values():
            btn = card.get("btn_replace")
            if btn is None:
                continue
            old = self.ui.tool_cards.get(card["tool"].get("replaces"))
            if not old:
                btn.setVisible(False)
                continue
            btn.setText(tr("tools_replace_btn").format(name=old["tool"].get("name", "")))
            btn.setVisible(self._is_tool_installed(old.get("status")))

    def replace_tool(self, key):
        """Neues Tool installieren (falls noetig), danach das alte entfernen — ohne dessen Daten."""
        card = self.ui.tool_cards.get(key)
        if not card:
            return
        tool = card.get("tool", {})
        old_key = tool.get("replaces")
        old_card = self.ui.tool_cards.get(old_key)
        if not old_card:
            return
        new_name = tool.get("name", key)
        old_name = old_card["tool"].get("name", old_key)
        text = tr("tools_replace_text").format(old=old_name, new=new_name)
        note = programs.tool_text(tool, "replace_note", get_language())
        if note:
            text += "\n\n" + note
        reply = QMessageBox.question(
            self, tr("tools_replace_title").format(old=old_name, new=new_name), text,
            QMessageBox.Yes | QMessageBox.No, QMessageBox.Yes)
        if reply != QMessageBox.Yes:
            return
        card["btn_replace"].setEnabled(False)
        if self._is_tool_installed(card.get("status")):
            self._remove_replaced_tool(key)
            return
        self._replace_pending = key
        self.install_tool(key)

    def _remove_replaced_tool(self, key):
        """Das alte Tool entfernen, Config/Daten bleiben liegen."""
        card = self.ui.tool_cards.get(key)
        old_key = card["tool"].get("replaces")
        old_card = self.ui.tool_cards.get(old_key)
        status = old_card.get("status") or {}
        old_tool = old_card.get("tool", {})
        if status.get("appimage_installed"):
            try:
                appimg.uninstall(old_tool)
            except Exception as e:
                log.warning(f"[Tools] Ersetzen: Entfernen von {old_key} fehlgeschlagen: {e}")
            self._refresh_single_tool(old_key)
            self._on_replace_finished(key, True)
        elif status.get("pm_installed") and old_tool.get("pkg"):
            helper = status.get("pm_helper") or "yay"
            old_card["btn_install"].setEnabled(False)
            old_card["btn_install"].setText(tr("tools_deleting"))
            self.tool_worker = RemoveWorker([old_tool["pkg"]], helper=helper)
            self.tool_worker.finished_signal.connect(
                lambda ok, k=key, o=old_key: (self._on_tool_removed(o, ok, False),
                                              self._on_replace_finished(k, ok)))
            self.tool_worker.start()
        else:
            QMessageBox.information(
                self, tr("tools_replace_title").format(
                    old=old_tool.get("name", old_key), new=card["tool"].get("name", key)),
                tr("tools_replace_manual").format(old=old_tool.get("name", old_key)))
            self._on_replace_finished(key, False)

    def _on_replace_finished(self, key, success):
        card = self.ui.tool_cards.get(key)
        if not card:
            return
        if card.get("btn_replace") is not None:
            card["btn_replace"].setEnabled(True)
        self._update_replace_buttons()
        if not success:
            return
        old_card = self.ui.tool_cards.get(card["tool"].get("replaces")) or {}
        QMessageBox.information(
            self, card["tool"].get("name", key),
            tr("tools_replace_done").format(
                old=(old_card.get("tool") or {}).get("name", ""),
                new=card["tool"].get("name", key)))

    def _refresh_single_tool(self, key):
        """Berechnet den Status eines einzelnen Tools neu (lokal/PM) und rendert ihn."""
        card = self.ui.tool_cards.get(key)
        if not card:
            return
        tool = card.get("tool", {})
        try:
            status = appimg.compute_status(tool)
        except Exception:
            status = {}
        self._apply_tool_status(key, status)

    def _set_tool_status(self, key, msg):
        """Live-Statustext einer Tool-Karte aktualisieren (AppImage-Fortschritt)."""
        card = self.ui.tool_cards.get(key)
        if not card:
            return
        card["lbl_status"].setText(msg)
        card["lbl_status"].setStyleSheet("color: #ebcb8b; font-size: 12px;")

    def _open_in_steam(self, key, action):
        """Installieren/Entfernen an Steam abgeben, das zeigt seinen eigenen Dialog."""
        card = self.ui.tool_cards[key]
        if action(card["tool"]["steam_appid"]):
            card["lbl_status"].setText(tr("tools_steam_opened"))
            card["lbl_status"].setStyleSheet("color: #ebcb8b; font-size: 12px;")
        else:
            QMessageBox.warning(self, card["tool"].get("name", key), tr("tools_steam_failed"))

    def _confirm_steam_beta(self, tool):
        """Hinweis mit Bild, wenn man in Steam einen Beta-Zweig waehlen muss."""
        beta = tool.get("steam_beta")
        if not beta:
            return True
        box = QMessageBox(self)
        box.setWindowTitle(tool.get("name", ""))
        box.setText(tr("tools_steam_beta_text").format(name=tool.get("name", ""), beta=beta))
        picture = os.path.join(ROOT_DIR, "assets", "steam_vrcft_beta.png")
        if os.path.isfile(picture):
            box.setInformativeText(f'<img src="{picture}" width="520">')
        btn_open = box.addButton(tr("tools_steam_open_btn"), QMessageBox.AcceptRole)
        box.addButton(tr("cancel"), QMessageBox.RejectRole)
        box.exec()
        return box.clickedButton() is btn_open

    def _confirm_install_notice(self, tool):
        """Rueckfrage vor der ersten Installation, wenn tools.json einen
        install_notice hat (z. B. QuestLHSync: welche Brille Root braucht)."""
        text = programs.tool_text(tool, "install_notice", get_language())
        if not text:
            return True
        box = QMessageBox(self)
        box.setIcon(QMessageBox.Warning)
        box.setWindowTitle(tool.get("name", ""))
        box.setText(text)
        btn_install = box.addButton(tr("tools_install_btn"), QMessageBox.AcceptRole)
        box.addButton(tr("cancel"), QMessageBox.RejectRole)
        box.exec()
        return box.clickedButton() is btn_install

    def fetch_tool_icon(self, key, manual=False):
        """Icon in die Warteschlange legen und laden."""
        self._icon_queue.append((key, manual))
        self._start_next_icon()

    def _start_next_icon(self):
        if self._icon_worker is not None or not self._icon_queue:
            return
        key, manual = self._icon_queue.pop(0)
        tool = next((t for t in programs.all_tools() if t.get("key") == key), None)
        if tool is None or not tool_icons.has_url(tool):
            self._start_next_icon()
            return
        worker = IconFetchWorker(tool, manual)
        worker.done.connect(self._on_icon_fetched)
        worker.finished.connect(self._on_icon_worker_finished)
        self._icon_worker = worker
        worker.start()

    def _on_icon_fetched(self, _key, success, manual):
        self._refresh_autostart_rows()
        if manual and not success:
            QMessageBox.warning(self, tr("autostart_row_icon"), tr("autostart_icon_failed"))

    def _on_icon_worker_finished(self):
        """Erst nach wait() freigeben: ein laufender QThread darf nicht abgeraeumt werden."""
        worker = self._icon_worker
        if worker is not None:
            worker.wait()
        self._icon_worker = None
        self._start_next_icon()

    def on_show_autostart_icons_toggled(self, checked):
        """Schalter unter Einstellungen -> Erweitert / System."""
        self._show_autostart_icons = bool(checked)
        if not update_json(paths.config_file("config.json"),
                           {"show_autostart_icons": bool(checked)}):
            log.warning("'Icons anzeigen' konnte nicht gespeichert werden.")
        self._refresh_autostart_rows()

    def on_tool_installed(self, key, success):
        """Callback nach abgeschlossener Tool-Installation/-Aktualisierung."""
        card = self.ui.tool_cards.get(key)
        if not card:
            return
        if success:
            self._refresh_single_tool(key)
            self.fetch_tool_icon(key)
            if getattr(self, "_replace_pending", None) == key:
                self._replace_pending = None
                self._remove_replaced_tool(key)
            # Nach WayVR-Installation: Hinweis auf das bessere UI-Design in den Settings
            if key == "wayvr" and not self.wayvr_install_finished(True):
                QMessageBox.information(self, tr("overlay_popup_title"), tr("overlay_popup_text"))
        else:
            if getattr(self, "_replace_pending", None) == key:
                self._replace_pending = None
                self._on_replace_finished(key, False)
            if key == "wayvr":
                self.wayvr_install_finished(False)
            msg = tr("tools_install_error")
            tool = card.get("tool", {})
            if "cargo" in appimg.supported_methods(tool) \
                    and os.path.exists(cargo_installer.log_path(tool)):
                # Der Nutzer soll wissen, wo er nachlesen kann.
                msg += " — " + cargo_installer.log_path(tool).replace(os.path.expanduser("~"), "~", 1)
            elif "source" in appimg.supported_methods(tool) \
                    and os.path.exists(source_installer.log_path(tool)):
                msg += " — " + source_installer.log_path(tool).replace(os.path.expanduser("~"), "~", 1)
            card["lbl_status"].setText(msg)
            card["lbl_status"].setStyleSheet("color: #bf616a; font-size: 12px;")
            card["btn_install"].setText(tr("tools_retry"))
            card["btn_install"].setEnabled(True)
        # Kam die Installation aus dem Controls-Tab? Dann dort Schalter setzen.
        if hasattr(self, "on_control_install_finished"):
            self.on_control_install_finished(key, success)
        # Kam die Installation vom APK-Knopf (adb fehlte)? Dann dort weiter.
        if hasattr(self, "on_apk_adb_install_finished"):
            self.on_apk_adb_install_finished(key, success)
