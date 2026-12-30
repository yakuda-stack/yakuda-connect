# yakuda-connect (Rust) – Architektur

Stand: 25.12.2026 · Wer hängt mit wem zusammen, was macht welche Datei, und welche Dateien gehören zu welcher Aufgabe.

Ausführliche Erklärungen zu jeder Funktion: `docs/code-karte.html`
Was fertig ist und was noch fehlt: `build.md`

---

## 1. Die Schichten

```
 Oberfläche (Slint)        ui/app-window.slint, ui/tabs/*.slint, ui/lang.slint, locales/*.json
        │  Callbacks ↓   Properties ↑
 Brücke (Rust)             src/tabs/*_tab.rs (nur Tabs), src/widgets/*.rs (Karten/Teile, die kein Tab sind)
        │  ruft Funktionen auf ↓   bekommt Daten ↑
 Logik (Rust)              src/logic/{install,dashboard,first_run,tools,autostart,config,performance,profiles,system}
        │  startet Programme ↓
 System                    src/logic/system/shell.rs → Terminal, pacman/dnf/apt/emerge/flatpak, curl, adb
```

Regel: Ein Klick geht von oben nach unten, das Ergebnis kommt wieder hoch. Slint kennt die Logik nicht, und die Logik kennt Slint nicht. Nur `src/tabs/` verbindet beides.

---

## 2. Ordnerbaum

```
yakuda-connect/
├── Cargo.toml                 Name, Version, Crates (slint, serde, serde_json, rfd, signal-hook, zip, ksni, base64, image)
├── build.rs                   übersetzt ui/app-window.slint beim Bauen in Rust-Code, prüft vorher die drei JSON-Listen
├── build.md                   Fortschritt (Englisch + Deutsch)
├── CHANGELOG.md · HIGHLIGHTS.md  stecken auch in der App (Einstellungen → Community & Updates)
├── ARCHITEKTUR.md             diese Datei
├── assets/config/             tools.json (Tools-Tab), games.json (Startparameter, Proton), modding.json (Reiter „Modding“), themes.json (Designs), known_errors.json (bekannte WiVRn-Fehler), README.md (Anleitung zum Hinzufügen)
├── assets/xrbinder/           Perl-Skripte, die den xrBinder-Quellcode vor dem Bauen korrigieren (gleiche Kopie im Repo vr-tools-builds)
├── assets/cyberpunk_launcher.png  Ausschnitt aus dem Launcher des Cyberpunk-Mods für das Tipp-Pop-up
├── assets/rearview.jpg         Bild vom Rückspiegel VR-RearView für die Frage nach der Cyberpunk-Installation
├── assets/icons/              kleine SVG-Symbole für Knöpfe (statt Emojis)
├── assets/themes/            Hintergrundbilder der Spielwelten (1600×1000) und kleine Vorschaubilder (small/)
├── docs/
│   └── code-karte.html        Erklär-Seite mit Suche (offline nutzbar)
├── locales/
│   ├── en.json · de.json · fr.json   alle Texte, Schlüssel → Text
│   └── CONTRIBUTING.md        Hinweise für Übersetzer
├── ui/
│   ├── app-window.slint       Hauptfenster, Seitenleiste, Tab-Wechsel
│   ├── lang.slint             global Lang: tr() / tr-md() + revision
│   ├── theme.slint            global Theme: alle Farben, Rundungen, Hintergrundbild
│   ├── flags/                 Flaggen für die Sprachwahl
│   └── tabs/
│       ├── install.slint      Installations-Tab + global InstallLogic + struct ComponentRow
│       ├── settings.slint     Einstellungen-Tab + global SettingsLogic + struct LangItem
│       ├── dashboard.slint     Server, Headsets, Autostart, Optionen
│       ├── streaming.slint     OpenVR-Kompatibilität, Encoder, Grafikkarte, Verbindung & Bildqualität
│       ├── tools.slint         Tool-Karten, Filter, Popups
│       ├── games.slint         Spiele-Kacheln, Suche + global GamesLogic + struct GameRow
│       └── controls.slint      Controls-Tab: Spiel, Controller, Belegung + global ControlsLogic
└── src/
    ├── main.rs                Startpunkt, ruft nur auf
    ├── cli/                   Terminal-Befehle (yc-…), ohne Fenster
    ├── tabs/
    │   ├── mod.rs             meldet die Tab-Dateien an
    │   ├── install_tab.rs     Knöpfe, Hintergrund-Jobs, Statuszeile, Popups des Installations-Tabs
    │   ├── dashboard_tab.rs   Server, Headsets, Optionen
    │   ├── streaming_tab.rs   OpenVR-Kompatibilität, Encoder, Grafikkarte, Verbindung & Bildqualität
    │   ├── tools_tab.rs       Tool-Karten, Aufträge, Updates
    │   ├── controls_layout.rs Karten und Controller verschieben, Aufgeräumt, eigene Bilder
    │   ├── controls_profiles.rs Profile laden, speichern, löschen
    │   ├── controls_tools.rs  Reiter „Werkzeuge“: XR HOTAS, xrBinder, Diagnose-Log
    │   ├── controls_tab.rs    Controls-Tab: Auswahl, Belegung laden, Karten füllen
    │   ├── openxr_controls.rs Controls-Tab für OpenXR- und alte Spiele: laden, speichern, Neuigkeiten vom laufenden Spiel
    │   ├── optional_parts.rs  Optionale Teile (xrBinder, XR HOTAS): Haken, Installieren, Aktualisieren, Entfernen
    │   ├── games_tab.rs       Spiele-Kacheln, Suche, Scan und Cover im Hintergrund
    │   └── settings_tab.rs    Übersetzung, Sprache, Renderer, Tool-Updates, Tray-Optionen, VR-Backup
    ├── widgets/               Brücke für Karten und Teile, die kein eigener Tab sind
    │   ├── mod.rs             meldet die Widget-Dateien an
    │   ├── add_game.rs        „+ Spiel hinzufügen“, „In Steam eintragen“, Entfernen
    │   ├── audio.rs           Reiter „Audio“: Listen füllen, Mikrofon setzen, Auswahl für VR
    │   ├── autostart_card.rs  Karte „Autostart-Apps“ im Dashboard
    │   ├── autostart_rules.rs Regeln „VR + Programm“: Liste, Reiter, Regel-Popup
    │   ├── community.rs       Karten „Community & Updates“ und „Diagnose & Log“
    │   ├── deadzone.rs        Fenster „Deadzone“: Sticks pro Spiel, Lighthouse mit Rückfrage
    │   ├── design.rs          Reiter „Design“: Thema anwenden, Farbwahl, Hintergrundbild
    │   ├── turning.rs         Fenster „Drehen mit dem Stick“ pro Spiel
    │   ├── game_settings.rs   Popup „⚙ Einstellungen“ eines Spiels: Proton, Startparameter, Steam beenden
    │   ├── game_backup.rs     Sicherungen eines Spiels und „Proton-Umgebung löschen“
    │   ├── all_backups.rs     Übersicht aller Sicherungen, auch von gelöschten Spielen
    │   ├── mods.rs            Reiter „Modding“: Karten, Mod-Werkzeuge installieren und starten
    │   ├── first_run.rs       Einrichtung beim ersten Start: wann sie kommt, Schritte, Übersicht
    │   ├── xrizer_ask.rs      Fenster „Auf xrizer umstellen?“
    │   ├── ready_made.rs      Einmaliger Hinweis auf yakuda-connect-bin
    │   ├── profiles.rs        App-Profile: Auswahl, Liste, Pop-ups, „App zurücksetzen“
    │   ├── server_fix.rs      „Beheben“ beim WiVRn-Server: Grund zeigen, nachfragen, reparieren
    │   ├── mirror.rs          Knopf „VR Mirror“ in der Headset-Karte und Fenster „was fehlt noch?“
    │   ├── mod_setup.rs       Popup „… in VR“: Schritte, Sicherungen, Mod entfernen, Tipp nach der Cyberpunk-Installation
    │   ├── optimize.rs        Popup „Optimieren“
    │   ├── optimize_all.rs    Popup „Alles optimieren“: mehrere Spiele in einem Rutsch
    │   ├── performance.rs     Karten „Performance-Setup“ und „WLAN-Energiesparen“
    │   ├── mod_updates.rs     Updates für Mods suchen, auswählen, installieren
    │   ├── proton_updates.rs  Proton installieren/aktualisieren, Fortschritt, ⬆ in der Seitenleiste
    │   ├── vr_runtime.rs      Karte „OpenXR-Runtime“, Popup „SteamVR benutzen?“
    │   ├── wayvr_design.rs    Karte „WayVR-Design“ und Pop-ups
    │   ├── vrchat_extras.rs   „VRChat-Extras“: Cache, Bilder-Fix, Videoplayer-Check
    │   ├── terminal.rs        Karte „Terminal“ in Einstellungen → Erweitert
    │   ├── slint_extras.rs    Zwischenablage und Akzentfarbe der Slint-Knöpfe
    │   ├── tour.rs            Schritte der Tour
    │   └── tray.rs            Fenster ↔ Tray: Schließen/Minimieren abfangen, Event-Loop, Tray-Menü-Aktionen
    └── logic/
        ├── mod.rs             meldet die Logik-Ordner an
        ├── config/
        │   ├── mod.rs         meldet settings und wivrn_config an
        │   ├── lists.rs       JSON-Listen lesen und ändern: eingebaute und eigene (~/.config/yakuda-connect-rust/config/)
        │   ├── online.rs      Listen von GitHub laden (nur mit Zustimmung), Versionen vergleichen
        │   ├── settings.rs    App-Einstellungen (~/.config/yakuda-connect-rust/settings.json)
        │   └── wivrn_config.rs  Werte in WiVRns config.json lesen/schreiben
        ├── system/
        │   ├── mod.rs         meldet download, exit_guard, gpu, i18n, net, openvr_compat, ready_made, renderer, scale, shell, signals, terminals, tray, vr_backup, xrizer_ask an
        │   ├── shell.rs       Programm im PATH finden, Befehl ausführen, Terminal öffnen
        │   ├── download.rs    Datei mit curl laden, mit Fortschritt
        │   ├── gpu.rs         Grafikkarten erkennen, Variablen für den Serverstart
        │   ├── i18n.rs        Sprachdateien laden, Texte liefern
        │   ├── net.rs         eigene IP im lokalen Netz, Rechnername
        │   ├── log.rs         App-Log (~/.cache/yakuda-connect-rust/app.log)
        │   ├── diagnose.rs    Diagnosebericht, Benutzername entfernen
        │   ├── release_notes.rs  CHANGELOG.md und HIGHLIGHTS.md nach Sprache zerlegen
        │   ├── openvr_compat.rs  OpenVR-Layer finden (xrizer, OpenComposite, VapoR, andere)
        │   ├── xrizer_ask.rs   Frage „Auf xrizer umstellen?“: wann sie kommt, umstellen
        │   ├── ready_made.rs  Hinweis auf yakuda-connect-bin: für wen, Befehl zum Umsteigen
        │   ├── restart.rs     App neu starten (Profil laden, Zurücksetzen)
        │   ├── exit_guard.rs  Wächter: Server nach Absturz / kill -9 beenden
        │   ├── renderer.rs    GPU oder Software zeichnen, Rückfall auf Software
        │   ├── scale.rs       Größe der Oberfläche (50 bis 200 %)
        │   ├── terminals.rs   Terminal-Auswahl: Favorit, eigene Terminals
        │   ├── signals.rs     Strg+C / SIGTERM / SIGHUP abfangen
        │   ├── tray.rs        Tray-Icon und -Menü (ksni, StatusNotifierItem über D-Bus)
        │   └── vr_backup.rs   VR-Backup: sichern, wiederherstellen, GitHub-Sync, Pfade reparieren
        ├── dashboard/         WiVRn-Server, USB, Kopplung, Verbindung (USB/WLAN), Name der Brille (D-Bus), adb_doctor (adb reparieren)
        ├── audio/
        │   ├── mod.rs         meldet auto und devices an
        │   ├── devices.rs     Mikrofone und Ausgaben über pactl lesen und setzen
        │   └── auto.rs        Hintergrund-Thread: Brille verbunden → Auswahl setzen, getrennt → zurück auf den PC
        ├── autostart/         apps (Liste + Regeln), runner (starten/beenden, in Gruppen: VR-Liste und je Regel), watcher (Brille verbunden → starten, 15 s getrennt / Server aus → beenden; Regeln: Brille + alle Auslöser laufen → starten), process_watch (laufen die Auslöser-Programme? liest /proc, laufende Programme, Befehlszeilen), trigger_picker (Vorschläge für „+ Trigger“: Steam, installiert, läuft gerade), desktop_apps (alle .desktop-Dateien lesen), kill_suggest (Kill-Vorschlag), file_cmd (Befehl aus gewählter Datei, chmod +x), icon_find (Icon zum Befehl finden, Icon-Themes, eigenes Icon speichern), icon_size (große Icons verkleinern), tool_match (Tool zum Befehl erkennen, schöner Name), picker (Programme für „+ Programm“ finden: Tools-Tab, Flatpak, .desktop)
        ├── design/
        │   ├── themes.rs      themes.json und Bilder lesen
        │   ├── color.rs       Farben umrechnen (Hex, HSL, HSV)
        │   ├── palette.rs     aus 9 Grundfarben alle Abstufungen berechnen
        │   ├── tint.rs        Farbtabelle für die Controller-Bilder
        │   └── state.rs       gewähltes Thema, eigene Farben, Bild, Deckkraft speichern
        ├── games/             scan (VR-Spiele finden, games.json), appinfo (Steams appinfo.vdf oder den neuen Ordner appinfo lesen), vr_files (VR-Dateien im Spielordner), covers (Cover aus dem Steam-Cache), proton (installierte Proton-Versionen), recommended (Empfehlungen pro Spiel), proton_install (Download, Prüfsumme, Updates), launch_options (Schalter pro Spiel, Startparameter zerlegen und bauen), gamemode (GameMode da? Installationswege), vrchat (VRChats Ordner, config.json, Log), video_check (warum Videos nicht laufen), dead_space (Zustand der Dead Space.exe, Patolas Skript), my_games (Favoriten und selbst hinzugefügte Spiele, my_games.json), shortcuts (Nicht-Steam-Spiele in Steams shortcuts.vdf lesen/schreiben), optimize (was fehlt einem Spiel noch?), steam_config (Proton und Startparameter in Steam lesen/schreiben), vdf (Steams Textformat lesen/ändern), prefix (Proton-Umgebung finden/löschen, läuft das Spiel?), backup (Sicherungen), registry (Spiel-Einträge aus user.reg), pictures (VRChat-Bilder verschieben)
        ├── controls/          games (Spiele und ihre Action-Datei finden, Datei von Hand merken), sources (welche Belegungen gibt es: Spiel, xrizer, VapoR, OpenComposite), manifest (Action-Datei lesen, Namen übersetzen), profiles (Tasten aller Controller), bindings (was liegt auf welcher Taste?), editor (Regeln zum Ändern einer Taste), extras (Posen, Skelett, Vibration, Kombinationen), layout (eigene Anordnung und Bilder), setups (Profile), drawing (Karten anordnen, Punkte auf dem Bild), openxr/ (Spiele ohne Action-Datei. state: Aktionen und Umbelegungen je Spiel, rules: Funktionen auf Tasten legen, template: Vorlage, config: Datei für xrBinder, packets + ipc: mit laufenden Spielen reden, link: welches Spiel ist das?), uinput (darf XR HOTAS einen Joystick anlegen?), xrbinder/ (prebuilt: fertige Datei laden, build: selbst bauen als Rückfall, layer: OpenXR-Layer, Grundeinstellung und Dienst, steam_flatpak: Kopie für Steam als Flatpak, sources: Liste aller Tasten)
        │   └── turning/       Drehen mit dem Stick, aus vrturner (Patola): manager (startet und beendet den zweiten Prozess), worker (der zweite Prozess), monado (OpenXR und libmonado), turn (Stick auswerten), math (Drehung rechnen)
        ├── mods/              mods_list (modding.json lesen), list (Schritte, fertig?), jedi (JKXRL für beide Jedi-Spiele), zip_mod (Mods als ZIP von GitHub: Portal, Portal 2, Left 4 Dead 2, Cyberpunk 2077), cpp_runtime (Microsoft-C++-Laufzeit in der Proton-Umgebung prüfen und aktualisieren), snapshot (Sicherung vor dem Mod, Mod entfernen), mod_updates (neue Versionen von Mods und Zusätzen suchen), rearview (Rückspiegel VR-RearView für Cyberpunk und seine Hilfsmods)
        ├── performance/       setup (prüfen und einrichten, Zustand jedes Schritts), root (alle Root-Schritte in einem pkexec), firewall (ufw, firewalld), netbuffers (UDP-Puffer), wifi (WLAN-Energiesparen), openxr (WiVRn als Runtime, defekte Manifeste), runtime (WiVRn oder SteamVR wählen), priority (Echtzeit-Rechte, CAP_SYS_NICE)
        ├── first_run/         progress (wie weit, wie oft geschlossen), python (Einstellungen der Python-Version finden und übernehmen)
        ├── profiles/          snapshot (was gehört ins Profil? sammeln und einspielen), pictures (eigene Bilder im Profil), openxr (Belegungen der OpenXR-Spiele), store (Profil-Dateien: speichern, laden, umbenennen, kopieren, importieren), pending (Auftrag für den nächsten Start), reset (App zurücksetzen)
        ├── tools/
        │   ├── catalog.rs     tools.json lesen
        │   ├── own_tools.rs   eigene Programme suchen, eintragen, entfernen
        │   ├── online_list.rs neuere tools.json von GitHub laden und prüfen (nur mit Zustimmung)
        │   ├── status.rs      installiert? woher?
        │   ├── install.rs     Methoden und Aufträge
        │   ├── updates.rs     Update-Suche, an/aus global und pro Tool
        │   ├── obsolete.rs    veraltete AUR-Pakete finden, löschen, neu installieren
        │   ├── external.rs    fremde AppImages erkennen und aktualisieren
        │   ├── appimage / archive / cargo / native / script / source / steam.rs   je eine Installationsart
        │   ├── wayvr_design.rs  Design von cubee-cb laden, sichern, löschen
        │   ├── mirror.rs      VR Mirror von LinuxVR-ViewShot starten, erkennen, schließen
        │   └── launch.rs · icons.rs   starten, Icons laden
        └── install/
            ├── mod.rs         meldet die Dateien an + pub use (kurze Aufrufe: install::…)
            ├── helpers.rs     PackageHelper (yay, paru, dnf, apt, emerge, flatpak), Vorauswahl, fehlt ein AUR-Helper?
            ├── distro.rs      Distro erkennen (inkl. CachyOS, Bazzite), erlaubte Paketverwaltungen
            ├── components.rs  Komponenten-Tabellen, installiert?, Versionen, Updates
            ├── commands.rs    Befehle für Installieren/Aktualisieren/Entfernen, PPA, GURU, paru installieren
            ├── xrizer_github.rs  xrizer von GitHub laden, entpacken, austauschen
            ├── opencomposite_gitlab.rs  OpenComposite von GitLab laden (nutzt xrizer_github zum Entpacken)
            ├── ppa.rs         hat das WiVRn-PPA Pakete für diese Ubuntu-Basis?
            └── wivrn_apk.rs   WiVRn-APK für die Brille finden, laden, per adb installieren
```

---

## 3. Wer nutzt wen

Aus den `use`-Zeilen der Dateien.

| Datei | nutzt |
|---|---|
| `main.rs` | ruft die `setup`-Funktionen auf, vorher `cli::run_if_asked` |
| `cli/mod.rs` | `cli/*`, `system/i18n`, `system/log` |
| `cli/host.rs` | `autostart/remote`, `autostart/runner`, `autostart/watcher`, `audio/auto`, `dashboard/server`, `system/restart`, `tabs/streaming_tab` |
| `cli/server.rs` | `cli/host`, `autostart/apps`, `autostart/remote`, `config/wivrn_config`, `dashboard/server`, `system/gpu`, `system/openvr_compat` |
| `cli/choices.rs` | `config/wivrn_config`, `profiles/lock`, `system/gpu`, `system/openvr_compat`, `tabs/streaming_tab` |
| `cli/pairing.rs` | `autostart/remote`, `dashboard/headsets` |
| `widgets/leftovers.rs` | `games/leftovers`, `profiles/lock`, `system/i18n`, `tools/steam`, `widgets/game_settings` (`when_steam_closed`) |
| `logic/tools/osc_query.rs` | `system/log` |
| `widgets/osc_query.rs` | `profiles/lock`, `tools/osc_query` |
| `cli/cleanup.rs` | `games/leftovers`, `profiles/lock`, `tools/steam` |
| `cli/shortcuts.rs` | `system/restart`, `system/shell` |
| `widgets/terminal_commands.rs` | `cli/shortcuts`, `system/i18n`, `system/restart`, `system/shell` |
| `logic/autostart/remote.rs` | `autostart/runner`, `autostart/watcher`, `system/log` |
| `logic/games/leftovers.rs` | `games/all_backups`, `games/appinfo`, `games/backup`, `games/pictures`, `games/prefix`, `games/shortcuts`, `tools/steam` |
| `logic/autostart/apps.rs` | – |
| `logic/autostart/runner.rs` | `autostart/apps`, `system/shell` |
| `logic/autostart/file_cmd.rs` | `system/shell` |
| `logic/autostart/icon_size.rs` | – |
| `logic/autostart/icon_find.rs` | `autostart/icon_size`, `autostart/kill_suggest`, `autostart/tool_match`, `tools/catalog`, `tools/icons` |
| `logic/autostart/tool_match.rs` | `autostart/kill_suggest`, `tools/catalog` |
| `logic/autostart/kill_suggest.rs` | `system/shell` |
| `logic/autostart/process_watch.rs` | – |
| `logic/autostart/desktop_apps.rs` | `autostart/icon_find` |
| `logic/autostart/trigger_picker.rs` | `autostart/desktop_apps`, `autostart/icon_find`, `autostart/kill_suggest`, `autostart/picker`, `autostart/process_watch`, `tools/steam` |
| `logic/autostart/picker.rs` | `autostart/desktop_apps`, `autostart/kill_suggest`, `autostart/process_watch`, `autostart/trigger_picker` (`steam_appid`), `system/shell`, `tools/catalog`, `tools/icons`, `tools/launch`, `tools/status` |
| `logic/autostart/watcher.rs` | `audio/devices`, `autostart/apps`, `autostart/process_watch`, `autostart/remote`, `autostart/runner`, `config/settings`, `dashboard`, `dashboard/session` |
| `logic/config/lists.rs` | `system/i18n`, `system/log` |
| `logic/config/online.rs` | `config/settings`, `system/log`, `system/shell` |
| `logic/config/settings.rs` | – |
| `logic/config/wivrn_config.rs` | `install/wivrn_flatpak_installed`, `install`, `system/i18n`, `system/shell` |
| `logic/dashboard/adb_doctor.rs` | `system/shell` |
| `logic/dashboard/old_headsets.rs` | `config/settings`, `dashboard/headsets`, `system/log` |
| `logic/dashboard/headsets.rs` | `install`, `install/wivrn_flatpak_only`, `system/shell` |
| `logic/dashboard/server.rs` | `install`, `install/wivrn_flatpak_only`, `system/shell` |
| `logic/dashboard/session.rs` | `config/wivrn_config` |
| `logic/dashboard/known_errors.rs` | `config/lists`, `dashboard/server`, `system/i18n`, `system/log` |
| `logic/dashboard/repair.rs` | `config/wivrn_config`, `dashboard/known_errors`, `dashboard/server`, `install`, `system/log`, `system/shell` |
| `logic/dashboard/usb.rs` | `system/shell` |
| `logic/dashboard/usb_connect.rs` | `config/wivrn_config`, `install/wivrn_apk`, `system/shell` |
| `logic/install/commands.rs` | `install/distro`, `install/helpers`, `install/wivrn_deb`, `system/shell` |
| `logic/install/components.rs` | `install/helpers`, `install/opencomposite_gitlab`, `install/wivrn_deb`, `install/xrizer_github`, `system/shell` |
| `logic/install/distro.rs` | `install`, `system/shell` |
| `logic/install/helpers.rs` | `config/settings`, `install/distro`, `system/shell` |
| `logic/install/wivrn_apk.rs` | `system/i18n`, `install`, `system/shell` |
| `logic/install/xrizer_github.rs` | `system/i18n` |
| `logic/install/opencomposite_gitlab.rs` | `install/xrizer_github`, `system/download`, `system/i18n`, `system/shell` |
| `logic/install/ppa.rs` | `install/distro`, `install/wivrn_deb`, `system/shell` |
| `logic/install/wivrn_deb.rs` | `system/shell` |
| `logic/system/download.rs` | – |
| `logic/system/exit_guard.rs` | `autostart/runner` (`guard_targets`), `dashboard/server` (`PROC_NAME`, `SERVICE_UNIT`), `system/shell` (`quote`) |
| `logic/system/restart.rs` | `system/log` |
| `logic/profiles/snapshot.rs` | `controls/openxr/state` (`State`), `profiles/pictures` |
| `logic/profiles/pictures.rs` | `autostart/icon_find` (`OWN_ICON`), `controls/layout` (`is_picture`), `games/my_games` (`is_own`) |
| `logic/profiles/openxr.rs` | `controls/openxr/config`, `controls/openxr/state` |
| `logic/profiles/store.rs` | `config/settings`, `profiles/openxr`, `profiles/snapshot`, `system/log` |
| `logic/profiles/pending.rs` | `profiles/reset`, `profiles/store`, `system/log` |
| `logic/profiles/reset.rs` | `profiles/openxr`, `profiles/pictures`, `system/log` |
| `logic/system/gpu.rs` | `install/distro`, `install/wivrn_flatpak_only`, `system/shell` |
| `logic/system/i18n.rs` | `config/settings` |
| `logic/system/app_update.rs` | `config/online` (`newer`), `install` (`command_for`), `system/download`, `install/distro`, `system/i18n`, `system/log`, `system/restart`, `system/shell`, `tools/appimage` (`github`), `install.sh` (nur im Test) |
| `logic/system/relay.rs` | `install/wivrn_apk` (`server_version`), `system/diagnose` (`distro`), `system/gpu`, `system/i18n`, `system/log`, `system/shell` |
| `logic/system/renderer.rs` | `config/settings` |
| `logic/system/scale.rs` | `config/settings` |
| `logic/system/ready_made.rs` | `config/online` (`newer`), `config/settings`, `install` (`command_for`), `system/app_update` (`current`), `system/restart`, `system/shell`, `tools/updates` (`enabled`) |
| `logic/system/net.rs` | `system/shell` |
| `logic/system/openvr_compat.rs` | – |
| `logic/system/xrizer_ask.rs` | `config/settings`, `config/wivrn_config`, `dashboard`, `system/openvr_compat`, `system/vr_backup` |
| `logic/system/shell.rs` | `system/terminals` |
| `logic/system/terminals.rs` | `config/settings`, `system/shell` |
| `logic/system/signals.rs` | – |
| `logic/system/tray.rs` | `system/shell` |
| `logic/system/vr_backup.rs` | `config/settings`, `config/wivrn_config`, `system/download`, `system/i18n`, `system/net`, `system/shell` |
| `logic/tools/appimage.rs` | `system/download`, `system/i18n`, `system/shell`, `tools/catalog`, `tools/icons`, `tools/status` |
| `logic/tools/archive.rs` | `system/download`, `system/i18n`, `system/log`, `system/shell`, `tools/appimage`, `tools/cargo`, `tools/catalog`, `tools/icons`, `tools/status` |
| `logic/tools/cargo.rs` | `install/distro`, `system/shell`, `system/i18n`, `tools/catalog`, `tools/status` |
| `logic/tools/catalog.rs` | `config/lists`, `config/online`, `system/i18n`, `tools/online_list` |
| `logic/tools/own_tools.rs` | `config/lists`, `system/i18n`, `system/relay` (`Submission`), `system/shell`, `tools/appimage`, `tools/catalog` |
| `logic/tools/online_list.rs` | `config/online`, `tools/catalog` |
| `logic/games/suggestion.rs` | `games/games_list`, `games/launch_options`, `games/recommended` (`Build`), `system/diagnose` (`redact`), `system/relay` (`Submission`) |
| `logic/games/games_list.rs` | `config/lists`, `config/online`, `games/launch_options` (`Toggle`), `games/recommended` (`Build`, `PickEntry`) |
| `logic/games/launch_options.rs` | `games/games_list`, `mods/list` |
| `logic/games/recommended.rs` | `games/games_list`, `games/proton`, `mods/list` |
| `logic/mods/own_links.rs` | `config/lists`, `games/launch_options`, `games/suggestion`, `mods/mods_list`, `system/i18n`, `system/relay` (`Submission`) |
| `logic/mods/mods_list.rs` | `config/lists`, `config/online`, `games/launch_options`, `games/dead_space`, `games/games_list` (`Rules`), `mods/jedi`, `mods/zip_mod` (`ZipMod`) |
| `logic/tools/external.rs` | `config/settings`, `system/download`, `system/i18n`, `system/shell`, `tools/appimage`, `tools/catalog` |
| `logic/tools/icons.rs` | `system/download`, `tools/catalog` |
| `logic/tools/install.rs` | `install`, `system/shell`, `tools/appimage`, `tools/archive`, `tools/cargo`, `tools/external`, `tools/native`, `tools/script`, `tools/source`, `tools/steam`, `tools/catalog`, `tools/status` |
| `logic/tools/launch.rs` | `system/shell`, `tools/archive`, `tools/cargo`, `tools/source`, `tools/steam`, `tools/catalog`, `tools/status` |
| `logic/tools/obsolete.rs` | `config/settings`, `install` (`available_helpers`, `command_for`), `system/shell`, `tools/catalog` |
| `logic/tools/mirror.rs` | `config/settings`, `install/helpers`, `system/shell`, `tools/catalog`, `tools/install`, `tools/launch`, `tools/status` |
| `logic/tools/native.rs` | `install/distro`, `system/download`, `system/i18n`, `system/shell`, `tools/appimage`, `tools/catalog`, `tools/status` |
| `logic/tools/script.rs` | `system/i18n`, `system/shell`, `tools/catalog`, `tools/status` |
| `logic/tools/source.rs` | `install/distro`, `system/i18n`, `system/shell`, `tools/cargo`, `tools/catalog`, `tools/status` |
| `logic/tools/status.rs` | `system/i18n`, `system/shell`, `tools/appimage`, `tools/archive`, `tools/cargo`, `tools/external`, `tools/native`, `tools/script`, `tools/source`, `tools/steam`, `tools/catalog` |
| `logic/tools/steam.rs` | `games/shortcuts`, `system/i18n`, `system/shell`, `tools/catalog` |
| `logic/tools/updates.rs` | `config/settings`, `install`, `system/i18n`, `system/shell`, `tools/appimage`, `tools/cargo`, `tools/external`, `tools/native`, `tools/source`, `tools/catalog`, `tools/status` |
| `widgets/autostart_card.rs` | `autostart/apps`, `autostart/file_cmd`, `autostart/icon_find`, `autostart/kill_suggest`, `autostart/tool_match`, `autostart/picker`, `autostart/runner`, `autostart/watcher`, `config/settings`, `system/i18n`, `tools/catalog`, `tools/launch`, `tools/status`, `widgets/autostart_rules`, `tabs/dashboard_tab` (`restart`) |
| `widgets/proton_updates.rs` | `games/proton_install`, `games/recommended`, `system/i18n`, `widgets/game_settings` |
| `widgets/app_update.rs` | `system/app_update`, `system/i18n`, `system/restart`, `system/shell`, `tools/updates` |
| `widgets/feedback.rs` | `system/diagnose`, `system/relay`, `widgets/submit` |
| `widgets/submit.rs` | `system/i18n`, `system/relay` |
| `widgets/submit_game.rs` | `games/suggestion`, `system/diagnose`, `system/relay`, `widgets/game_settings`, `widgets/submit` |
| `widgets/add_mod.rs` | `mods/own_links`, `profiles/lock`, `system/i18n`, `tools/steam`, `tabs/games_tab`, `widgets/mods`, `widgets/submit` |
| `widgets/add_tool.rs` | `profiles/lock`, `system/i18n`, `system/shell`, `tools/own_tools`, `tabs/tools_tab`, `widgets/submit` |
| `widgets/add_game.rs` | `games/launch_options`, `games/my_games`, `games/proton`, `games/recommended`, `games/scan`, `games/shortcuts`, `games/steam_config`, `system/i18n`, `tools/steam`, `tabs/games_tab`, `widgets/game_settings` |
| `widgets/optimize_all.rs` | `config/settings`, `games/backup`, `games/optimize`, `games/pictures`, `games/prefix`, `games/proton`, `games/recommended`, `games/steam_config`, `games/vrchat`, `system/gpu`, `system/i18n`, `tools/steam`, `tabs/games_tab`, `tabs/streaming_tab` (`GPU_KEY`), `widgets/game_settings`, `widgets/optimize`, `widgets/proton_updates` |
| `widgets/optimize.rs` | `widgets/optimize_all`, `config/settings`, `games/optimize`, `games/pictures`, `games/prefix`, `games/proton`, `games/vrchat`, `system/gpu`, `system/i18n`, `tabs/games_tab`, `tabs/streaming_tab` (`GPU_KEY`), `widgets/game_settings` |
| `widgets/vrchat_extras.rs` | `config/settings`, `games/pictures`, `games/prefix`, `games/steam_config`, `games/video_check`, `games/vrchat`, `system/gpu`, `system/i18n`, `system/shell`, `tabs/streaming_tab` (`GPU_KEY`), `widgets/game_backup`, `widgets/game_settings` |
| `widgets/mods.rs` | `games/covers`, `mods/list`, `mods/mods_list`, `mods/own_links`, `profiles/lock`, `widgets/add_mod`, `system/i18n`, `system/shell`, `tools/appimage`, `tools/catalog`, `tools/icons`, `tools/launch`, `tools/status`, `tools/steam`, `tabs/games_tab`, `tabs/tools_tab`, `widgets/game_settings`, `widgets/mod_setup` |
| `logic/first_run/progress.rs` | `config/settings` |
| `logic/first_run/python.rs` | `audio/auto` (`RETURN_KEY`), `autostart/apps`, `autostart/icon_find`, `autostart/tool_match`, `config/settings`, `design/*`, `games/my_games`, `system/i18n`, `tools/steam` |
| `widgets/first_run.rs` | `first_run/*`, `performance/setup`, `performance/priority`, `tools/*`, `tabs/dashboard_tab`, `tabs/games_tab`, `tabs/settings_tab`, `widgets/audio`, `widgets/design`, `widgets/performance`, `widgets/tray`, `widgets/wayvr_design` |
| `widgets/ready_made.rs` | `first_run/progress`, `system/ready_made`, `widgets/first_run` (`may_start`) |
| `widgets/xrizer_ask.rs` | `first_run/progress`, `system/xrizer_ask`, `system/vr_backup`, `tabs/streaming_tab`, `widgets/first_run` (`may_start`) |
| `widgets/profiles.rs` | `dashboard`, `profiles/pending`, `profiles/store`, `system/i18n`, `system/log`, `system/restart`, `system/shell`, `tabs/controls_tab` (`unsaved`) |
| `widgets/server_fix.rs` | `dashboard/known_errors`, `dashboard/repair`, `system/i18n`, `system/shell`, `tabs/dashboard_tab` |
| `widgets/mirror.rs` | `system/i18n`, `tools/install`, `tools/mirror`, `tabs/tools_tab` |
| `logic/system/diagnose.rs` | `dashboard/adb_doctor`, `install/wivrn_apk`, `performance/firewall`, `performance/runtime`, `system/gpu`, `system/log`, `system/shell` |
| `logic/system/log.rs` | `system/shell` |
| `logic/design/themes.rs` | `config/lists`, `design/color`, `design/palette`, `system/i18n` |
| `logic/design/palette.rs` | `design/color`, `design/themes` |
| `logic/design/tint.rs` | `design/color`, `design/palette` |
| `logic/design/state.rs` | `config/settings`, `design/color`, `design/palette`, `design/themes` |
| `widgets/design.rs` | `design/*`, `system/i18n`, `tabs/controls_layout`, `widgets/slint_extras` |
| `widgets/community.rs` | `system/diagnose`, `system/i18n`, `system/log`, `system/release_notes`, `system/shell`, `widgets/slint_extras` |
| `widgets/tour.rs` | `system/i18n` |
| `widgets/mod_setup.rs` | `autostart/process_watch`, `games/dead_space`, `games/my_games`, `games/prefix`, `games/scan`, `games/steam_config`, `mods/cpp_runtime`, `mods/jedi`, `mods/list`, `mods/snapshot`, `mods/zip_mod`, `system/i18n`, `system/shell`, `tools/status`, `tools/steam`, `tabs/games_tab`, `widgets/game_backup`, `widgets/game_settings`, `widgets/mods` |
| `logic/mods/list.rs` | `games/dead_space`, `mods/jedi`, `mods/mods_list`, `mods/zip_mod`, `system/shell`, `tools/catalog`, `tools/status`, `tools/steam` |
| `logic/mods/jedi.rs` | `games/launch_options` (`GAMEMODE`), `games/steam_config`, `mods/list`, `system/shell`, `tools/catalog`, `tools/install` |
| `logic/mods/snapshot.rs` | `games/all_backups`, `games/dead_space`, `games/prefix`, `games/steam_config`, `mods/jedi`, `mods/list`, `mods/zip_mod`, `system/shell` |
| `logic/mods/cpp_runtime.rs` | `games/prefix`, `games/proton`, `system/shell`, `tools/status` |
| `logic/mods/zip_mod.rs` | `config/settings`, `games/optimize`, `games/prefix`, `games/proton`, `games/steam_config`, `mods/cpp_runtime`, `mods/list`, `mods/snapshot`, `system/download`, `system/gpu`, `system/shell`, `tools/appimage`, `tabs/streaming_tab` (`GPU_KEY`) |
| `logic/mods/addons.rs` | `games/prefix`, `games/registry`, `mods/game_files`, `mods/jedi`, `mods/list`, `mods/zip_mod` (`load`, `pick_by`), `tools/appimage` (`github`) |
| `logic/mods/mod_updates.rs` | `mods/addons`, `mods/list`, `mods/zip_mod`, `tools/appimage` (`same_version`), `tools/steam`, `tools/updates` (`enabled`) |
| `widgets/mod_updates.rs` | `games/prefix`, `mods/addons`, `mods/mod_updates`, `mods/zip_mod`, `system/i18n`, `widgets/mods` |
| `logic/mods/game_files.rs` | `games/vrchat`, `mods/list`, `mods/zip_mod` (`real_path`) |
| `widgets/addons.rs` | `games/prefix`, `games/steam_config`, `mods/addons`, `mods/zip_mod`, `system/i18n`, `system/shell`, `widgets/game_settings` |
| `logic/games/dead_space.rs` | `config/settings`, `games/optimize`, `games/prefix`, `games/proton`, `mods/list`, `install/distro`, `system/download`, `system/gpu`, `system/shell`, `tools/appimage`, `tools/status`, `tools/steam`, `tabs/streaming_tab` (`GPU_KEY`) |
| `widgets/game_backup.rs` | `games/backup`, `games/pictures`, `games/prefix`, `games/vrchat`, `mods/snapshot`, `widgets/mod_setup`, `system/i18n`, `system/shell`, `tools/steam`, `widgets/game_settings` |
| `logic/controls/games.rs` | `controls/manifest`, `games/my_games`, `games/prefix`, `games/scan`, `games/shortcuts`, `mods/list`, `mods/zip_mod`, `tools/catalog`, `tools/steam` |
| `logic/controls/openxr/state.rs` | `controls/profiles` |
| `logic/controls/openxr/rules.rs` | `controls/bindings`, `controls/openxr/state`, `controls/profiles`, `controls/xrbinder/sources` |
| `logic/controls/openxr/template.rs` | `controls/openxr/rules`, `controls/openxr/state` |
| `logic/controls/openxr/config.rs` | `controls/openxr/rules`, `controls/openxr/state`, `controls/xrbinder/layer`, `controls/xrbinder/sources` |
| `logic/controls/openxr/ipc.rs` | `controls/openxr/*`, `controls/xrbinder/layer` (`PORT`) |
| `logic/controls/openxr/link.rs` | `controls/games`, `controls/openxr/rules`, `controls/openxr/state`, `mods/jedi`, `mods/zip_mod` |
| `logic/controls/turning/mod.rs` | `controls/games`, `controls/openxr/link`, `controls/turning/manager` |
| `logic/controls/turning/manager.rs` | `controls/turning/*`, `controls/xrbinder/layer` (`LAYER`) |
| `logic/controls/turning/worker.rs` | `controls/turning/*` |
| `logic/controls/turning/monado.rs` | `controls/turning/math` |
| `tabs/openxr_controls.rs` | `controls/openxr/*`, `controls/profiles`, `system/i18n`, `tabs/controls_tab`, `widgets/openxr_editor` |
| `widgets/openxr_editor.rs` | `controls/openxr/rules`, `controls/openxr/state`, `controls/profiles`, `system/i18n`, `tabs/controls_tab`, `tabs/openxr_controls` |
| `widgets/deadzone.rs` | `config/wivrn_config`, `controls/openxr/rules`, `controls/openxr/state`, `controls/openxr/template`, `system/i18n`, `tabs/controls_tab`, `tabs/dashboard_tab`, `tabs/openxr_controls` |
| `widgets/turning.rs` | `controls/games`, `controls/turning`, `controls/turning/manager`, `system/i18n`, `tabs/controls_tab` |
| `logic/controls/xrbinder/build.rs` | `install/distro`, `system/i18n`, `system/shell`, `tools/appimage` (`MARKER_FILE`), `tools/cargo` (`package_install`) |
| `logic/controls/xrbinder/prebuilt.rs` | `controls/xrbinder/build`, `system/i18n`, `tools/archive`, `tools/catalog` |
| `logic/controls/xrbinder/layer.rs` | `controls/openxr/config`, `controls/xrbinder/build`, `controls/xrbinder/steam_flatpak`, `system/shell` |
| `logic/controls/xrbinder/steam_flatpak.rs` | `controls/uinput`, `controls/xrbinder/build`, `controls/xrbinder/layer`, `system/log` |
| `logic/controls/xrbinder/foreign.rs` | `controls/xrbinder/layer` |
| `tabs/optional_parts.rs` | `config/settings`, `controls/xrbinder`, `system/i18n`, `system/log`, `tools/catalog`, `tools/status`, `tools/updates`, `tabs/controls_tools`, `tabs/install_tab`, `tabs/tools_tab` |
| `logic/controls/sources.rs` | `config/wivrn_config`, `controls/games`, `controls/manifest`, `mods/zip_mod` (`real_path`), `system/openvr_compat` |
| `logic/controls/bindings.rs` | `controls/manifest`, `controls/profiles` |
| `logic/controls/extras.rs` | `controls/bindings`, `controls/editor`, `controls/manifest`, `controls/profiles` |
| `logic/controls/layout.rs` | `controls/drawing` (`Placed`), `controls/profiles` |
| `logic/controls/setups.rs` | `controls/layout`, `controls/openxr/state` (`Mapping`) |
| `tabs/controls_layout.rs` | `controls/drawing`, `controls/layout`, `controls/profiles`, `design/color`, `design/palette`, `design/state`, `design/tint`, `system/i18n`, `tabs/controls_tab` |
| `tabs/controls_profiles.rs` | `controls/setups`, `system/i18n`, `tabs/controls_layout`, `tabs/controls_tab`, `tabs/openxr_controls` |
| `widgets/extra_editor.rs` | `controls/extras`, `controls/profiles`, `system/i18n`, `tabs/controls_tab` |
| `logic/controls/editor.rs` | `controls/bindings`, `controls/manifest`, `controls/profiles` |
| `widgets/binding_editor.rs` | `controls/editor`, `controls/manifest`, `controls/profiles`, `system/i18n`, `tabs/controls_tab` |
| `logic/controls/drawing.rs` | `controls/bindings`, `controls/layout`, `controls/profiles` |
| `tabs/controls_tab.rs` | `config/settings`, `controls/*`, `system/i18n`, `widgets/binding_editor` |
| `widgets/vr_check.rs` | `games/vr_check`, `system/i18n` |
| `logic/games/vr_check.rs` | `config/settings`, `config/wivrn_config`, `dashboard`, `dashboard/session`, `games/my_games`, `mods/jedi`, `mods/zip_mod`, `system/openvr_compat` |
| `logic/performance/setup.rs` | `performance/*`, `system/shell` |
| `logic/performance/root.rs` | – |
| `logic/performance/firewall.rs` | `config/settings`, `system/shell` |
| `logic/performance/netbuffers.rs` | – |
| `logic/performance/wifi.rs` | `performance/root`, `system/shell` |
| `logic/performance/openxr.rs` | `dashboard`, `dashboard/session`, `system/i18n`, `system/shell`, `system/vr_backup` |
| `logic/performance/runtime.rs` | `config/settings`, `config/wivrn_config`, `performance/openxr`, `performance/root`, `system/i18n`, `system/vr_backup`, `tools/steam` |
| `logic/tools/wayvr_design.rs` | `system/download`, `system/i18n`, `system/shell`, `system/vr_backup` |
| `logic/audio/devices.rs` | `system/shell` |
| `logic/audio/auto.rs` | `audio/devices`, `config/settings`, `dashboard/server`, `dashboard/session` |
| `widgets/audio.rs` | `audio/auto`, `audio/devices`, `config/settings`, `system/i18n` |
| `widgets/vr_runtime.rs` | `install`, `performance/openxr`, `performance/root`, `performance/runtime`, `system/i18n`, `system/log`, `tabs/streaming_tab` |
| `widgets/wayvr_design.rs` | `system/i18n`, `system/shell`, `tools/catalog`, `tools/status`, `tools/wayvr_design`, `tabs/tools_tab`, `widgets/autostart_card` (`add_tool`) |
| `logic/performance/priority.rs` | `install/distro`, `system/shell` |
| `widgets/performance.rs` | `performance/priority`, `performance/root`, `performance/setup`, `performance/wifi`, `system/i18n` |
| `widgets/all_backups.rs` | `games/all_backups`, `system/i18n`, `system/shell`, `tools/steam`, `widgets/game_backup`, `widgets/game_settings`, `widgets/mod_setup` |
| `logic/games/all_backups.rs` | `games/appinfo`, `games/backup`, `games/my_games`, `games/scan`, `games/shortcuts`, `mods/list`, `mods/snapshot`, `tools/steam` |
| `widgets/game_settings.rs` | `games/suggestion` (`Settings`), `widgets/submit_game`, `mods/jedi`, `mods/list`, `widgets/mod_setup`, `widgets/game_backup`, `widgets/mods`, `widgets/vrchat_extras`, `config/settings`, `games/gamemode`, `games/launch_options`, `games/proton`, `games/steam_config`, `system/gpu`, `system/i18n`, `system/shell`, `tabs/streaming_tab` (`GPU_KEY`), `tools/steam` |
| `widgets/tray.rs` | `config/settings`, `profiles/pending` (`outcome`), `system/i18n`, `system/tray`, `tabs/dashboard_tab` (Server über `DashboardLogic`) |
| `widgets/autostart_rules.rs` | `autostart/apps`, `autostart/process_watch`, `autostart/runner`, `autostart/trigger_picker`, `autostart/watcher` (`rule_group`), `system/i18n`, `widgets/autostart_card` (`auto_icon`, `load_icon`) |
| `tabs/dashboard_tab.rs` | `autostart/watcher` (`set_paused`), `config/settings`, `config/wivrn_config`, `dashboard`, `dashboard/headsets`, `dashboard/old_headsets`, `dashboard/session`, `dashboard/usb`, `dashboard/usb_connect`, `system/i18n`, `widgets/autostart_card`, `widgets/old_headsets`, `tabs/streaming_tab` |
| `logic/install/steam_access.rs` | `controls/uinput`, `install` (`wivrn_flatpak_only`), `system/shell` |
| `logic/profiles/lock.rs` | `profiles/store` |
| `logic/tools/old_version.rs` | `autostart/apps`, `config/settings`, `tools/appimage`, `tools/cargo`, `tools/catalog`, `tools/icons`, `tools/script`, `tools/source`, `tools/status` |
| `widgets/old_headsets.rs` | `dashboard/headsets`, `dashboard/old_headsets`, `system/i18n` |
| `widgets/old_tools.rs` | `first_run/progress`, `system/i18n`, `system/log`, `tools/old_version`, `widgets/first_run`, `tabs/dashboard_tab` |
| `logic/system/window_icon.rs` | `system/log` |
| `widgets/fold.rs` | `config/settings` |
| `widgets/steam_access.rs` | `install/steam_access`, `system/log` |
| `logic/controls/uinput.rs` | `performance/root`, `tools/status` |
| `tabs/controls_tools.rs` | `controls/uinput`, `controls/xrbinder/foreign`, `controls/xrbinder/layer`, `dashboard/session`, `performance/root`, `system/i18n`, `system/shell`, `tools/catalog`, `tools/launch`, `tools/status`, `tabs/optional_parts` |
| `tabs/install_tab.rs` | `install/wivrn_apk`, `install`, `install/opencomposite_gitlab`, `install/ppa`, `install/xrizer_github`, `system/xrizer_ask`, `config/settings`, `config/wivrn_config`, `system/i18n`, `system/shell`, `tabs/tools_tab` |
| `tabs/settings_tab.rs` | `config/settings`, `system/i18n`, `system/renderer`, `system/vr_backup`, `tools/external`, `tools/online_list`, `tools/updates`, `tabs/tools_tab`, `widgets/tray` |
| `tabs/streaming_tab.rs` | `config/settings`, `config/wivrn_config`, `dashboard`, `system/gpu`, `system/i18n`, `system/net`, `system/openvr_compat` |
| `tabs/tools_tab.rs` | `config/online`, `games/games_list`, `mods/mods_list`, `tabs/games_tab`, `widgets/add_tool`, `widgets/submit`, `system/i18n`, `system/shell`, `tools/catalog`, `tools/icons`, `tools/install`, `tools/launch`, `tools/obsolete`, `tools/online_list`, `tools/status`, `tools/updates` |

---

## 4. Welche Dateien zu welcher Aufgabe

Wenn ich mit deinem Rechner verbunden bin, lese ich die Dateien selbst. Sonst schick mir die hier genannten.

| Aufgabe | Dateien |
|---|---|
| Neuer Knopf / neues Element im Installations-Tab | `ui/tabs/install.slint`, `src/tabs/install_tab.rs`, `locales/*.json` |
| Neue Komponente (z. B. neues Paket) | `install/components.rs` |
| Install-/Update-/Entfernen-Befehl ändern | `install/commands.rs` |
| Neue Paketverwaltung | `install/helpers.rs`, `install/distro.rs`, `install/components.rs`, `install/commands.rs` |
| Neue Distro erkennen | `install/distro.rs`, ggf. `install/helpers.rs` (Reihenfolge = Vorauswahl) |
| AUR-Helper fehlt (Arch, CachyOS) | `install/helpers.rs` (`aur_helper_missing`), `install/commands.rs` (`aur_helper_command`), `src/tabs/install_tab.rs` (`open_aur_popup`, `close_aur_popup`, `start_action`, `start_aur_install`, `setup`), `logic/config/settings.rs` (Haken „nicht mehr anzeigen“), `ui/tabs/install.slint` (Popup), `locales/*.json` |
| Fremdquelle (PPA, GURU, COPR) | `install/commands.rs`, `src/tabs/install_tab.rs` (`run_action`), `ui/tabs/install.slint` (Popup), `locales/*.json` |
| Erkennung „installiert?“ / Versionen / Updates | `install/components.rs`, ggf. `logic/system/shell.rs` |
| WiVRn als `.deb` (Debian 13, LMDE 7) | `install/wivrn_deb.rs`, Repo `wivrn-builds` |
| xrizer von GitHub | `install/xrizer_github.rs`, `install/components.rs`, `src/tabs/install_tab.rs` |
| WiVRn-APK für die Brille | `install/wivrn_apk.rs`, `src/tabs/install_tab.rs`, `ui/tabs/install.slint` |
| WiVRns config.json (openvr-compat-path, Port, Encoder, SteamVR-Optionen) | `logic/config/wivrn_config.rs` |
| Terminal / Programme starten / PATH | `logic/system/shell.rs` |
| Terminal-Auswahl | `logic/system/terminals.rs`, `src/widgets/terminal.rs`, `ui/widgets/terminal.slint` |
| Statuszeile, Hintergrund-Jobs, Popups | `src/tabs/install_tab.rs`, `ui/tabs/install.slint` |
| Texte ändern oder neue Texte | `locales/en.json`, `de.json`, `fr.json` (immer alle drei) |
| Sprache / Übersetzung technisch | `logic/system/i18n.rs`, `src/tabs/settings_tab.rs`, `ui/lang.slint`, `ui/tabs/settings.slint` |
| Renderer (GPU/Software) | `logic/system/renderer.rs`, `src/tabs/settings_tab.rs`, `ui/tabs/settings.slint` |
| Größe der Oberfläche | `logic/system/scale.rs`, `src/main.rs`, `src/tabs/settings_tab.rs`, `ui/tabs/settings.slint`, `scale_…` in `locales/*.json` |
| Tray / Minimieren / Schließen | `logic/system/tray.rs`, `src/widgets/tray.rs`, `src/tabs/settings_tab.rs`, `ui/tabs/settings.slint`, `src/main.rs` |
| VR-Backup | `logic/system/vr_backup.rs`, `src/tabs/settings_tab.rs` (`setup_backup`, `run_backup`), `ui/tabs/settings.slint`, `locales/*.json` |
| Performance-Setup, WLAN-Energiesparen | `logic/performance/*`, `src/widgets/performance.rs`, `ui/widgets/performance.slint`, `ui/tabs/settings.slint`, `locales/*.json` (`perf_*`) |
| OpenXR-Runtime umschalten | `logic/performance/runtime.rs`, `logic/performance/openxr.rs`, `src/widgets/vr_runtime.rs`, `ui/widgets/vr_runtime.slint` |
| WayVR-Design | `logic/tools/wayvr_design.rs`, `src/widgets/wayvr_design.rs`, `ui/widgets/wayvr_design.slint`, `assets/wayvr_preview.jpg` |
| Audio (Mikrofon, Ton in VR) | `logic/audio/*`, `src/widgets/audio.rs`, `ui/widgets/audio.slint`, `locales/*.json` (`audio_*`) |
| Einrichtung beim ersten Start | `logic/first_run/*`, `src/widgets/first_run.rs`, `ui/widgets/first_run.slint`, `locales/*.json` (`first_run_*`). Neuer Schritt: `Page` in `progress.rs`, `open` in `first_run.rs`, Seite in `first_run.slint` |
| Hinweis auf `yakuda-connect-bin` | `logic/system/ready_made.rs`, `src/widgets/ready_made.rs`, `ui/widgets/ready_made.slint`, `packaging/aur-bin/PKGBUILD`, `locales/*.json` (`ready_made_*`) |
| Frage zu xrizer | `logic/system/xrizer_ask.rs`, `src/widgets/xrizer_ask.rs`, `ui/widgets/xrizer_ask.slint`, `locales/*.json` (`xrizer_ask_*`) |
| App-Profile, App zurücksetzen | `logic/profiles/*`, `logic/system/restart.rs`, `src/widgets/profiles.rs`, `ui/widgets/profiles.slint`, `ui/app-window.slint` (`ProfileSwitch`), `locales/*.json` (`profiles_*`, `reset_*`) |
| Neue Einstellung, die nicht ins Profil gehört | `logic/profiles/snapshot.rs` (`GLOBAL_KEYS`), beim Zurücksetzen behalten: `logic/profiles/reset.rs` (`KEPT`) |
| Neue Datei im Config-Ordner | `logic/profiles/snapshot.rs` (`FILES`), `logic/profiles/reset.rs` (`FILES`) |
| Bekannte WiVRn-Fehler und „Beheben“ | `assets/config/known_errors.json`, `logic/dashboard/known_errors.rs`, `logic/dashboard/repair.rs`, `src/widgets/server_fix.rs`, `ui/widgets/server_fix.slint`, `locales/*.json` (`fix_*`) |
| VR Mirror | `logic/tools/mirror.rs`, `src/widgets/mirror.rs`, `ui/widgets/mirror.slint`, `ui/tabs/dashboard.slint`, `locales/*.json` (`mirror_*`) |
| Design hinzufügen / ändern | `assets/config/themes.json`, Bild in `assets/themes/` + `PICTURES` in `logic/design/themes.rs` |
| Farbe in einer Slint-Datei | nie als Hex-Wert, sondern `Theme.…` aus `ui/theme.slint`. Neue Farbe: dort und in `TOKENS` (`logic/design/palette.rs`) eintragen |
| Tour | `src/widgets/tour.rs` (`STEPS`), `ui/widgets/tour.slint`, `tour: "…"` an der Karte, `locales/*.json` (`tour_*`) |
| Community, Changelog, Highlights | `src/widgets/community.rs`, `ui/widgets/community.slint`, `CHANGELOG.md`, `HIGHLIGHTS.md` |
| Diagnose & Log | `logic/system/diagnose.rs`, `logic/system/log.rs`, `src/widgets/community.rs` |
| Unter-Reiter im Einstellungen-Tab | `ui/tabs/settings.slint` (`SettingsLogic.section`), `ui/widgets/folder_tab.slint` (`FolderTab`, `FolderTabBar`), `locales/*.json` (`settings_sub_*`) |
| App-Einstellungen speichern | `logic/config/settings.rs` |
| Tab-Wechsel / Seitenleiste / Tabs sperren | `ui/app-window.slint`, ggf. `src/tabs/install_tab.rs` |
| Neuer Tab mit Inhalt | `ui/tabs/<name>.slint`, `ui/app-window.slint`, `src/tabs/<name>_tab.rs`, `src/tabs/mod.rs`, `src/main.rs`, `locales/*.json` |
| Fenster „Programm hinzufügen“, Einreichen | `logic/tools/own_tools.rs`, `logic/system/relay.rs`, `src/widgets/add_tool.rs`, `ui/widgets/add_tool.slint`, `own_tool_…` / `relay_…` in `locales/*.json` |
| Tool hinzufügen / ändern | `assets/config/tools.json`, ggf. `tools/catalog.rs` |
| Startparameter oder Proton-Empfehlung eines Spiels | `assets/config/games.json` (Anleitung: `assets/config/README.md`) |
| Mod hinzufügen / ändern | `assets/config/modding.json` (Anleitung: `assets/config/README.md`) |
| Neue Installationsart | `tools/<art>.rs`, `tools/install.rs`, `tools/status.rs`, `tools/updates.rs`, `tools/mod.rs` |
| Einstellungen einreichen, „Getestet“-Schild | `logic/games/suggestion.rs`, `src/widgets/submit_game.rs`, `ui/widgets/submit_game.slint`, `src/tabs/games_tab.rs` (`row`), `ui/tabs/games.slint` (`GameTile`) |
| Eigene Mods verlinken und einreichen | `logic/mods/own_links.rs`, `src/widgets/add_mod.rs`, `ui/widgets/add_mod.slint`, `src/widgets/mods.rs` (`own_row`) |
| Release: AppImage, AUR, Version setzen | `scripts/build_appimage.sh`, `packaging/`, `scripts/bump_version.py`, `core/main.py`, `install.sh` |
| Selbst-Update der App | `install.sh`, `logic/system/app_update.rs`, `src/widgets/app_update.rs`, `ui/widgets/app_update.slint`, `app_update_…` in `locales/*.json` |
| Feedback, Wunsch, Fehler melden | `src/widgets/feedback.rs`, `ui/widgets/feedback.slint`, `logic/system/relay.rs`, `feedback_…` in `locales/*.json` |
| Kontakt, Notiz und Ergebnis beim Einreichen | `src/widgets/submit.rs`, `ui/widgets/submit.slint`, `logic/system/relay.rs` |
| Programm-, Spiele- und Mod-Liste von GitHub | `logic/config/online.rs`, `tools/online_list.rs`, `games/games_list.rs` und `mods/mods_list.rs` (`read`, `update`), `src/tabs/tools_tab.rs` (`check_list`), `src/tabs/settings_tab.rs` (`set_online_list`), `ToolsPage` in `ui/widgets/first_run.slint`, `first_run_tools_…` in `locales/*.json` |
| Tool-Updates | `tools/updates.rs`, `tools/external.rs`, `src/tabs/tools_tab.rs`, `src/tabs/settings_tab.rs` |
| Fehlendes adb nachinstallieren | `src/tabs/install_tab.rs`, `src/tabs/tools_tab.rs` (`install_for`), `system/shell.rs` (`program`) |
| Dashboard / Headsets | `logic/dashboard/*`, `src/tabs/dashboard_tab.rs`, `ui/tabs/dashboard.slint` |
| Brille verbunden? (USB/WLAN, Port) | `logic/dashboard/session.rs`, `logic/config/wivrn_config.rs` (`port`) |
| Name der verbundenen Brille | `logic/dashboard/headsets.rs` (`system_name`), `src/tabs/dashboard_tab.rs` (`scan_usb`), `ui/tabs/dashboard.slint` (`link-name`, `headset-name`) |
| adb reparieren (Diagnose + Reparatur) | `logic/dashboard/adb_doctor.rs`, `src/tabs/dashboard_tab.rs` (`check_adb`, `repair_adb`), `ui/tabs/dashboard.slint` (`PairedRow`, Popups `adb-fix-*`) |
| Alte Headsets automatisch entkoppeln | `logic/dashboard/old_headsets.rs`, `src/widgets/old_headsets.rs`, `ui/widgets/old_headsets.slint`, `src/tabs/dashboard_tab.rs` (`load_headsets_with`), `old_headsets_…` in `locales/*.json` |
| Gekoppelte Headsets laden (auch nach Serverstart) | `src/tabs/dashboard_tab.rs` (`load_headsets_with`, `paired_with_retry`), `logic/dashboard/headsets.rs` (`list_paired`) |
| Autostart-Apps | `logic/autostart/*`, `src/widgets/autostart_card.rs`, `src/widgets/autostart_rules.rs`, `ui/tabs/dashboard.slint`, `ui/widgets/card.slint` (⚙ am Titel) |
| Auslöser-Auswahl (Regeln) | `logic/autostart/trigger_picker.rs`, `logic/autostart/desktop_apps.rs`, `logic/autostart/process_watch.rs`, `logic/tools/steam.rs` (`installed_games`, `game_icon`, `tool_dirs`), `src/widgets/autostart_rules.rs` |
| Programm-Auswahl / ⚙-Popup (Autostart) | `logic/autostart/picker.rs`, `logic/autostart/desktop_apps.rs`, `logic/autostart/kill_suggest.rs`, `logic/autostart/apps.rs` (`set_all`), `src/widgets/autostart_card.rs`, `ui/tabs/dashboard.slint` |
| Autostart beim Verbinden / Trennen / Ausschalten | `logic/autostart/watcher.rs`, `logic/dashboard/session.rs` (`link`, `stale_session`), `src/widgets/autostart_card.rs` (`watch`), `src/tabs/dashboard_tab.rs` (`restart`), `locales/*.json` |
| Streaming | `src/tabs/streaming_tab.rs`, `ui/tabs/streaming.slint`, `config/wivrn_config.rs`, `system/gpu.rs`, `system/net.rs`, `system/openvr_compat.rs`, `ui/widgets/radio.slint`, `ui/widgets/popup.slint` |
| Proton-Empfehlungen / -Installation / -Updates | `logic/games/recommended.rs`, `proton_install.rs`, `src/widgets/proton_updates.rs`, `ui/widgets/proton_picker.slint`, `proton_updates.slint`, `ui/app-window.slint` (⬆) |
| Sicherungen / Proton-Umgebung löschen | `logic/games/backup.rs`, `registry.rs`, `prefix.rs`, `pictures.rs`, `src/widgets/game_backup.rs`, `ui/widgets/game_backup.slint` |
| Warnung vor dem Spielstart (OpenVR-Layer) | `logic/games/vr_check.rs`, `src/widgets/vr_check.rs`, `ui/widgets/vr_check.slint` |
| Übersicht aller Sicherungen | `logic/games/all_backups.rs`, `src/widgets/all_backups.rs`, `ui/widgets/all_backups.slint` |
| VRChat-Extras (Cache, Bilder-Fix, Videoplayer-Check) | `logic/games/vrchat.rs`, `video_check.rs`, `pictures.rs`, `registry.rs`, `src/widgets/vrchat_extras.rs`, `ui/widgets/vrchat_extras.slint` |
| Reiter „Modding“ | `assets/config/modding.json`, `logic/mods/mods_list.rs`, `logic/mods/list.rs`, `src/widgets/mods.rs`, `ui/widgets/mods.slint` |
| Zusätze (OpenXR CAS, VR Performance Toolkit, OptiScaler) | `logic/mods/addons.rs`, `logic/mods/game_files.rs`, `logic/games/registry.rs` (`set_value`), `src/widgets/addons.rs`, `ui/widgets/addons.slint` |
| Rückspiegel VR-RearView für Cyberpunk 2077 | `logic/mods/rearview.rs`, `logic/mods/addons.rs`, `src/widgets/addons.rs` (`on_answer_rearview`), `ui/widgets/addons.slint` (`RearviewPopup`), `assets/rearview.jpg`, `locales/*.json` (`addons_rearview_*`) |
| Updates für Mods und Zusätze | `logic/mods/mod_updates.rs`, `src/widgets/mod_updates.rs`, `ui/widgets/mod_updates.slint`, `ui/widgets/proton_updates.slint` (Fenster), `ui/app-window.slint` (⬆) |
| Mod einrichten / entfernen, Sicherungen | `logic/mods/snapshot.rs`, `logic/mods/jedi.rs`, `logic/mods/zip_mod.rs`, `logic/games/dead_space.rs`, `src/widgets/mod_setup.rs`, `ui/widgets/mod_setup.slint` |
| Filter und „MOD“-Schild | `src/tabs/games_tab.rs` (`fits`), `ui/tabs/games.slint` (`FilterChips`) |
| Spiel-Einstellungen (Proton, Startparameter) | `logic/games/steam_config.rs`, `vdf.rs`, `proton.rs`, `launch_options.rs`, `gamemode.rs`, `src/widgets/game_settings.rs`, `ui/widgets/game_settings.slint` |
| Optimieren | `logic/games/optimize.rs`, `src/widgets/optimize.rs`, `optimize_all.rs`, `ui/widgets/optimize.slint` |
| Favoriten / Ausblenden / Spiel hinzufügen | `logic/games/my_games.rs`, `shortcuts.rs`, `scan.rs` (`candidates`), `src/widgets/add_game.rs`, `ui/widgets/add_game.slint` |
| Games-Tab | `logic/games/*`, `logic/tools/steam.rs` (`installed_apps`, `roots`), `src/tabs/games_tab.rs`, `ui/tabs/games.slint` |
| Controls-Tab | `logic/controls/*`, `src/tabs/controls_tab.rs`, `src/tabs/controls_layout.rs`, `src/tabs/controls_profiles.rs`, `src/tabs/controls_tools.rs`, `src/tabs/openxr_controls.rs`, `src/widgets/extra_editor.rs`, `src/widgets/binding_editor.rs`, `src/widgets/openxr_editor.rs`, `src/widgets/deadzone.rs`, `src/widgets/turning.rs`, `ui/tabs/controls.slint`, `ui/widgets/controller_view.slint`, `ui/widgets/binding_editor.slint`, `ui/widgets/openxr_editor.slint`, `ui/widgets/deadzone.slint`, `ui/widgets/turning.slint`, `ui/widgets/controls_tools.slint`, `ui/widgets/extra_editor.slint`, `ui/widgets/profile_picker.slint`, `ui/widgets/game_picker.slint`, `assets/controls/points.json`, `locales/*.json` (`controls_*`) |
| Hinweise zur APK-Installation | `ApkPopups` in `ui/tabs/install.slint`, `apk_…` in `locales/*.json` |
| Terminal-Befehle | `src/cli/`, `src/widgets/terminal_commands.rs`, `ui/widgets/terminal_commands.slint` (Karte), `logic/autostart/remote.rs`, `logic/games/leftovers.rs` (Aufräumen), `cli_…` und `cleanup_…` in `locales/*.json` |
| Profil abschließen | `logic/profiles/lock.rs`, `src/widgets/profiles.rs`, `ui/widgets/lock.slint`, `Card.lockable`, `LockLogic.on` bei Knöpfen |
| Proton-Reste | `logic/games/leftovers.rs`, `src/widgets/leftovers.rs`, `ui/widgets/leftovers.slint`, `leftovers_…` und `cleanup_…` in `locales/*.json` |
| OSCQuery | `logic/tools/osc_query.rs`, `src/widgets/osc_query.rs`, `ui/widgets/osc_query.slint` |
| Programme der alten Version | `logic/tools/old_version.rs`, `src/widgets/old_tools.rs`, `ui/widgets/old_tools.slint` |
| Karte einklappbar machen | `ui/widgets/card.slint` (`remember`), `src/widgets/fold.rs` |
| Fenster-Icon | `logic/system/window_icon.rs`, `src/main.rs` |
| Steam als Flatpak freigeben | `src/widgets/steam_access.rs`, `logic/install/steam_access.rs`, `ui/widgets/steam_access.slint`, `ui/tabs/install.slint`, `locales/*.json` (`steam_access_*`) |
| Optionale Teile (xrBinder, XR HOTAS) | `src/tabs/optional_parts.rs`, `logic/controls/xrbinder/*`, `assets/xrbinder/*`, `ui/tabs/install.slint` (`OptionalRow`), `locales/*.json` (`optional_*`, `xrbinder_*`) |
| Neue Crate | `Cargo.toml` |
| Bei Fehlern vom Compiler | die Datei aus der Fehlermeldung + die Fehlermeldung |

---

## 5. Regeln im Projekt

- `main.rs` ruft nur auf. Funktionen gehören in eigene Dateien unter `src/logic/` oder `src/tabs/`.
- Technik (wie etwas geht) gehört nach `src/logic/`, Verbindung zur Oberfläche (was bei einem Klick passiert) nach `src/tabs/`.
- Alles, was dauert (Terminal, Download, adb), läuft in `std::thread::spawn`. Zurück ins Fenster nur über `upgrade_in_event_loop`.
- Neue Texte immer in **alle drei** Sprachdateien. Nach einer Textänderung neu bauen, weil die Texte ins Programm eingebaut werden.
- Fremde Dateien (z. B. WiVRns config.json) nur gezielt ändern, nie neu aufbauen, und kaputte Dateien nie überschreiben.
- Neue Funktionen eines Unterordners per `pub use` in dessen `mod.rs` freigeben, damit die Aufrufe kurz bleiben.
- Nach jedem fertigen Schritt: `cargo clippy` ohne Warnungen, `build.md` abhaken, `docs/code-karte.html` und diese Datei aktualisieren.
