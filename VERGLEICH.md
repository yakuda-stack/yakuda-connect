# Vergleich Python ↔ Rust - yakuda-connect

Was kann die Python-Version, was die Rust-Version, und wo unterscheiden sie sich? Oben steht immer der **aktuelle Stand**, darunter der **Verlauf** (neuester Eintrag zuerst).

What can the Python version do, what can the Rust version do, and where do they differ? The **current state** is always at the top, the **history** below it (newest entry first).

**Legende / Legend:** ✅ da / available · ➕ nur in Rust oder besser / only in Rust or better · 🟡 teilweise / partly · ❌ fehlt noch / still missing · ➖ bewusst weggelassen / dropped on purpose

---

## 📌 Aktueller Stand / Current state — 2026-12-30

**Python v1.6.3** (letzte Python-Version / last Python version) · **Rust v2.0.3** (bereit zum Release / ready for release)

### 🇩🇪 Deutsch

**Installation**

| Funktion | Python | Rust |
|---|---|---|
| Arch / CachyOS über AUR | ✅ | ✅ |
| AUR-Helper | yay, paru, Shelly | ➕ yay, paru, pikaur, trizen · Shelly ➖ |
| Fedora (dnf), Debian/Ubuntu/Mint (PPA / Flatpak), SteamOS (Flatpak) | ✅ | ✅ (LMDE 7, Mint 27, Fedora 45 und Bazzite in VMs getestet, SteamOS noch nicht) |
| Bazzite, Silverblue, Kinoite erkennen (nur Flatpak) | – | ✅ |
| Mint/Ubuntu: PPA vorausgewählt, wenn es passt, mit OpenComposite | ❌ (nur xrizer) | ➕ |
| Gentoo (GURU) | – | ➕ |
| Quelle pro Komponente wählbar | ✅ | ➖ eine Paketverwaltung für alles |
| Flatpak auf Arch/CachyOS | ✅ | ➕ nur per Haken „Flatpak anbieten“ mit Warnung |
| Mehrere Komponenten-Updates in einem Befehl | – | ➕ |
| xrizer von GitHub, wo es kein Paket gibt | ✅ | ✅ |
| WiVRn-APK per adb | ✅ | ✅ |
| Fehlendes adb direkt nachinstallieren | ✅ | ✅ |
| Warnung bei unterschiedlicher WiVRn-Version Brille ↔ PC | ✅ | – (bewusst nicht: die Brille meldet „Inkompatibel“ selbst) |
| Hinweis vor der APK-Installation, WiVRn auf der Brille zu beenden | – | ➕ |
| Tabs freigeschaltet | sobald WiVRn installiert ist | erst wenn alle Komponenten da sind (WiVRn-Flatpak reicht) |
| Selbst-Update der App mit Versionsanzeige | ✅ | ✅ (AppImage, AUR und selbst gebaut; wirkt ab Version 2.0.0) |
| Feedback, Wunsch und Fehlerbericht direkt aus der App | – | ➕ |

**Dashboard**

| Funktion | Python | Rust |
|---|---|---|
| WiVRn-Server starten/stoppen, Status | ✅ | ✅ (neues Layout mit Karten) |
| „Beheben“ bei bekannten Serverfehlern (Update, Port, Encoder, 10-Bit) | ✅ (seit 1.6.3) | ✅ |
| Headset über USB/WLAN, gekoppelte Headsets, Kopplung mit PIN | ✅ | ✅ |
| Alte Brillen automatisch entkoppeln | – | ➕ (abschaltbar, 5 Tage bis 5 Monate) |
| Über USB verbinden, auch automatisch | ✅ | ✅ |
| SteamVR-Lighthouse-Geräte + Extrapolation | ✅ | ✅ |
| Server stoppen bei Strg+C / geschlossenem Terminal | ✅ | ✅ |
| Server stoppen nach Absturz / `pkill -9` (Wächter-Prozess) | ✅ | ✅ (bash-Wächter statt Python-Prozess) |
| „Timer Server Check“ | ✅ | ➖ ersetzt durch 4-s-Prüfung + ⟳ |
| Autostart-Apps: Liste, von Hand starten/beenden | ✅ | ✅ |
| Autostart-Apps automatisch beim Verbinden der Brille | ✅ | ✅ |
| Autostart-Apps beenden, wenn die Brille länger getrennt ist (abschaltbar) | ✅ | ✅ (15 s) |
| Server neu starten, wenn die Brille ausgeschaltet wurde | ✅ | ✅ |
| Name der verbundenen Brille in der Headset-Karte (auch über WLAN) | – | ➕ (WiVRn D-Bus `SystemName`) |
| VR Mirror für Livestreams (braucht LinuxVR-ViewShot, der Knopf zeigt, was fehlt) | – | ➕ |
| WiVRn-Port aus WiVRns config.json | ✅ | ✅ |
| Debug, Kill-Befehl (mit Vorschlag) und eigener Name pro Programm | ✅ | ✅ (⚙-Popup) |
| Programm-Auswahl mit Icons | ✅ | ✅ (Tools-Tab, Flatpak und alle `.desktop`-Programme, ohne Doppelte; Steam über Tools-Tab / Startmenü) |
| Autostart wartet, solange gekoppelt wird | – | ➕ |
| Icon automatisch zum Befehl (Tool, Steam, Flatpak, Icon-Theme) | ✅ | ✅ (zusätzlich `.desktop`-Dateien und Flatpak-Exports, Icon wird gespeichert) |
| Eigenes Icon pro Programm | ✅ | ✅ |
| Schöner Name aus dem Befehl (Tool-Name, Flatpak, ohne `.AppImage`) | ✅ | ✅ |
| Standard-Icon, wenn keins gefunden wird | ✅ | ➖ bewusst leer |
| ⚡ Performance-Setup (Firewall, Netzpuffer, OpenXR, VR-Priorität) | ✅ | ✅ (Einstellungen → VR & OpenXR, zeigt den Zustand jedes Schritts) |
| WLAN-Energiesparen ausschalten | ✅ | ✅ |
| Echtzeit-Rechte einrichten | ✅ (nur Arch) | ➕ auch Fedora, Debian, Gentoo (noch nicht auf echten Systemen getestet) |
| xrizer beim ersten Mal einstellen | ✅ (ohne Nachfrage) | ✅ (fragt einmal) |
| OpenXR-Runtime zwischen WiVRn und SteamVR umschalten | ✅ | ✅ (OpenVR-Einstellung kommt von selbst zurück) |
| WayVR-Design von cubee-cb installieren und löschen | ✅ | ✅ (installiert WayVR auf Wunsch mit) |
| VR-Backup: letztes und vorletztes | – | ➕ |
| Einrichtung beim ersten Start (Performance, WayVR, Tour) | ✅ (mehrere Pop-ups) | ✅ (ein Fenster mit Schritten, wiederholbar) |
| Einstellungen der Python-Version übernehmen | – | ➕ |
| VR-Backup (Sichern, Wiederherstellen, GitHub-Sync, automatisches erstes Backup) | ✅ | ✅ (Einstellungen → VR & OpenXR) |
| adb reparieren | ✅ | ✅ (pro Brille in der Karte „Gekoppelte Headsets“) |

**Streaming**

| Funktion | Python | Rust |
|---|---|---|
| Encoder | ✅ | ✅ (nur noch WiVRn-25.12-Format) |
| Grafikkarten-Auswahl | ✅ | ✅ |
| Verbindung & Bildqualität (10 Bit, nur TCP, Servername, IP/Port) | ✅ | ✅ |
| OpenVR-Kompatibilität wählen | ✅ | ✅ ➕ findet zusätzlich jeden anderen Layer mit `vrclient.so` |
| Autostart-Profile pro Spiel | ✅ | ✅ Regeln „VR + Programm“ (mehrere Auslöser: alle müssen laufen, Auslöser-Auswahl, Startverzögerung und Abstand) |
| Auflösung, Bitrate, Codec, Foveated Encoding | ausgeblendet | ➖ (seit WiVRn 25.12 im Headset) |

**Tools**

| Funktion | Python | Rust |
|---|---|---|
| Tool-Liste aus `tools.json` + eigene Liste | ✅ | ✅ (Liste 1.3.9 plus BSManager, JKXRL und Protontricks, mit Hinweis auf veraltete Pakete) |
| Eigene Programme im Fenster hinzufügen und einreichen | – | ➕ (GitHub, AUR, Flathub, Datei) |
| Installieren über AUR, Flatpak, AppImage, cargo, curl-Skript, Steam, Quellcode | ✅ | ✅ |
| Installieren als tar.gz (VIVE Hub) | ✅ | ✅ |
| Installieren als RPM (z. B. VRCX-0, SpaceCal auf Fedora) | ✅ | ✅ |
| Installieren als deb (Debian/Ubuntu/Mint) | – | ➕ |
| Fertiges Arch-Paket aus einem GitHub-Release installieren | – | ➕ |
| Fremd installierte AppImages erkennen (Shelly, Gear Lever, …) | – | ➕ |
| Fremd installierte AppImages aktualisieren (Schalter, Standard aus) | – | ➕ |
| Updates global oder pro Programm abschaltbar | – | ➕ |
| Updates pro Karte, ⇄ ersetzen, Rückfrage vor der Installation | ✅ | ✅ |
| Update-Abzeichen in der Seitenleiste + Sammel-Update | – | ➕ |
| Update-Fenster zeigt alte und neue Version | – | ➕ |
| Alcom, android-tools, OSC Leash (AppImage): neue Version von GitHub | ❌ (feste Version in der Liste) | ➕ |
| Suche und Filter | ✅ | ✅ |
| Filter `app_version` | ✅ | ✅ |
| Neueste Tool-Liste von GitHub holen | ✅ (per Knopf) | ✅ (beim Start, nur mit Zustimmung; wirkt erst, wenn der Code auf GitHub ist) |
| OSCQuery einschalten (OSCLeash, OscGoesBrrr) | ✅ | ✅ (zeigt gleich, ob es an ist) |
| VRCVideoCacher | ✅ | ❌ |

**Games & Controls**

| Funktion | Python | Rust |
|---|---|---|
| Games-Tab: VR-Spiele erkennen, Kacheln mit Cover | ✅ | ✅ (auch Cover neuer Spiele) |
| Games-Tab: Suchfeld | – | ➕ |
| Games-Tab: Spiel starten (▶ auf der Kachel) | ✅ | ✅ |
| Games-Tab: Proton-Auswahl, Startparameter | ✅ | ✅ (auch pro Spiel, ohne Wayland-Schalter) |
| Games-Tab: Proton-Empfehlungen und Installation | ✅ | ✅ |
| Games-Tab: Proton-Updates (fester „Latest“-Ordner, ⬆ in der Seitenleiste) | – | ➕ |
| Games-Tab: vorhandene Steam-Startparameter übernehmen | – | ➕ |
| Games-Tab: Sicherung der Spiel-Einstellungen | ✅ (eine) | ➕ mehrere, einzeln löschbar, mit Registry |
| Games-Tab: Proton-Umgebung löschen | – | ➕ |
| Games-Tab: VRChat-Cache, Bilder-Fix, Videoplayer-Check | ✅ | ✅ (Check mit mehr Prüfungen) |
| Games-Tab: Videoplayer-Fix (VRCVideoCacher) | ✅ | ❌ (absichtlich) |
| Games-Tab: Sicherungen als Ordner öffnen | – | ➕ |
| Games-Tab: Warnung, wenn ein Spiel nur flach starten würde | – | ➕ |
| Games-Tab: Übersicht aller Sicherungen, auch von gelöschten Spielen | – | ➕ |
| Games-Tab: Zusätze (OpenXR CAS, VR Performance Toolkit, OptiScaler) | – | ➕ |
| Games-Tab: Rückspiegel VR-RearView für Cyberpunk 2077 | – | ➕ |
| Games-Tab: automatische Sicherungen abschaltbar | – | ➕ |
| Games-Tab: Schalter für OptiScaler (Cyberpunk 2077 mit Proton-CachyOS) | – | ➕ |
| Games-Tab: Favoriten | – | ➕ |
| Games-Tab: Spiel hinzufügen (Steam, eigenes Programm, in Steam eintragen) | ✅ | ✅ |
| Games-Tab: Optimieren, Spiele ausblenden | ✅ | ✅ |
| Games-Tab: „Alles optimieren“ für alle Spiele | – | ➕ |
| Games-Tab: Dead Space VR-Mod vorbereiten | ✅ | ✅ |
| Games-Tab: Reiter „Modding“ (Beat Saber, Dead Space, Jedi Academy, Jedi Outcast, X4, Portal 2, Left 4 Dead 2, Cyberpunk 2077) | – (X4VRMOD und Kaon im Tools-Tab) | ➕ |
| Games-Tab: Sicherung vor dem Mod, Mod wieder entfernen | – (nur Dead Space.exe) | ➕ |
| Games-Tab: Punkte und Playlists aus BSManager sichern | – | ➕ |
| Games-Tab: Filter (Favoriten, VR-Spiele, Mit Mods) | – | ➕ |
| Proton-Reste gelöschter Spiele aufräumen | ✅ (Knopf im Games-Tab und Terminal) | ✅ (eigenes Fenster mit Auswahl, auch im Terminal) |
| Controls-Tab: Spiele finden, Belegung ansehen | ✅ | ✅ |
| Controls-Tab: xrBinder und XR HOTAS installieren | ✅ | ✅ |
| WiVRn nativ auf Debian 13 / LMDE 7 | ❌ (nur Flatpak) | ➕ (fertiges Paket) |
| obah, XR HOTAS und xrBinder als fertige Dateien | ❌ (wird auf dem PC gebaut) | ➕ (selbst bauen nur als Rückfall) |
| Controls-Tab: Tasten bearbeiten und speichern (OpenVR) | ✅ | ✅ |
| Controls-Tab: Spiel suchen, OpenVR / OpenXR in der Spielliste | – | ➕ |
| Controls-Tab: OpenXR- und alte Spiele, Vorlage, Kippen | ✅ | ✅ |
| Controls-Tab: Anordnung, Profile, Posen, Kombinationen | ✅ | ✅ |
| Controls-Tab: eigenes Bild in der App wählen, Punkte verschieben | – (Bild von Hand in den Ordner legen) | ➕ |
| Controls-Tab: Karten in eine zweite, äußere Spalte ziehen | ✅ | ✅ (ab etwa 1530 px Fensterbreite, Linien laufen zwischen den Karten durch) |
| Controls-Tab: Deadzone für beide Sticks (xrBinder) | ✅ | ✅ (auch ohne Vorlage bei OpenVR-Spielen und bei Spielen mit getrennten Achsen) |
| Controls-Tab: Deadzone für SteamVR ohne xrizer (`deadzone_pct`) | ✅ | ➖ kommt in das getrennte Tool |
| Joystick-Totzone für Lighthouse-Controller | ✅ (Dashboard und Controls-Tab) | ✅ (Controls-Tab, schaltet Lighthouse auf Wunsch mit ein) |
| Controls-Tab: Drehen mit dem Stick (vrturner) | – | ➕ |
| Controls-Tab: Diagnose-Log, zweites xrBinder aufräumen | ✅ | ✅ |
| Controls-Tab: xrBinder für Steam als Flatpak | ❌ | ➕ |
| Steam als Flatpak: Rechte für WiVRn setzen | ❌ | ➕ (Knopf „Steam freigeben“) |
| Games-Tab: Einstellungen als Vorschlag einreichen | ✅ (GitHub-Issue) | ✅ (direkt ins Discord, mit Bewertung) |
| Reiter „Modding“: eigene Mods verlinken und einreichen | – | ➕ |
| Reiter „Modding“: Updates für Mods und Zusätze anzeigen und installieren | – | ➕ |
| Spiele- und Mod-Liste von GitHub ohne App-Update | – | ➕ (nur mit Zustimmung) |

**Einstellungen & App**

| Funktion | Python | Rust |
|---|---|---|
| Sprachen Deutsch, Englisch, Französisch | ✅ | ✅ |
| Renderer GPU / Software umschaltbar | – | ➕ |
| Themes, Farben, Hintergrundbild | ✅ (8 Themes) | ✅ (16 Themes, 8 davon mit eigenem Bild, eigene per `themes.json`) |
| Community-Karte: Discord, Ko-fi, Changelog, Highlights | ✅ | ✅ |
| Advanced Mode (technische Details zu jeder Aktion) | ✅ | ❌ |
| Hilfe „Neu bei Linux?“ | ✅ | ✅ |
| Diagnose & Log | ✅ | ✅ |
| App-Profile (alle Einstellungen speichern und wechseln, Export, Import) | ✅ | ✅ |
| App-Profile: OpenXR-Belegungen, „Drehen mit dem Stick“ und eigene Bilder im Profil | – | ➕ |
| App-Profile: Umbenennen, Kopieren, Exportieren und Löschen bei jedem Profil | – (nur Löschen, sonst das aktive) | ➕ |
| Einstellungen: Karten einklappbar, Zustand wird gemerkt | – | ➕ |
| Alte Einstellungen später noch übernehmen (Einstellungen → Einrichtung) | – | ➕ |
| Programme der alten Version übernehmen, mit Updates | – | ➕ |
| Profil abschließen | – | ➕ |
| App zurücksetzen | ✅ | ✅ (vorher als Profil sichern: ➕) |
| Einstellungen mit Unter-Reitern | ✅ (5 Reiter) | ✅ (bisher 4: Allgemein & Updates, VR & OpenXR, Audio, Design) |
| Tray: minimieren, Schließen in den Tray, minimiert starten, Tray-Menü | – | ➕ |
| Geführte Tour | ✅ | ✅ (wird nach der Einrichtung angeboten) |
| Terminal wählen und eigene hinzufügen | ❌ | ✅ |
| Terminal-Modus (`yc-…`-Befehle) | ✅ | ✅ (Einstellungen → Erweitert, Groß- und Kleinschreibung egal: ➕) |
| Ton und Mikrofon zurück zum PC, wenn die Brille weg ist | ✅ | ✅ (Einstellungen → Audio) |
| Standard-Mikrofon setzen und zurücksetzen | ✅ | ✅ (Einstellungen → Audio) |
| Mikrofon und Ton automatisch wählen, wenn die Brille verbunden ist | – | ➕ |
| Config-Ordner | `~/.config/yakuda-connect/` | `~/.config/yakuda-connect-rust/` (die alte Config wird beim ersten Start angeboten) |

### 🇬🇧 English

**Installation**

| Feature | Python | Rust |
|---|---|---|
| Arch / CachyOS via AUR | ✅ | ✅ |
| AUR helpers | yay, paru, Shelly | ➕ yay, paru, pikaur, trizen · Shelly ➖ |
| Fedora (dnf), Debian/Ubuntu/Mint (PPA / Flatpak), SteamOS (Flatpak) | ✅ | ✅ (LMDE 7, Mint 27, Fedora 45 and Bazzite tested in VMs, SteamOS not yet) |
| Detect Bazzite, Silverblue, Kinoite (Flatpak only) | – | ✅ |
| Mint/Ubuntu: PPA preselected if it fits, with OpenComposite | ❌ (xrizer only) | ➕ |
| Gentoo (GURU) | – | ➕ |
| Source choice per component | ✅ | ➖ one package manager for everything |
| Flatpak on Arch/CachyOS | ✅ | ➕ only via the "Offer Flatpak" box with a warning |
| Several component updates in one command | – | ➕ |
| xrizer from GitHub where there is no package | ✅ | ✅ |
| WiVRn APK via adb | ✅ | ✅ |
| Install missing adb on the spot | ✅ | ✅ |
| Warning when headset and PC WiVRn versions differ | ✅ | – (left out on purpose: the headset itself says "Incompatible") |
| Reminder to close WiVRn on the headset before installing the APK | – | ➕ |
| Tabs unlocked | as soon as WiVRn is installed | only when all components are there (a WiVRn Flatpak is enough) |
| App self-update with version display | ✅ | ✅ (AppImage, AUR and self-built; works from version 2.0.0) |
| Feedback, wish and bug report straight from the app | – | ➕ |

**Dashboard**

| Feature | Python | Rust |
|---|---|---|
| Start/stop the WiVRn server, status | ✅ | ✅ (new card layout) |
| "Fix" for known server errors (update, port, encoder, 10-bit) | ✅ (since 1.6.3) | ✅ |
| Headset via USB/Wi-Fi, paired headsets, pairing with PIN | ✅ | ✅ |
| Unpair old headsets automatically | – | ➕ (can be switched off, 5 days to 5 months) |
| Connect via USB, also automatically | ✅ | ✅ |
| SteamVR lighthouse devices + extrapolation | ✅ | ✅ |
| Stop the server on Ctrl+C / closed terminal | ✅ | ✅ |
| Stop the server after a crash / `pkill -9` (guard process) | ✅ | ✅ (bash guard instead of a Python process) |
| "Timer server check" | ✅ | ➖ replaced by the 4 s check + ⟳ |
| Autostart apps: list, start/stop by hand | ✅ | ✅ |
| Autostart apps automatically when the headset connects | ✅ | ✅ |
| Close autostart apps when the headset stays disconnected (can be switched off) | ✅ | ✅ (15 s) |
| Restart the server when the headset was switched off | ✅ | ✅ |
| Name of the connected headset in the Headset card (also over Wi-Fi) | – | ➕ (WiVRn D-Bus `SystemName`) |
| VR Mirror for live streams (needs LinuxVR-ViewShot, the button shows what is missing) | – | ➕ |
| WiVRn port from WiVRn's config.json | ✅ | ✅ |
| Debug, kill command (with suggestion) and own name per program | ✅ | ✅ (⚙ popup) |
| Program picker with icons | ✅ | ✅ (Tools tab, Flatpak and all `.desktop` programs, no duplicates; Steam via Tools tab / start menu) |
| Autostart waits while pairing | – | ➕ |
| Automatic icon for a command (tool, Steam, Flatpak, icon theme) | ✅ | ✅ (also `.desktop` files and Flatpak exports, icon is stored) |
| Own icon per program | ✅ | ✅ |
| Nice name from the command (tool name, Flatpak, without `.AppImage`) | ✅ | ✅ |
| Default icon when none is found | ✅ | ➖ left empty on purpose |
| ⚡ Performance Setup (firewall, network buffers, OpenXR, VR priority) | ✅ | ✅ (Settings → VR & OpenXR, shows the state of every step) |
| Turn off Wi-Fi power saving | ✅ | ✅ |
| Set up real-time rights | ✅ (Arch only) | ➕ also Fedora, Debian, Gentoo (not tested on real systems yet) |
| Set xrizer the first time | ✅ (without asking) | ✅ (asks once) |
| Switch the OpenXR runtime between WiVRn and SteamVR | ✅ | ✅ (the OpenVR setting comes back by itself) |
| Install and delete the WayVR design by cubee-cb | ✅ | ✅ (installs WayVR too if you want) |
| VR backup: last and second to last | – | ➕ |
| Setup on first start (performance, WayVR, tour) | ✅ (several pop-ups) | ✅ (one window with steps, can be repeated) |
| Take over the settings of the Python version | – | ➕ |
| VR backup (back up, restore, GitHub sync, automatic first backup) | ✅ | ✅ (Settings → VR & OpenXR) |
| Repair adb | ✅ | ✅ (per headset in the "Paired headsets" card) |

**Streaming**

| Feature | Python | Rust |
|---|---|---|
| Encoder | ✅ | ✅ (WiVRn 25.12 format only) |
| Graphics card selection | ✅ | ✅ |
| Connection & picture quality (10 bit, TCP only, server name, IP/port) | ✅ | ✅ |
| Choose OpenVR compatibility | ✅ | ✅ ➕ also finds any other layer with `vrclient.so` |
| Autostart profiles per game | ✅ | ✅ "VR + program" rules (several triggers: all must run, trigger picker, start delay and gap) |
| Resolution, bitrate, codec, foveated encoding | hidden | ➖ (set in the headset since WiVRn 25.12) |

**Tools**

| Feature | Python | Rust |
|---|---|---|
| Tool list from `tools.json` + own list | ✅ | ✅ (list 1.3.9 plus BSManager, JKXRL and Protontricks, with notice about outdated packages) |
| Add own programs in a window and submit them | – | ➕ (GitHub, AUR, Flathub, file) |
| Install via AUR, Flatpak, AppImage, cargo, curl script, Steam, source | ✅ | ✅ |
| Install as tar.gz (VIVE Hub) | ✅ | ✅ |
| Install as RPM (e.g. VRCX-0, SpaceCal on Fedora) | ✅ | ✅ |
| Install as deb (Debian/Ubuntu/Mint) | – | ➕ |
| Install a ready-made Arch package from a GitHub release | – | ➕ |
| Detect AppImages installed by other programs (Shelly, Gear Lever, …) | – | ➕ |
| Update AppImages installed elsewhere (switch, off by default) | – | ➕ |
| Switch updates off globally or per program | – | ➕ |
| Updates per card, ⇄ replace, confirmation before installing | ✅ | ✅ |
| Update badge in the sidebar + update several at once | – | ➕ |
| Update window shows the old and the new version | – | ➕ |
| Alcom, android-tools, OSC Leash (AppImage): new version from GitHub | ❌ (fixed version in the list) | ➕ |
| Search and filter | ✅ | ✅ |
| `app_version` filter | ✅ | ✅ |
| Fetch the newest tool list from GitHub | ✅ (with a button) | ✅ (at startup, only if you agree; works once the code is on GitHub) |
| Turn on OSCQuery (OSCLeash, OscGoesBrrr) | ✅ | ✅ (shows right away whether it is on) |
| VRCVideoCacher | ✅ | ❌ |

**Games & Controls**

| Feature | Python | Rust |
|---|---|---|
| Games tab: detect VR games, tiles with cover | ✅ | ✅ (also covers of new games) |
| Games tab: search field | – | ➕ |
| Games tab: start a game (▶ on the tile) | ✅ | ✅ |
| Games tab: Proton choice, launch options | ✅ | ✅ (also per game, without the Wayland switch) |
| Games tab: Proton recommendations and installation | ✅ | ✅ |
| Games tab: Proton updates (fixed "Latest" folder, ⬆ in the sidebar) | – | ➕ |
| Games tab: take over existing Steam launch options | – | ➕ |
| Games tab: backup of game settings | ✅ (one) | ➕ several, can be deleted one by one, with registry |
| Games tab: delete the Proton environment | – | ➕ |
| Games tab: VRChat cache, picture fix, video player check | ✅ | ✅ (more checks) |
| Games tab: video player fix (VRCVideoCacher) | ✅ | ❌ (on purpose) |
| Games tab: open backups as a folder | – | ➕ |
| Games tab: warning when a game would only start flat | – | ➕ |
| Games tab: overview of all backups, also of removed games | – | ➕ |
| Games tab: extras (OpenXR CAS, VR Performance Toolkit, OptiScaler) | – | ➕ |
| Games tab: rear-view mirror VR-RearView for Cyberpunk 2077 | – | ➕ |
| Games tab: automatic backups can be switched off | – | ➕ |
| Games tab: switch for OptiScaler (Cyberpunk 2077 with Proton-CachyOS) | – | ➕ |
| Games tab: favorites | – | ➕ |
| Games tab: add a game (Steam, own program, add to Steam) | ✅ | ✅ |
| Games tab: optimize, hide games | ✅ | ✅ |
| Games tab: "Optimize all" for every game | – | ➕ |
| Games tab: prepare the Dead Space VR mod | ✅ | ✅ |
| Games tab: "Modding" page (Beat Saber, Dead Space, Jedi Academy, Jedi Outcast, X4, Portal 2, Left 4 Dead 2, Cyberpunk 2077) | – (X4VRMOD and Kaon in the Tools tab) | ➕ |
| Games tab: backup before the mod, remove the mod again | – (only Dead Space.exe) | ➕ |
| Games tab: back up scores and playlists from BSManager | – | ➕ |
| Games tab: filter (favorites, VR games, with mods) | – | ➕ |
| Clean up Proton leftovers of removed games | ✅ (button in the Games tab and terminal) | ✅ (its own window with a selection, also in the terminal) |
| Controls tab: find games, view the layout | ✅ | ✅ |
| Controls tab: install xrBinder and XR HOTAS | ✅ | ✅ |
| WiVRn natively on Debian 13 / LMDE 7 | ❌ (Flatpak only) | ➕ (finished package) |
| obah, XR HOTAS and xrBinder as finished files | ❌ (built on the PC) | ➕ (building only as the fallback) |
| Controls tab: edit and save buttons (OpenVR) | ✅ | ✅ |
| Controls tab: search game, OpenVR / OpenXR in the game list | – | ➕ |
| Controls tab: OpenXR and old games, template, tilt | ✅ | ✅ |
| Controls tab: arrangement, profiles, poses, combinations | ✅ | ✅ |
| Controls tab: choose own picture in the app, move dots | – (put the picture into the folder by hand) | ➕ |
| Controls tab: drag cards into a second, outer column | ✅ | ✅ (from about 1530 px window width, lines run between the cards) |
| Controls tab: deadzone for both sticks (xrBinder) | ✅ | ✅ (also without the template for OpenVR games and for games with separate axes) |
| Controls tab: deadzone for SteamVR without xrizer (`deadzone_pct`) | ✅ | ➖ goes into the standalone tool |
| Joystick deadzone for Lighthouse controllers | ✅ (dashboard and Controls tab) | ✅ (Controls tab, turns Lighthouse on if wanted) |
| Controls tab: turning with the stick (vrturner) | – | ➕ |
| Controls tab: diagnostic log, clean up a second xrBinder | ✅ | ✅ |
| Controls tab: xrBinder for Steam as a Flatpak | ❌ | ➕ |
| Steam as a Flatpak: set the permissions for WiVRn | ❌ | ➕ (button "Allow access") |
| Games tab: submit settings as a suggestion | ✅ (GitHub issue) | ✅ (straight to Discord, with a rating) |
| Modding page: link and submit own mods | – | ➕ |
| Modding page: show and install updates for mods and add-ons | – | ➕ |
| Game and mod lists from GitHub without an app update | – | ➕ (only if you agree) |

**Settings & app**

| Feature | Python | Rust |
|---|---|---|
| German, English, French | ✅ | ✅ |
| Switchable GPU / software renderer | – | ➕ |
| Size of the interface (50 to 200 %) | – | ➕ |
| Ready-made AUR package `yakuda-connect-bin` | – | ➕ |
| Themes, colours, background image | ✅ (8 themes) | ✅ (16 themes, 8 of them with their own picture, your own via `themes.json`) |
| Community card: Discord, Ko-fi, changelog, highlights | ✅ | ✅ |
| Advanced Mode (technical details for each action) | ✅ | ❌ |
| Help "New to Linux?" | ✅ | ✅ |
| Diagnostics & log | ✅ | ✅ |
| App profiles (save and switch all settings, export, import) | ✅ | ✅ |
| App profiles: OpenXR bindings, "turning with the stick" and own pictures in the profile | – | ➕ |
| App profiles: rename, copy, export and delete for every profile | – (only delete, otherwise the active one) | ➕ |
| Settings: foldable cards, state is remembered | – | ➕ |
| Import old settings later on (Settings → Setup) | – | ➕ |
| Take over programs of the old version, with updates | – | ➕ |
| Lock a profile | – | ➕ |
| Reset app | ✅ | ✅ (save as a profile first: ➕) |
| Guided tour | ✅ | ✅ (offered after the setup) |
| Choose a terminal and add your own | ❌ | ✅ |
| Terminal mode (`yc-…` commands) | ✅ | ✅ (Settings → Advanced, upper or lower case: ➕) |
| Sound and microphone back to the PC when the headset is gone | ✅ | ✅ (Settings → Audio) |
| Set and reset the default microphone | ✅ | ✅ (Settings → Audio) |
| Choose microphone and sound automatically when the headset is connected | – | ➕ |
| Config folder | `~/.config/yakuda-connect/` | `~/.config/yakuda-connect-rust/` (the old config is offered on first start) |

---

## 🕓 Verlauf / History

### 2026-12-30 — Python v1.6.3 · Rust v2.0.3

#### 🇩🇪 Deutsch

* **Neu in Rust:** Rückspiegel VR-RearView für Cyberpunk 2077 als Zusatz, mit Frage nach der Installation, Hilfsmods und Updates.
* **Rust holt auf:** WayVR startet wie in Python sofort beim Verbinden der Brille, auch wenn die App bei laufendem Server neu geöffnet wurde.

#### 🇬🇧 English

* **New in Rust:** rear-view mirror VR-RearView for Cyberpunk 2077 as an extra, with a question after the install, helper mods and updates.
* **Rust is catching up:** WayVR starts right away when the headset connects, as in Python, even if the app was reopened while the server was running.

### 2026-12-29 — Python v1.6.3 · Rust v2.0.2

#### 🇩🇪 Deutsch

* **Neu in Rust:** VR-Mikro und VR-Kopfhörer sind Standard, Programme mit „zuerst“ starten, sobald sie da sind.
* **Neu in Rust:** Größe der Oberfläche einstellbar (50 bis 200 %).
* **Neu in Rust:** AUR-Paket `yakuda-connect-bin` mit dem fertigen Programm, mit einmaligem Hinweis in der App.
* **Neu in Rust:** Mods lassen sich auch mit eigenen Startparametern starten, „Optimieren“ steht daneben.

#### 🇬🇧 English

* **New in Rust:** VR microphone and VR headphones are the default, programs marked "first" start as soon as they are there.
* **New in Rust:** adjustable size of the interface (50 to 200 %).
* **New in Rust:** AUR package `yakuda-connect-bin` with the ready-made program, with a one-time note in the app.
* **New in Rust:** mods can be started with your own launch options too, with "Optimize" next to it.

### 2026-12-28 — Python v1.6.3 · Rust v2.0.1

#### 🇩🇪 Deutsch

* **Neu in Rust:** Die App sucht bei jedem Start nach Updates für Mods und Zusätze und zeigt sie zusammen mit den Proton-Updates.

#### 🇬🇧 English

* **New in Rust:** on every start the app looks for updates of mods and add-ons and shows them together with the Proton updates.

### 2026-12-25 — Python v1.6.3 · Rust v0.1.0

#### 🇩🇪 Deutsch

* **Rust holt auf:** Die Einrichtung beim ersten Start ist drin. **Weiter als Python:** ein Fenster statt mehrerer Pop-ups, und die Einstellungen der Python-Version lassen sich übernehmen.
* **Rust holt auf:** xrizer beim ersten Mal. **Anders als Python:** Die App fragt, statt selbst umzustellen.
* **Rust ist hier weiter:** Auf Mint und Ubuntu ist das PPA vorausgewählt, wenn es passt, und OpenComposite kommt mit.
* **Rust ist hier weiter:** obah, XR HOTAS und xrBinder werden als fertige Dateien geladen. Python baut sie auf dem PC.
* **Rust ist hier weiter:** xrBinder wird auch für Steam als Flatpak eingerichtet, und ein Knopf gibt Steam dort Zugriff auf WiVRn.
* **Neu in Rust:** Terminal auswählen, Update-Knopf für xrBinder und XR HOTAS, Frage nach SteamVR beim Entfernen von WiVRn. Die Frage nach xrizer kommt erst nach dem dritten VR-Start.

#### 🇬🇧 English

* **Rust is catching up:** the setup on the first start is in. **Ahead of Python:** one window instead of several pop-ups, and the settings of the Python version can be taken over.
* **Rust is catching up:** xrizer the first time. **Different from Python:** the app asks instead of switching by itself.
* **Rust is ahead here:** on Mint and Ubuntu the PPA is preselected if it fits, and OpenComposite comes along.
* **Rust is ahead here:** obah, XR HOTAS and xrBinder are downloaded as finished files. Python builds them on the PC.
* **Rust is ahead here:** xrBinder is also set up for Steam as a Flatpak, and a button gives Steam access to WiVRn there.
* **New in Rust:** choose the terminal, update button for xrBinder and XR HOTAS, question about SteamVR when removing WiVRn. The question about xrizer only comes after the third VR start.

### 2026-12-24 — Python v1.6.3 · Rust v0.1.0

#### 🇩🇪 Deutsch

* **Rust holt auf:** Mikrofon setzen und Ton zurück zum PC sind drin (Einstellungen → Audio). **Weiter als Python:** Mikrofon und Ton lassen sich fest für die verbundene Brille wählen.
* **Rust ist hier weiter:** Knopf „VR Mirror“ in der Headset-Karte, 8 zusätzliche Designs mit Bild (z. B. Cyberpunk), Controller-Bilder in den Farben des Designs.
* **Rust holt auf:** Design, Tour, Changelog, Highlights sowie Diagnose und Log sind drin.
* **In beiden neu:** „Beheben“, wenn WiVRn nach einem System-Update nicht mehr startet, der Port belegt ist oder der Encoder nicht geht. Beide benutzen dieselbe `known_errors.json`.
* **Rust holt auf:** App-Profile und „App zurücksetzen“ sind drin. „Backup & Wiederherstellen“ war das VR-Backup, das gibt es in Rust schon länger. Profile der Python-Version lassen sich nicht importieren.
* **Rust ist hier weiter:** „Allgemein & Updates“ neu sortiert, zwei Karten lassen sich einklappen.
* Stand: rund 85 % der Python-Funktionen sind in Rust drin, dazu über 30, die es nur dort gibt.

#### 🇬🇧 English

* **Rust is catching up:** setting the microphone and sound back to the PC are in (Settings → Audio). **Ahead of Python:** you can choose a fixed microphone and sound for the connected headset.
* **Rust is ahead here:** "VR Mirror" button in the Headset card, 8 extra designs with a picture (e.g. cyberpunk), controller pictures in the colours of the design.
* **Rust is catching up:** design, tour, changelog, highlights plus diagnostics and log are in.
* **New in both:** "Fix" when WiVRn no longer starts after a system update, the port is in use or the encoder does not work. Both use the same `known_errors.json`.
* **Rust is catching up:** app profiles and "Reset app" are in. "Backup & restore" was the VR backup, which Rust has had for a while. Profiles of the Python version cannot be imported.
* **Rust is ahead here:** "General & Updates" sorted anew, two cards can be folded.
* Status: roughly 85 % of the Python features are in Rust, plus over 30 that only exist there.

### 2026-12-23 — Python v1.6.2 · Rust v0.1.0

#### 🇩🇪 Deutsch

* **Rust holt auf:** Controls-Tab zeigt Spiele, Controller und Belegungen, Tasten lassen sich bearbeiten und speichern, auch bei OpenXR-Spielen. xrBinder und XR HOTAS lassen sich im Installations-Tab installieren.
* Fehler in Python gefunden: Für Vive Focus 3 speichert es `vivefocus3controller.json`, xrizer liest `vivefocus3.json`. Rust findet beide.
* **Rust ist hier weiter:** Nach der ersten Installation des Cyberpunk-Mods erklärt ein Pop-up das VR-Menü auf dem Grip und den Monitor-Ausgang fürs Streamen.
* **Rust holt auf:** Startparameter und Proton-Empfehlungen stehen wie in Python in einer `games.json`. **Weiter als Python:** dazu eine `modding.json`, und eigene Dateien ergänzen alle drei Listen.
* Beide Versionen neu abgeglichen. In Rust fehlt noch: Performance-Setup samt WLAN-Energiesparen und Echtzeit-Rechten, Proton-Reste, Vorschlag einreichen.
* **Rust holt auf:** Performance-Setup mit WLAN-Energiesparen und Echtzeit-Rechten ist drin. Die Firewall-Befehle sind 1:1 dieselben wie in Python. **Weiter als Python:** Jeder Schritt zeigt seinen Zustand und bei Fehlern den Grund. Bei der Firewall zählt nur eine Regel mit dem Namen „wivrn“.
* **Rust holt auf:** OpenXR-Runtime umschalten und WayVR-Design sind drin. **Weiter als Python:** zwei VR-Backups zur Auswahl.

#### 🇬🇧 English

* **Rust is catching up:** the Controls tab shows games, controllers and layouts, buttons can be edited and saved, also for OpenXR games. xrBinder and XR HOTAS can be installed in the Installation tab.
* Bug found in Python: for Vive Focus 3 it saves `vivefocus3controller.json`, xrizer reads `vivefocus3.json`. Rust finds both.
* **Rust is ahead here:** after the first install of the Cyberpunk mod, a popup explains the VR menu on the grip and the monitor output for streaming.
* **Rust is catching up:** launch options and Proton recommendations live in a `games.json` like in Python. **Ahead of Python:** also a `modding.json`, and own files extend all three lists.
* Compared both versions again. Still missing in Rust: performance setup including Wi-Fi power saving and real-time rights, Proton leftovers, submitting a suggestion.
* **Rust is catching up:** the performance setup with Wi-Fi power saving and real-time rights is in. The firewall commands are 1:1 the same as in Python. **Ahead of Python:** every step shows its state and, on errors, the reason. For the firewall only a rule named "wivrn" counts.
* **Rust is catching up:** switching the OpenXR runtime and the WayVR design are in. **Ahead of Python:** two VR backups to choose from.

### 2026-12-22 — Python v1.6.2 · Rust v0.1.0

#### 🇩🇪 Deutsch

* **Rust holt auf:** Games-Tab zeigt die installierten VR-Spiele als Kacheln mit Cover; Suchfeld nur in Rust.
* Reiter „Modding“ im Games-Tab (Beat Saber, Dead Space, Jedi Academy, Jedi Outcast, X4, Portal 2, Left 4 Dead 2, Cyberpunk 2077), Sicherungen für gemoddete Spiele, Filter. Tabelle an Python v1.6.2 angepasst: Lighthouse-Geräte und Online-Tool-Liste hat Python inzwischen auch; neu als fehlend eingetragen: WLAN-Energiesparen, Proton-Reste aufräumen.

#### 🇬🇧 English

* **Rust is catching up:** the Games tab shows the installed VR games as tiles with cover; the search field is Rust only.
* "Modding" page in the Games tab (Beat Saber, Dead Space, Jedi Academy, Jedi Outcast, X4, Portal 2, Left 4 Dead 2, Cyberpunk 2077), backups for modded games, filter. Table adjusted to Python v1.6.2: Python now has lighthouse devices and the online tool list too; newly listed as missing: Wi-Fi power saving, cleaning up Proton leftovers.

### 2026-12-21 — Python v1.6.2 · Rust v0.1.0

#### 🇩🇪 Deutsch

* **Rust hat aufgeholt:** Die Programm-Auswahl bei „+ Programm“ bietet jetzt auch alle installierten Programme aus dem Startmenü (`.desktop`) an, mit Icon und ohne Doppelte zu Tools-Tab und Flatpak.
* **Rust hat aufgeholt:** WiVRn wird auch nach Absturz oder `kill -9` der App beendet (Wächter, wie Python `exit_guard.py`).
* **Rust hat aufgeholt:** Tool-Liste mit Python abgeglichen (Intiface `-bin`, VRCFT-Beta-Hinweis).
* **Rust hat aufgeholt:** „adb reparieren“ (adb-Server neu, udev neu laden, Hinweis auf android-tools-Update und MTP).
* **Rust hat aufgeholt:** Hinweis auf veraltete Pakete (`obsolete_pkgs`, z. B. altes `intiface-central`).
* **Rust hat aufgeholt:** Karte „OpenVR-Kompatibilität“ (Standard, gefundene Ordner, eigener Pfad, deaktiviert).
* **Rust ist hier weiter:** Die OpenVR-Suche findet auch unbekannte Layer (jeder Ordner mit `bin/linux64/vrclient.so` unter /opt, /usr/lib, /usr/lib64, /usr/local, ~/.local).
* **Rust hat aufgeholt:** Karte „Verbindung & Bildqualität“ (10 Bit, nur TCP, Servername, manuell per IP mit Port).
* **Rust hat aufgeholt:** vaapi bekommt das `device` der gewählten Grafikkarte.
* **Rust ist hier weiter:** Gekoppelte Headsets als Kästen mit Zustand pro Brille und Knöpfen direkt in der Zeile.

#### 🇬🇧 English

* **Rust caught up:** the program picker on "+ Program" now also offers all installed programs from the start menu (`.desktop`), with icons and without duplicates to the Tools tab and Flatpak.
* **Rust caught up:** WiVRn is also stopped after a crash or `kill -9` of the app (guard, like Python `exit_guard.py`).
* **Rust caught up:** tool list synced with Python (Intiface `-bin`, VRCFT beta hint).
* **Rust caught up:** "Repair adb" (restart the adb server, reload udev, hint about android-tools update and MTP).
* **Rust caught up:** notice about outdated packages (`obsolete_pkgs`, e.g. the old `intiface-central`).
* **Rust caught up:** "OpenVR compatibility" card (default, found folders, custom path, disabled).
* **Rust is ahead here:** the OpenVR search also finds unknown layers (any folder with `bin/linux64/vrclient.so` under /opt, /usr/lib, /usr/lib64, /usr/local, ~/.local).
* **Rust caught up:** "Connection & picture quality" card (10 bit, TCP only, server name, manual by IP with port).
* **Rust caught up:** vaapi gets the `device` of the chosen graphics card.
* **Rust is ahead here:** paired headsets as boxes with a state per headset and buttons right in the row.

### 2026-12-07 — Python v1.5.4 · Rust v0.1.0

#### 🇩🇪 Deutsch

* **Rust hat aufgeholt:** Autostart-Apps starten automatisch, sobald die Brille verbunden ist (auch bei fremdem Server), und werden beim Serverstopp beendet.
* **Rust hat aufgeholt:** Autostart-Apps werden beendet, wenn die Brille 15 s am Stück getrennt ist; wie in Python abschaltbar. Auch der Server-Neustart bei ausgeschalteter Brille ist da.
* **Rust ist hier weiter:** Die Headset-Karte zeigt den Namen der verbundenen Brille (z. B. „PICO 4 HMD“), auch über WLAN.
* **Rust hat aufgeholt:** Der WiVRn-Port wird wie in Python aus WiVRns config.json gelesen.

#### 🇬🇧 English

* **Rust caught up:** autostart apps start automatically as soon as the headset is connected (also with a foreign server) and are closed when the server stops.
* **Rust caught up:** autostart apps are closed when the headset is gone for 15 s in a row; it can be switched off like in Python. Restarting the server when the headset was switched off is there too.
* **Rust is ahead here:** the Headset card shows the name of the connected headset (e.g. "PICO 4 HMD"), also over Wi-Fi.
* **Rust caught up:** the WiVRn port is read from WiVRn's config.json like in Python.

### 2026-12-03 — Python v1.5.4 · Rust v0.1.0

#### 🇩🇪 Deutsch

* **Rust ist hier weiter:** externe AppImages aktualisieren (Standard aus) und Updates global oder pro Programm abschalten.
* **Rust holt auf:** fehlendes `adb` wird beim APK-Installieren nachinstalliert.
* **Rust hat aufgeholt:** RPM-Installation im Tools-Tab – damit kann Rust jetzt alle Installationsarten der Python-Version.
* **Rust ist hier weiter:** deb-Pakete für Debian/Ubuntu/Mint (VRCX-0, SlimeVR, SpaceCal); SpaceCal ist dadurch auch auf Debian installierbar.
* **Rust ist hier weiter:** Der Tools-Tab erkennt AppImages, die Shelly, der CachyOS-Paketmanager, Gear Lever oder AppImageLauncher installiert haben.
* **Rust holt auf:** Autostart-Karte im Dashboard mit Liste und Start/Stopp von Hand; der automatische Start beim Verbinden fehlt noch.

#### 🇬🇧 English

* **Rust is ahead here:** updating external AppImages (off by default) and switching updates off globally or per program.
* **Rust is catching up:** a missing `adb` gets installed during the APK install.
* **Rust caught up:** RPM install in the Tools tab – Rust now has every install method of the Python version.
* **Rust is ahead here:** deb packages for Debian/Ubuntu/Mint (VRCX-0, SlimeVR, SpaceCal); SpaceCal can now be installed on Debian too.
* **Rust is ahead here:** the Tools tab detects AppImages installed by Shelly, the CachyOS package manager, Gear Lever or AppImageLauncher.
* **Rust is catching up:** Autostart card on the Dashboard with a list and start/stop by hand; starting automatically on connect is still missing.

### 2026-12-02 — Python v1.5.4 · Rust v0.1.0

#### 🇩🇪 Deutsch

* Vergleich angelegt.
* **Rust hat aufgeholt:** Installationsart „Quellcode“ und QuestLHSync – damit kann Rust im Tools-Tab alle Installationsarten der Python-Version außer RPM.
* **Rust ist hier weiter:** Update-Abzeichen in der Seitenleiste mit Sammel-Update (AUR und Flatpak in einem Terminal); die Update-Prüfung der Tools läuft schon beim App-Start.

#### 🇬🇧 English

* Comparison created.
* **Rust caught up:** "source" install method and QuestLHSync – Rust's Tools tab now has every install method of the Python version except RPM.
* **Rust is ahead here:** update badge in the sidebar with updating several at once (AUR and Flatpak in one terminal); the tools update check already runs at app start.
