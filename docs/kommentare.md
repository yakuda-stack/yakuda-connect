# Kommentare zum Code / Code comments

Erklärungen zu Stellen, die man beim Lesen nicht sofort versteht. Im Code selbst stehen keine Kommentare von Claude – sie stehen hier, mit Datei und Funktion.

Explanations for parts that are not obvious at first sight. Claude leaves no comments in the code itself – they live here, with file and function.

---

## `Cargo.toml`: Slint mindestens 1.19.1
- Bis 1.18.1 malte der Software-Renderer Linien (`Path`) auch zwischen die Bereiche, die gerade neu gezeichnet werden. Dadurch lagen die Controller-Linien über offenen Fenstern. Nicht unter 1.19.1 zurückgehen.

## `src/logic/autostart/picker.rs`

### `desktop` / `same_key`
- `same_key` baut denselben Vergleichswert wie die Auslöser-Auswahl: Steam-Start → `appid=<Nummer>`, Flatpak → Flatpak-ID, sonst der Programmname (ohne Pfad, klein). So fällt z. B. `/usr/bin/flatpak run --branch=stable … org.x.Y` aus dem Startmenü weg, wenn `flatpak run org.x.Y` schon in der Flatpak-Gruppe steht.
- Untereinander werden die `.desktop`-Programme nur nach gleichem **Befehl** aussortiert, nicht nach Programmname. Sonst würde z. B. von zwei Java-Programmen (`java -jar A.jar`, `java -jar B.jar`) nur eins übrig bleiben.
- `all()` sammelt die Schlüssel von Tools + Flatpaks einmal und gibt sie an `desktop` weiter – die Tools/Flatpaks selbst werden nicht noch einmal verglichen (das macht schon `retain`).


### `start_staggered`
- Startet die Programme in einem eigenen Thread nacheinander, damit der Wächter (der jede Sekunde prüft) nie wartet.
- `PENDING` hält `(Schlüssel, Nummer)`. Jeder Stopp (`stop_where`) entfernt den Eintrag – der Thread merkt das vor dem nächsten Programm und hört auf.
- Prüfen und Starten passieren, während `lock_pending()` gehalten wird. Sonst könnte ein Stopp genau zwischen „noch gewünscht?“ und „starten“ kommen, und ein Programm liefe danach unbemerkt weiter.
- Wichtig: innerhalb dieser Sperre nie `start_group` / `stop_group` aufrufen – die sperren `PENDING` selbst noch einmal (gleiche Sperre zweimal = hängt für immer). Deshalb gibt es `add_started`.

### `add_started`
- Trägt ein Programm **sofort** in `RUNNING` und seinen Kill-Befehl in `KILLS` ein. Würde man das erst am Ende machen, wüsste ■ während der Wartezeit nichts von den schon gestarteten Programmen.

### `start_all_staggered`
- Schlüssel ist `vr`, die Programme selbst laufen in `vr:<Befehl>`. `stop_all` trifft alles, was mit `vr` anfängt – also beides.

## `src/logic/autostart/watcher.rs`

### `step_vr` / `step_rules` – Startverzögerung
- Kein `sleep`: `VR_READY_SINCE` bzw. `RuleState.ready_since` merken sich, seit wann die Bedingung gilt. Erst wenn `elapsed()` die Wartezeit erreicht, wird gestartet.
- Fällt die Bedingung vorher weg, wird die Zeit auf `None` gesetzt – beim nächsten Mal beginnt die Wartezeit von vorn.

### `step_vr` / `start_vr` – „Sofort starten“
- Seit 30.12.2026: Programme mit dem Haken starten im selben Moment, in dem die Brille verbunden ist, wie in der Python-Version. Ist die VR-Sitzung noch nicht bereit, fängt `retry_overlays` das ab. Die nächsten beiden Punkte gelten nicht mehr. `VrAudio`, `first_ready` und `AUDIO_LIMIT` sind nur noch da, falls man es wieder braucht.
- 29.12.2026: Programme mit dem Haken starten, sobald `wivrn.sink` und `wivrn.source` da sind (`VrAudio`, `first_ready`). Die Wartezeit gilt für sie nicht. WiVRn legt beide erst an, wenn die Sitzung mit der Brille steht, das ist also ein besseres Zeichen als eine feste Zeit.
- Fehlt nur das Mikrofon (z. B. in der Brille aus) oder gibt es kein `pactl`, zählt die normale Wartezeit. Kommt gar kein VR-Ton, geht es nach Wartezeit + 10 Sekunden (`AUDIO_LIMIT`) trotzdem los.
- Die normalen Programme starten nie vor denen mit Haken.
- `VR_INSTANT` verhindert, dass die Programme mit Haken bei derselben Verbindung ein zweites Mal gestartet werden. Beim Trennen setzt `step_vr` es zurück.
- `start_all` überspringt Programme, die schon laufen. Darum kann `start_vr` jede Sekunde aufgerufen werden, ohne doppelt zu starten.

### `retry_overlays` – WayVR startet zu früh
- `session::link()` meldet die Brille, sobald die Netzwerkverbindung steht. Die OpenXR-Sitzung von WiVRn kann etwas später bereit sein. WayVR findet dann keine Brille und beendet sich.
- Neuer Versuch 1 Sekunde nach dem Ende, höchstens 15-mal (`RETRY_WAIT`, `MAX_RETRIES`). Läuft WayVR 20 Sekunden (`EARLY_EXIT`), gilt es als gestartet.
- WayVR beendet sich dabei mit Code 0 („alles ok“). Der Fehler ist also nur daran zu erkennen, dass es sehr früh wieder weg ist.
- Deshalb gilt das nur für die Namen in `OVERLAYS`: Ein eigenes Skript, das normal schnell fertig ist, soll nicht mehrmals laufen.
- `forget_retry` wird beim ▶/■-Knopf aufgerufen, damit ein von Hand beendetes WayVR nicht wieder aufgeht.

### `step_rules` – „Sofort starten“ bei Regeln
- Bei Regeln weiter wie seit 23.12.2026: erst die Wartezeit, dann die Programme mit Haken und das erste normale zusammen. `instant_done` merkt nur noch, dass die Regel gegriffen hat.
- Beim Stoppen zählt die Regel deshalb schon als „gestartet“ (`launched || instant_done`).
- Läuft die Gruppe beim ersten Erfüllen schon (von Hand mit ▶ gestartet), übernimmt der Wächter sie nur und startet nichts dazu.
- Die übrigen Programme kommen mit `add_group_staggered` dazu – das stoppt die Gruppe vorher nicht, sonst würden die Sofort-Programme wieder beendet.

### `allowed` – wessen Server ist das?
- `dashboard::is_own` kennt nur den Server, den genau diese laufende App gestartet hat. Nach einem Neustart der App ist das vergessen.
- `dashboard::is_ours` (in `logic/dashboard/server.rs`) schaut zusätzlich in `~/.cache/yakuda-connect-rust/server.started`: Dort stehen PID und Startzeit des Servers. Beides zusammen gehört nur zu einem Prozess, eine später neu vergebene PID passt also nicht.
- Läuft der Terminal-Modus (`Role::Host`), startet nur er die Programme, sonst kämen sie doppelt.

## `src/logic/system/exit_guard.rs`

### Warum ein Wächter?
- `kill -9`, ein Absturz oder der OOM-Killer beenden die App sofort – keine Zeile Rust läuft mehr, `shutdown()` nie. Das kann nur ein **zweiter** Prozess bemerken.

### `spawn` / `GUARD_SCRIPT`
- Der Wächter ist `bash -c GUARD_SCRIPT yakuda-guard <App-PID>`. Seine Standardeingabe ist eine Pipe; das Schreibende hält nur die App (Rust setzt CLOEXEC, Autostart-Programme erben es nicht). Stirbt die App, schließt der Kernel das Ende → `read` bekommt EOF.
- `read -t 2`: alle 2 s schaut er zusätzlich mit `kill -0`, ob die App noch lebt (falls die Pipe doch offen bliebe).
- `trap '' TERM INT HUP` + eigene Sitzung (`process_group(0)`): `pkill -f yakuda-connect`, Strg+C oder ein geschlossenes Terminal treffen ihn nicht. Der Pfad zur Datei steht deshalb in der Umgebung (`YC_GUARD_FILE`), nicht in der Befehlszeile – sonst würde `pkill -9 -f yakuda-connect` ihn mit abschießen.
- System-bash statt eigenem Rust-Prozess: Im AppImage verschwindet der FUSE-Mount mit der App. Ein Rust-Wächter aus dem AppImage könnte dann abstürzen, bash liegt im System.

### `update` / `cleanup_script`
- Die App teilt ihm den Stand nicht über die Pipe mit, sondern schreibt ein fertiges Aufräum-Skript nach `~/.cache/yakuda-connect-rust/exit-guard.sh` (nur wenn sich etwas geändert hat, `last`). Leeres Skript = nichts zu tun (`[ -s … ]`).
- `own <PGID> <Startzeit>`: gleicher Gedanke wie Python `group_is_ours`. Gibt es die PID nicht mehr, kann eine noch lebende Gruppe nur unsere sein (der Kernel vergibt die Nummer nicht neu, solange die Gruppe existiert). Gibt es sie mit anderer Startzeit → PID neu vergeben → Finger weg.
- Startzeit = Feld 22 aus `/proc/<pid>/stat`, gelesen **hinter** der letzten `)` (der Programmname darf Klammern enthalten). In Rust `nth(19)`, im Skript `awk '{print $20}'` nach `sed 's/.*) //'` – beides zählt ab Feld 3.

### `release`
- Sauberes Ende: „bye“ schicken, bis 2 s warten, sonst `kill`. Danach wird das Skript geleert, damit ein übrig gebliebener Wächter nichts mehr tut.

## `src/tabs/dashboard_tab.rs`

### `show_headsets` / `connected_index`
- `wivrnctl list-paired` sagt nicht, welche Brille gerade verbunden ist. Deshalb raten wir: über USB → die Brille, deren Name den USB-Namen enthält; über WLAN → die, deren Name zu WiVRns `SystemName` passt (in beide Richtungen per `contains`, weil „PICO 4“ und „PICO 4 HMD“ beide vorkommen). Passt keine, nehmen wir die erste – die Liste ist nach „zuletzt benutzt“ sortiert.
- `PAIRED` hält die letzte Liste von `wivrnctl`. So kann `scan_usb` alle 4 s Punkte und Knöpfe neu setzen, ohne `wivrnctl` jedes Mal aufzurufen.

### `check_adb`
- Die Nachschau (`adb_doctor::probe`) fragt den Paketmanager – deshalb nur **einmal pro Problem** (`ADB_PROBED`). Wird die Brille wieder „bereit“, setzt sich das zurück, und die Paketversion wird einmal pro Sitzung als „lief zuletzt mit“ gemerkt (`ADB_SUCCESS_NOTED`).

## `src/logic/dashboard/adb_doctor.rs`

### `probe_state`
- `adb devices` wird über `sh -c "… 2>&1"` aufgerufen: die wichtigen Sätze („doesn't match this client“, „no permissions“) schreibt adb nach **stderr**. Nur stdout zu lesen sähe aus wie „kein Gerät“.
- Reihenfolge = Dringlichkeit: Versionskonflikt zuerst, dann Rechte, dann die Geräteliste.

### `repair`
- udev neu laden nur bei fehlenden Rechten – das fragt nach dem Passwort, und ein unangekündigter Passwort-Dialog sieht aus, als wollte die App etwas Großes tun. `pkexec` bekommt beide `udevadm`-Befehle in einem `sh -c`, sonst käme die Frage zweimal.
- „unauthorized“ nach dem Neustart ist kein Fehlschlag, sondern der erwartete Zwischenschritt: die Brille fragt jetzt nach.
- Bewusst **nicht**: `~/.android/adbkey` löschen (danach müsste jedes Android-Gerät neu freigegeben werden).

## `src/logic/config/lists.rs`

### `bundled` / `own` / `merge`
- Alle drei Listen (`tools.json`, `games.json`, `modding.json`) laufen hier durch: erst die eingebaute Datei, dann die eigene aus `~/.config/yakuda-connect-rust/config/`. Gleicher Schlüssel ersetzt den ganzen Eintrag, ein neuer kommt dazu.
- Eine kaputte eigene Datei wird übersprungen, die App startet trotzdem. Der Grund steht im Terminal.
- `~/.config/yakuda-connect-rust/games.json` (ohne `config/`) ist etwas anderes: Das ist das Ergebnis des Spiele-Scans. Darum der eigene Unterordner.
- Tippfehler in den eingebauten Dateien findet schon `build.rs` beim Bauen.

## `src/logic/config/wivrn_config.rs`

### `net` / `set_manual_discovery`
- „Manuell per IP“ heißt in WiVRn: der Schlüssel `publish-service` steht da und ist `null`. Fehlt er ganz, ist die automatische Erkennung (Avahi) an. Deshalb wird beim Lesen auf `Some(&Value::Null)` geprüft – nicht auf „fehlt“.
- Alles, was dem WiVRn-Standard entspricht (8 Bit, kein TCP-only, leerer Name, Port 9757), wird **entfernt** statt geschrieben. So bleibt die Datei klein, und ein späterer WiVRn-Standard greift.

### `change`
- Lesen → ändern → atomar schreiben in einem. Die Closure bekommt die Map; so muss nicht jeder Setter die drei Zeilen wiederholen.

## `src/logic/system/net.rs`

### `local_ip`
- `UdpSocket::connect` schickt nichts ins Netz, es legt nur fest, über welche Netzwerkkarte Pakete gehen würden. `local_addr()` ist dann die IP dieser Karte – genau die, die das Headset im selben Netz erreicht. Gleicher Trick wie Python `wivrn_net.local_ip`.

## `src/logic/system/openvr_compat.rs`

### `candidates`
- Drei Stufen wie in Python: (1) WiVRns eigene Suchorte – nur die findet WiVRn auch ohne Eintrag („autodetect“), (2) Distro-Orte, (3) **neu**: eine allgemeine Suche – jeder Ordner direkt unter `/opt`, `/usr/lib`, `/usr/lib64`, `/usr/local/lib`, `/usr/local/share`, `~/.local/share`, `~/.local/lib`, der `bin/linux64/vrclient.so` (oder `runtime/bin/…`) enthält. So taucht auch ein Layer auf, den wir nicht kennen.
- Bei der allgemeinen Suche wird pro Ordner nur direkt bzw. unter `runtime/` geschaut (`shallow_root`), nicht jeder Unterordner – `/usr/lib` hat tausende Einträge.
- Doppelte über den echten Pfad (`canonicalize`): `/usr/lib64/xrizer` und `/usr/lib64/xrizer/runtime` landen als ein Eintrag.
- `Steam`/`SteamVR` werden übersprungen: SteamVR bringt ein echtes OpenVR mit, das ist kein Ersatz-Layer.

### `resolve_root` / `normalize`
- Fedora legt die Bibliothek eine Ebene tiefer (`…/runtime/bin/linux64/vrclient.so`). In WiVRns Config muss der Ordner stehen, **unter dem** `bin/linux64` liegt – sonst startet kein Spiel.
- Wer im Dialog in `bin/linux64` landet, bekommt die Endungen abgeschnitten (wie WiVRns eigenes Dashboard).

## `src/tabs/streaming_tab.rs`

### `show_openvr`
- Steht in der Config ein Pfad, der in keiner Fundstelle vorkommt, wird „Eigener Pfad…“ gewählt und der Pfad dort gemerkt (wie Python `select_openvr_key`).
- „Standard“ und „Deaktiviert“ unterscheiden sich in der Datei nur durch **fehlt** vs. **`null`** (`wivrn_config::CompatMode`).

## `src/logic/tools/obsolete.rs`

### `installed_exact`
- `pacman -Qq intiface-central` antwortet auch, wenn nur `intiface-central-bin` installiert ist – das neue Paket „stellt“ den alten Namen „bereit“ (provides). Deshalb zählt nicht der Rückgabewert, sondern nur, ob der **gesuchte Name genau so** in der Ausgabe steht (wie Python `installed_exact`).

### `remove` / `reinstall`
- Laufen im Terminal (Passwort). Ob es geklappt hat, wird danach mit `installed_exact` nachgeprüft – das Terminal selbst meldet keinen verlässlichen Erfolg.

## `src/tabs/tools_tab.rs`

### `obsolete_answer`
- Antwort-Nummern aus dem Popup: 0 = Abbrechen / ✕, 1 = Nur löschen, 2 = Löschen und neu installieren, 3 = OK im Ergebnis.
- 0 merkt sich das Paket nur in der **Frage** (nicht im Ergebnis-Fenster), sonst würde ein Klick auf ✕ nach einem Fehlschlag die Frage für immer abstellen.


## `src/widgets/tray.rs`

### `run`
- Ersetzt `main_window.run()`. `run()` würde die App beenden, sobald das letzte Fenster zu ist – mit Tray soll sie aber versteckt weiterlaufen. Deshalb: Fenster selbst zeigen (`ui.show()`) und `slint::run_event_loop_until_quit()`; Beenden nur noch über `slint::quit_event_loop()` (Tray-Menü „Beenden“, Schließen-Knopf ohne Tray-Option, Signale).
- `on_close_requested` gibt immer `HideWindow` zurück. Ist „Schließen minimiert in den Tray“ an, wird nur versteckt; sonst wird zusätzlich die Schleife beendet → danach läuft wie bisher `shutdown()` in `main.rs`.
- Slint hat kein Ereignis „wurde minimiert“. Deshalb prüft ein Timer alle 300 ms `is_minimized()`. Ist die Option an, wird das Fenster wieder normal gestellt (`set_minimized(false)`) und versteckt – sonst käme es beim nächsten Zeigen minimiert zurück.
- Alle drei Optionen greifen nur, wenn wirklich ein Tray läuft (`tray::running()`). Ohne Tray würde ein verstecktes Fenster nie wieder auftauchen.

### `icon`
- Das App-SVG wird mit Slint gerendert (`load_from_svg_data` → `to_rgba8`). ksni will die Pixel als ARGB (Reihenfolge A, R, G, B), Slint liefert RGBA → `tray::icon_from_rgba` sortiert jedes Pixel um.

## `src/logic/system/tray.rs`

### `available`
- Ein Tray geht nur, wenn ein `org.kde.StatusNotifierWatcher` auf dem Session-Bus ist (KDE, XFCE, Cinnamon …; GNOME nur mit der AppIndicator-Erweiterung). Ohne den ist ksni zwar „gestartet“, aber unsichtbar – deshalb wird vorher mit `busctl --user status` gefragt und die Schalter in den Einstellungen sind sonst aus.

## `src/logic/system/vr_backup.rs`

### `rotate` / `same_content`
- Ein neues Backup entsteht zuerst in `backup.part`. Erst wenn es fertig ist, wird aus dem letzten das vorletzte (`backup-previous`).
- Hat sich nichts geändert, wird nur das Datum erneuert. Sonst wären nach zweimal Klicken beide Backups gleich, und der ältere, gute Stand wäre weg.

### `may_restore_system`
- System-Ordner (`/usr/share/openxr`, `/opt/xrizer`, `/opt/opencomposite`) werden nur zurückgespielt, wenn das Backup **auf diesem System** gemacht wurde: Herkunft `local`, gleiche Distro (`ID` aus `/etc/os-release`) und gleiches Bibliotheks-Layout (`lib64` vs. `lib`). Ein GitHub-Backup oder eins von einer anderen Distro könnte sonst Pakete kaputt machen. Der Grund landet als Hinweis im Ergebnis (`bak_note_*`).

### `restore_system_openxr`
- Erst alles in einen Staging-Ordner in `/tmp` kopieren, dann **ein** `pkexec`-Aufruf mit einem kleinen Skript – so kommt die Passwortabfrage nur einmal.

### `heal_user_manifests`
- Ein Manifest aus einem fremden Backup zeigt oft auf eine Bibliothek, die es hier nicht gibt (anderer Pfad, `lib` statt `lib64`). Dann wird `library_path` auf die lokale WiVRn-Bibliothek umgebogen. 64 oder 32 Bit wird am ELF-Kopf erkannt (Byte 4: 1 = 32 Bit, 2 = 64 Bit, `elf_class`), damit die 32-Bit-Datei nicht auf die 64-Bit-Bibliothek zeigt.

### `auto_on_start`
- Läuft nur einmal: Ist schon ein Backup da oder steht `vr_backup_created` in `settings.json`, passiert nichts. Gesichert wird nur, wenn überhaupt eine VR-Umgebung da ist – sonst wäre das Backup leer.

## `src/tabs/settings_tab.rs`

### `setup_backup` / `run_backup`
- Alles, was Dateien kopiert oder lädt, läuft in einem eigenen Thread; das Ergebnis kommt mit `upgrade_in_event_loop` zurück. `backup-busy` sperrt die Knöpfe, damit nicht zwei Aufträge gleichzeitig laufen.
- `backup-ask` ist eine Zahl statt zwei Bool-Werten: 1 = Wiederherstellen, 2 = GitHub-Sync. So kann nur eine Rückfrage offen sein, und `backup-confirm` weiß, welche gemeint war.

## `src/logic/games/appinfo.rs`

### `read`
- `appinfo.vdf` ist Steams Zwischenspeicher über **alle** Apps und oft über 100 MB groß. Vor jeder App stehen AppID und Größe, deshalb wird alles, was nicht installiert ist, mit `seek_relative` übersprungen statt gelesen.
- Drei Formate (v39, v40, v41): v41 hat statt der Feldnamen nur Nummern, die Namen stehen als Tabelle am Dateiende (`name_table`). Unbekanntes Format → `None`, dann entscheidet nur `vr_files`.
- Ein kaputter Eintrag wird ausgelassen, der Rest zählt trotzdem.

### `read_dir` / `read_shard`
- Seit Dezember 2026 schreibt Steam statt der einen Datei einen Ordner mit 256 kleinen Dateien (v42). Jede hat einen Kopf (44 Byte), eine Liste der Apps mit ihrer Größe, die Feldnamen und danach die Daten. Vor den Daten jeder App stehen 20 Byte Prüfsumme.
- Gibt es den Ordner, zählt er. Sonst wird die alte Datei gelesen.

### `common`
- Der Block `common` liegt eine Ebene tiefer, in einem Rahmen namens `appinfo`. Wer nur oben sucht, findet nie etwas, und die Liste wäre ohne Fehlermeldung leer.

### `says_vr`
- VR ist ein Spiel, wenn ein `…vrsupport`-Feld, `playareavr` oder Valves Kategorie 31, 53 oder 54 gesetzt ist. 52 („Tracked Controller“) zählt absichtlich nicht.

## `src/logic/games/scan.rs`

### `check_files`
- Der Durchlauf durch den Spielordner ist langsam. Das Ergebnis wird mit einem Stempel (Änderungszeit + Pfad des Ordners) in `games.json` gemerkt und nur neu geprüft, wenn der Stempel nicht mehr passt.
- Ändert sich die Erkennung in `vr_files.rs`, `CHECK_VERSION` hochzählen, dann wird alles neu geprüft.

### `in_tools_tab`
- Doppelte Absicherung neben dem Steam-Typ „Application“: Fehlt eine App in `appinfo.vdf`, greift trotzdem die Tool-Liste. Gilt auch für die gemerkte Liste in `saved`, damit ein neu aufgenommenes Tool sofort verschwindet.

## `src/logic/games/covers.rs`

### `load` / `half`
- Ein Slint-`Image` darf nicht zwischen Threads wandern, die reinen Pixel (`SharedPixelBuffer`) schon. Deshalb wird im Hintergrund geladen und das `Image` erst im UI-Thread gebaut (`games_tab.rs`).
- Steam-Cover sind 600×900 (rund 2 MB im Speicher). `half` halbiert sie, das reicht für die Kacheln und spart drei Viertel.

### `cached`
- Neuere Steam-Versionen legen Bilder teils in einen Unterordner mit Hash-Namen. Deshalb wird auch eine Ebene tiefer gesucht.

## `src/tabs/games_tab.rs`

### `GAMES` / `COVERS`
- `thread_local!`, weil `Image` nur im UI-Thread leben darf. Die Suche baut die Kacheln aus diesen beiden Listen neu, ohne Dateien anzufassen.

## `ui/tabs/games.slint`

### `GameTile` / `hovered`
- Liegt die Maus auf ▶, meldet die Fläche darunter kein `has-hover` mehr. Deshalb zählen beide zusammen, sonst würde der Knopf flackern.
- Der Hover-Bereich wird mit `opacity` ein- und ausgeblendet, nicht mit `if`: Auf Elemente in einem `if` kann `hovered` nicht zugreifen.

### Haken im Popup (`ui/widgets/game_settings.slint`)
- Die vier Haken stehen in zwei Reihen (`for start in [0, 2]`, darin `for column in 2`). Ein Haken schreibt mit `toggles[start + column].on = on` direkt in die Liste, danach baut `options-changed` die Vorschau neu.

## `src/logic/games/vdf.rs`

### `set` / `remove`
- Steams Dateien werden nicht komplett neu geschrieben, sondern nur an der einen Stelle geändert (`splice`). Alles andere bleibt Byte für Byte gleich, auch Zeichen, die kein gültiges UTF-8 sind. Deshalb arbeitet die Datei mit `&[u8]` statt `String`.
- `base` muss es schon geben (`…/Valve/Steam`), nur `path` darunter wird bei Bedarf angelegt. Ist die Datei kaputt oder sieht anders aus als erwartet, kommt `None` zurück und es wird nichts geschrieben.

### `child`
- `Option<Option<…>>`: außen `None` = Datei kaputt, innen `None` = Eintrag fehlt nur. Beim Fehlen darf angelegt werden, bei „kaputt“ nicht.

## `src/logic/games/steam_config.rs`

### `files`
- Bei mehreren Steam-Konten oder Steam nativ + Flatpak zählt die zuletzt geänderte `localconfig.vdf`, das ist das zuletzt benutzte Konto. `config.vdf` kommt immer aus derselben Steam-Installation.

### `change` / `replace`
- Vor dem Schreiben wird die alte Datei als `*.vdf.yakuda.bak` gesichert (immer nur die letzte). Geschrieben wird erst in `*.part` und dann umbenannt, damit bei einem Absturz nie eine halbe Datei bleibt.
- `set_proton` und `set_launch_options` lesen danach noch einmal nach. Nur wenn der Wert wirklich drinsteht, meldet die App Erfolg.

## `src/logic/games/games_list.rs`

### `Rules`
- Startparameter und Proton eines Spiels. Dieselben Felder gehen auch in `modding.json` (`mods_list::Mod`, `serde(flatten)`), damit alles zu einem Mod an einer Stelle steht. Steht ein Spiel in beiden Dateien, gelten die Startparameter aus beiden, beim Proton geht `games.json` vor.

## `src/logic/games/launch_options.rs`

### `Toggle::before`
- Alles, was mit `-` oder `+` anfängt, ist ein Parameter für das Spiel und kommt hinter `%command%`. Umgebungsvariablen und Programme wie `gamemoderun` kommen davor. Darum muss das in der JSON-Datei niemand angeben.

### `WOW64`
- Portal, Portal 2 und Left 4 Dead 2 sind 32-Bit-Spiele. Ohne `PROTON_USE_WOW64=1` sucht Proton für sie `bin/vrclient.so` in 32 Bit, die im Paket `xrizer` fehlt. Mit dem Schalter nimmt es `bin/linux64/vrclient.so`.

### `parse` – lange Schalter
- Ein Schalter kann aus vielen Teilen bestehen (Portal: `+mat_vsync 0 …`). Er gilt als an, wenn die Teile zusammenhängend dastehen. Nur bei höchstens `MAX_LOOSE` Teilen dürfen sie verstreut sein, sonst würde z. B. die `0` aus einem eigenen `+fps_max 0` verschwinden.

### `parse` / `compose`
- `parse` nimmt die bekannten Schalter des Spiels aus dem vorhandenen Text heraus, der Rest landet unter „Eigene Parameter“. `compose` setzt alles wieder zusammen: Umgebungsvariablen, Wrapper, `%command%`, Spiel-Argumente.
- Sind in Steam noch gar keine Startparameter gesetzt, sind die empfohlenen Schalter (★) vorausgewählt. Gespeichert sind sie dann noch nicht, darum steht dort „Noch nicht in Steam gespeichert“.
- Bleibt nur `%command%` übrig, wird ein leerer Text gespeichert.
- Ein Schalter darf aus mehreren Teilen bestehen (NVIDIA-Videodecoder, Dead Space). Er gilt nur als an, wenn alle Teile da sind; sonst bleiben sie unter „Eigene Parameter“.

### `choices`
- Liefert die Schalter für ein Spiel: erst die eigenen, dann die allgemeinen. Schalter für NVIDIA oder AMD kommen nur bei passender Karte. Steht so einer trotzdem schon in Steam, bleibt er unter „Eigene Parameter“ erhalten.
- Hat jemand schon Startparameter in Steam, wird nichts automatisch angehakt. Dafür gibt es „↺ Empfohlene Werte“.

## `src/logic/games/gamemode.rs`

### `ways`
- Unter Arch liegt GameMode in den normalen Paketquellen, AUR-Helfer sind nur ein zweiter Weg. Der Befehl trägt dich dort auch in die Gruppe `gamemode` ein, das wirkt erst nach neuem Anmelden.
- Leere Liste = kein Weg bekannt, dann blendet `available` in `game_settings.rs` den Schalter aus. Ist er in Steam schon gesetzt, bleibt er sichtbar.

## `src/logic/system/gpu.rs`: `vendor`
- Hersteller der in „Streaming“ gewählten Karte. Bei „Automatisch“ hat NVIDIA Vorrang, wie in Python.

## `src/logic/games/proton.rs`

### `custom` / `valve`
- In Steams Config gehört der interne Name, nicht der Ordnername. Bei GE, CachyOS usw. steht er in `compatibilitytool.vdf`, bei Valves Proton folgt er einem festen Muster („Proton 10.0“ → `proton_10`, „Proton 5.13“ → `proton_513`).

## `src/widgets/game_settings.rs`

### `back_to_mod`
- Wird das Fenster aus dem Reiter „Modding“ heraus geöffnet, merkt sich `from_mod` das. Nach dem Speichern geht es von selbst zu, und die Meldung steht im Fenster des Mods. Klappt das Speichern nicht, bleibt es offen. Von Hand über „Proton & Startparameter“ geöffnet, bleibt es immer offen.

### `save` / `close_steam` / `apply`
- Steam hält seine Einstellungen im Speicher und schreibt sie beim Beenden zurück. Alles, was vorher geändert wurde, wäre wieder weg. Deshalb: fragen, `steam -shutdown`, bis zu 30 Sekunden auf das Ende warten, erst dann schreiben. Beendet sich Steam nicht, wird nichts geschrieben.
- `install_gamemode` wartet in einem Thread, bis das Terminal zu ist, und prüft dann selbst nach. Der Haken kommt erst, wenn `gamemoderun` wirklich da ist, sonst würde das Spiel nicht starten.
- `apply` schreibt nur, was sich geändert hat: Proton nur bei anderer Auswahl, Startparameter nur bei anderem Text.
- Als „zu“ gilt Steam erst, wenn es zweimal hintereinander (`STEAM_GONE`, Abstand 0,5 s) nicht mehr läuft. Danach startet `restart_steam` es wieder, auch wenn das Speichern nicht geklappt hat. Lief Steam vorher gar nicht, wird es nicht gestartet.

## `src/logic/games/vr_check.rs`

### `problem` / `judge`
- Proton fragt beim Start die Datei `openvrpaths.vrpath`, wo VR ist, auch bei reinen OpenXR-Spielen. Steht dort etwas Falsches, läuft das Spiel flach.
- WiVRn schreibt diese Datei erst, wenn die Brille verbunden ist. Vorher sagt sie nichts aus, dann zählt die Einstellung in WiVRns `config.json`.
- Läuft der WiVRn-Server nicht, gibt es keine Warnung. Dann nutzt jemand vielleicht SteamVR, und das ist in Ordnung.

### `widgets/vr_check.rs`: `before_start`
- Der eigentliche Start wartet als Funktion in `WAITING`, bis die Prüfung fertig ist oder jemand auf „Trotzdem starten“ klickt. So benutzen alle vier Start-Knöpfe dieselbe Prüfung.

## `src/logic/games/all_backups.rs`

### `gone` / `still_silent` / `stop_asking`
- „Nicht mehr fragen“ speichert die Spielnummer mit der neuesten Sicherung (`backup_gone_silent`). Der Eintrag verschwindet, sobald das Spiel beim App-Start wieder installiert ist oder eine neuere Sicherung da ist. Wird es danach wieder gelöscht, kommt die Frage erneut.
- Fehlt ein Steam-Laufwerk (`steam::missing_library`) oder findet die App gar keine Spiele, fragt sie nicht. Sonst sähen alle Spiele darauf wie gelöscht aus. Ein leerer Einhängepunkt ohne `steamapps` zählt auch als fehlend.

### `remove_old` / `outdated`
- Läuft einmal beim App-Start im Hintergrund. Spiel- und Mod-Sicherungen zählen getrennt, von jeder Art bleiben die 2 neuesten.
- `entries(&appid, true)`: „Vor dem Mod“ gilt hier immer als gesperrt, auch wenn das Spiel gerade nicht gefunden wird (z. B. Festplatte nicht eingehängt).

### `all` / `remember_name`
- Ein gelöschtes Spiel steht nicht mehr in Steams Liste, sein Name wäre also weg. Darum legt jede neue Sicherung eine Datei `name` neben die Sicherungen. Für ältere Sicherungen sucht die App den Namen in der gemerkten Spieleliste, in der Mod-Liste und in Steams `appinfo`.
- Findet sie nichts, steht dort „Unbekanntes Spiel (Nummer)“.

### `entries` / `remove`
- Gesperrt ist nur die Sicherung „Vor dem Mod“, und nur solange das Spiel installiert ist. Ohne sie kann die App den Mod nicht sauber entfernen.
- Ist das Spiel weg, wird vor dem Löschen auch `state.json` entfernt (`snapshot::forget_mod`), sonst würde `snapshot::delete` die Sicherung weiter schützen.
- Beim Löschen wird neu geprüft, was gesperrt ist. Die Anzeige allein reicht nicht, das Spiel kann inzwischen wieder installiert sein.

### `steam::missing_library`
- Liegt ein Spiel auf einem Laufwerk, das gerade nicht verbunden ist, sieht es für die App wie gelöscht aus. Darum der gelbe Hinweis.

## `src/logic/games/backup.rs`

### `create` / `fill`
- Gesichert wird erst in einen Ordner mit der Endung `.part`, der am Ende umbenannt wird. Bricht etwas ab, bleibt keine halbe Sicherung in der Liste.
- Schlägt auch nur eine Datei fehl, gilt die ganze Sicherung als fehlgeschlagen. Das ist Absicht: Danach wird vielleicht die Umgebung gelöscht.
- Der Ordner ist nur für den eigenen Benutzer lesbar (`0o700`), weil in den Einstellungen auch Anmeldedaten stecken können.

### `walk`
- Verknüpfungen (Symlinks) werden nie verfolgt. `Documents` kann z. B. auf den echten Dokumente-Ordner zeigen, der soll nicht mit in die Sicherung.

### `restore`
- Löscht nichts, sondern kopiert drüber. Nur wenn der Schalter hinter dem ⚙ an ist, legt `game_backup.rs` vorher eine Sicherung vom jetzigen Stand an (Standard: aus). Sonst kommt eine kurze Rückfrage, weil der jetzige Stand dann weg ist.

## `src/logic/games/registry.rs`
- `user.reg` ist eine Textdatei: Jeder Abschnitt fängt mit `[Software\\\\Firma\\\\Spiel]` an. Gesichert werden nur Abschnitte von Spielen, nicht die von Wine, Microsoft usw. (`SYSTEM`) – die gehören zur jeweiligen Proton-Version.
- `merge` ersetzt beim Zurückspielen genau diese Abschnitte und lässt den Rest der neuen Umgebung stehen. Das Spiel muss dafür zu sein, sonst schreibt Wine die alte Fassung wieder zurück.

## `src/logic/games/prefix.rs`

### `Prefix::find`
- Ein Spiel kann in mehreren Bibliotheken Reste haben. Zuerst zählt die Bibliothek, in der das Spiel installiert ist. Nur rein numerische AppIDs sind erlaubt, damit nie ein falscher Ordner gelöscht wird.

### `Prefix::delete`
- Erst umbenennen, dann löschen: Bricht das Löschen ab, findet Steam trotzdem keine halb gelöschte Umgebung. Verknüpfungen darin (z. B. `z:` auf `/`) werden nur selbst entfernt, nicht ihr Ziel.

### `game_running`
- Steam startet jedes Spiel mit `AppId=<Nummer>` in der Befehlszeile, danach wird in `/proc` gesucht.

## `src/widgets/game_backup.rs`

### `run`
- Reihenfolge: sichern → Bilder verschieben → erst dann löschen bzw. Proton umstellen. Jeder Fehler bricht ab, bevor etwas weg ist.

### `game_settings.slint`: `backups-open` / `options-open`
- „Sicherungen“ und „Startparameter“ sind nie gleichzeitig offen, sonst passt das Popup nicht ins Fenster. Im kleinen Fenster scrollen die Haken und stehen einspaltig.

## `src/logic/games/recommended.rs`

### Neue Empfehlung eintragen
- `Build` = eine Proton-Sorte (Name, GitHub-Repo, Suchwörter), `Pick` = Sorte + Stichwort + Erklärung für die Liste. Beides steht in `assets/config/games.json` (`proton_builds`, `proton_default`, `proton` beim Spiel); der erste Eintrag bekommt den ★.

### `Build::find` / `is_other_latest`
- Zuerst zählt unser eigener Ordner (`yakuda-<Sorte>-latest`). Gibt es den nicht, zählt auch eine fremde „Latest“-Version (ProtonPlus) oder ein Paket aus `/usr`, damit nichts doppelt geladen wird. Feste alte Versionen wie `GE-Proton11-3` zählen absichtlich nicht.
- Passen mehrere, gewinnt der genaue Name, danach der neueste Bau. Die Zeit steht als erste Zahl in der Datei `version` jedes Proton-Ordners (`Proton.built`). Vorher zählte das Alphabet, und „Proton-GE-RTSP“ (Version 10) stand vor „Proton-RTSP Latest“ (Version 11).

## Warnung bei älterem Proton (`proton.rs`, `prefix.rs`)

### `major` / `major_of`
- Jede Proton-Version hat im Skript `proton` die Zeile `CURRENT_PREFIX_VERSION`, jede Umgebung eine Datei `version` (erste Zeile). `major_of` nimmt daraus die erste Zahl: `GE-Proton10-33` → 10, `CachyOS-11.0-100` → 11.
- 0 heißt „unbekannt“. Dann gibt es keine Warnung, z. B. bei „Steam-Standard“.

### `Prefix::is_newer_than`
- Verglichen wird nur die Hauptversion. Beim Wechsel zurück bleiben Dateien liegen, die es im alten Proton nicht gibt (so stürzte VRChat an `iyuv_32.dll` ab).

### `game_backup::run`
- Bei „Proton-Umgebung neu anlegen“ gilt die Reihenfolge: sichern, Bilder retten, Umgebung löschen, dann Proton speichern. Klappt die Sicherung nicht, wird nichts gelöscht.

## `src/widgets/proton_changed.rs`

### `after_update` / `is_jump`
- `majors` merkt sich vor dem Update die Hauptversion. Das Fenster kommt nur, wenn sie steigt (z. B. 10 auf 11) und die Umgebung des Spiels noch älter ist. So nervt es nicht bei jedem kleinen Update.
- Die Sicherung entsteht nach dem Update, aber vor dem nächsten Spielstart. Erst beim Start baut Proton die Umgebung um.

### `row` / `pictures_safe`
- Spiele ohne Proton-Umgebung (nie gestartet) stehen nicht im Fenster, dort kann nichts fehlen.
- Der Satz zu den VRChat-Bildern erscheint nur, wenn sie wirklich verknüpft oder schon gerettet sind.

## `src/logic/games/proton_install.rs`

### `install` / `swap`
- Geladen und entpackt wird in `compatibilitytools.d/.yakuda-<Sorte>-latest.part`, erst am Ende wird der alte Ordner getauscht. Bei einem Fehler bleibt die alte Version stehen.
- `in_use`: Läuft gerade ein Spiel mit dieser Version, wird nicht getauscht.

### `tool_file`
- Steam merkt sich bei jedem Spiel den internen Namen aus `compatibilitytool.vdf`. Wir schreiben dort immer denselben Namen hinein, deshalb bleibt die Auswahl nach einem Update bestehen. Die echte Version steht in `.yakuda-version`.

### `rank`
- Wählt die Datei zum PC: kein Quellcode, kein `-llvm`, kein ARM auf x86. `x86_64_v3` nur, wenn die CPU es kann, sonst stürzt Proton sofort ab.

### `check_daily`
- Hat GitHub bei einer Sorte nicht geantwortet, wird die Uhrzeit nicht gemerkt und beim nächsten Start noch einmal gefragt.

## `ui/widgets/proton_picker.slint`
- Eigene Auswahlliste statt `ComboBox`, weil die nur einfachen Text kann (kein ★, keine Farben, keine Zwischenüberschrift).

## `src/logic/games/vrchat.rs`

### `set_cache_size`
- Alle anderen Einträge in VRChats `config.json` bleiben erhalten. Ist die Datei kaputt, wird nichts geschrieben. Bei 30 GB (Standard) wird der Eintrag entfernt.

### `configured_dir` / `linux_path`
- In der `config.json` kann man Cache und Fotos woanders hinlegen. Dort stehen Windows-Pfade: `Z:` ist das ganze Linux-System, `C:` der Ordner `drive_c` der Proton-Umgebung. Andere Laufwerke kennen wir nicht, dann fehlt die Angabe „Belegt“.

## `src/logic/games/pictures.rs`

### `link` / `link_to`
- Der Bilder-Fix legt `Bilder/VRChat` als Verknüpfung in die Proton-Umgebung an. Einen echten Ordner benennt er vorher in `VRChat_backup` um (bei Bedarf mit Zahl). Klappt die Verknüpfung nicht, bekommt er seinen alten Namen zurück.

## `src/logic/games/video_check.rs`

### `playback`
- Es zählt nur, was im Log zuletzt passiert ist. Ein alter Fehler ist egal, wenn danach ein Video lief.

### `host`
- Die aufgelösten Video-Links enthalten deine IP-Adresse. Deshalb kommt nur der Name der Seite in Anzeige und Bericht, z. B. `googlevideo.com`.

### `untrusted`
- VRChat dokumentiert den Registry-Eintrag nicht. Gesucht wird ein Name mit „allow“ und „untrusted“. Gibt es keinen oder widersprechen sich mehrere, fehlt die Zeile, statt zu raten. Läuft VRChat gerade, kann der Wert noch der alte sein.

## `ui/widgets/vrchat_extras.slint`

### `VideoCheckPopup`: `end`
- `preferred-height` rechnet umgebrochene Zeilen nicht mit. Der leere Balken `end` steht hinter der letzten Zeile und zeigt so die echte Höhe der Liste.

### SVG-Symbole statt Emojis
- Emojis wie 📂 hängen von den installierten Schriften ab und bleiben auf manchen Systemen leer. Deshalb liegen die Symbole als SVG in `assets/icons/`. `colorize-icon` färbt sie wie den Knopftext.

## `src/logic/games/shortcuts.rs`

### `parse` / `dump`
- `shortcuts.vdf` ist binär: Typ-Byte, Name, Wert, `08` = Ende. Alles, was wir nicht ändern, kommt Byte für Byte wieder heraus (Test `keeps_every_byte`). Bei einem unbekannten Typ wird abgebrochen und nichts geschrieben.

### `computed_id`
- Nicht-Steam-Spiele haben immer eine AppID mit gesetztem obersten Bit (ab 2147483648), daran erkennt `is_shortcut` sie. Berechnet wird sie aus Pfad + Name (CRC32), deshalb bekommt dasselbe Spiel beim zweiten Mal keinen doppelten Eintrag.
- Gestartet wird über `steam://rungameid/…` mit einer 64-Bit-Zahl (`start_game` in `steam.rs`), weil `-applaunch` nur echte Steam-Spiele kennt.
- Ihre Startparameter stehen in `shortcuts.vdf` statt in `localconfig.vdf`. `steam_config` leitet das automatisch um.

## `src/logic/games/my_games.rs`

### `change`
- Ist `my_games.json` kaputt, wird nichts gespeichert, sonst wären die alten Einträge weg.

### `command`
- Eigene Programme laufen über `sh -c`, damit Startparameter wie bei Steam funktionieren (`FOO=1 mangohud %command% -x`). Der Pfad wird vorher sicher in Anführungszeichen gesetzt.

## `src/widgets/add_game.rs`

### `register`
- Schreibt erst, wenn Steam zu ist (`when_steam_closed` in `game_settings.rs`), sonst überschreibt Steam die Datei beim Beenden.
- Windows-Spiele bekommen gleich die beste installierte Proton-Version und den OpenXR-Import, sonst starten sie nicht oder ohne VR.

### `remove`
- Entfernt nur den Eintrag in der App. In Steam und auf der Festplatte bleibt alles.

## `src/logic/games/optimize.rs`

### `plan`
- Vergleicht Steams Einstellungen mit den Empfehlungen. `None` heißt: hier gibt es nichts zu optimieren (eigene Linux-Programme und Nicht-Steam-Spiele ohne `.exe`, denen Proton schaden würde).

## `src/widgets/game_settings.rs`: `optimize`
- „Optimieren“ hat keinen eigenen Speicherweg. Es öffnet die Spiel-Einstellungen, wählt alles Empfohlene aus und speichert dort. So kommen auch hier die Fragen zu Sicherung und Steam.
- Fehlt Proton, merkt sich `save_after_install`, dass nach der Installation gespeichert werden soll. Schließt man das Fenster vorher, passiert nichts mehr.

## `src/tabs/games_tab.rs`: `check_states` / `fetch_cover`
- `check_states` liest für jedes Spiel Steams Dateien, darum im Thread. Danach werden nur die Zeichen auf den Kacheln geändert.
- `TRIED` merkt sich, welche Cover schon versucht wurden, damit ein Scan nicht jedes Mal wieder fragt.

## `src/logic/games/covers.rs`: `download`
- Neuere Spiele haben einen Prüfcode im Bildpfad. Der steht in Steams `appinfo.vdf` (`cover_paths`). Erst danach werden die alten festen Namen probiert.

## `src/widgets/optimize_all.rs`

### `next_step`
- Läuft zweimal durch: erst fragen (Steam) und fehlende Proton-Versionen installieren, danach (`installed` = true) weiter zu `close_steam`. Fehlt die Version dann immer noch, wird abgebrochen, statt endlos zu installieren.
- `MAY_CLOSE_STEAM` merkt sich das Ja für genau einen Durchlauf.

### `close_steam` / `work`
- `RUNNING` merkt sich vor dem Beenden von Steam, welche Spiele liefen. Danach wäre das nicht mehr zu sehen, weil Steam sie mit beendet.

### `one`
- Ein Spiel nach dem anderen: sichern → Bilder retten → VRChat-Extras → speichern. Geht etwas schief, bleibt dieses Spiel unverändert in Steam und die anderen laufen weiter. Das Ergebnis steht am Ende im Fenster.

## `src/logic/games/dead_space.rs`

### `inspect` / `flags`
- Liest nur die ersten 4096 Bytes der EXE. Ab Byte 60 steht, wo der PE-Kopf beginnt; 22 Bytes dahinter liegen die Merkmale. Bit `0x20` heißt „darf 4 GB Speicher benutzen“.
- `.bind` = Steams Schutzhülle (muss weg), `.ooa` = Version der EA-App (geht nicht). Vorbereitet ist die EXE erst, wenn das 4-GB-Bit gesetzt und `.bind` weg ist.

### `script` / `find_script`
- Das Skript kommt aus Patolas neuestem Release, das es enthält. Ohne passende SHA-256-Prüfsumme von GitHub wird es nicht ausgeführt.

### `prepare`
- Der Rückgabewert des Terminals sagt nichts über das Skript aus. Deshalb wird danach die EXE neu geprüft.

### `put_back`
- Erst neben die EXE kopieren, dann umbenennen. Bricht das Kopieren ab, bleibt die alte EXE heil.
- Patolas Skript legt die Sicherung nur einmal an. Nach einem Spiel-Update wäre „Original zurück“ also die EXE von vor dem Update; dann hilft „Dateien überprüfen“ in Steam.

## `src/logic/mods/mods_list.rs`

### `is_valid`
- Eigene Einträge werden geprüft, bevor die App sie benutzt. Beim Entfernen eines Mods löscht sie die Ordner aus `own_dirs`. Ein leerer Eintrag oder `..` würde das ganze Spiel oder fremde Ordner treffen, solche Einträge fliegen deshalb raus.

## `src/logic/mods/list.rs`

### `paused` / `listed`
- Spiele mit `"paused": true` in `modding.json` stehen nicht im Reiter „Modding“, weil ihr Mod gerade nicht läuft (Portal: xrizer fehlt `SetOverlayRaw`). Ist der Mod schon installiert, bleibt die Karte sichtbar, sonst könnte man ihn nicht mehr entfernen. Läuft es wieder, reicht es, `paused` aus der Datei zu nehmen.

### `mods` / `ready`
- Ein Eintrag mit `tool` wird vom Mod-Programm selbst verwaltet (BSManager, X4VRMOD). Ein Eintrag ohne `tool` richtet die App Schritt für Schritt ein.
- `flat` = von Haus aus kein VR-Spiel. Solche Spiele stehen erst im Reiter „Games“, wenn der Mod fertig ist.
- Beat Saber gilt als gemoddet, wenn im Steam-Ordner oder in einer Beat-Saber-Kopie von BSManager ein `Plugins`-Ordner mit Inhalt liegt. BSManager legt sie unter Linux in `~/.local/share/BSManager/BSInstances` ab, bei älteren Installationen unter „Dokumente“, oder dort, wo es in seiner `config.json` steht (`installation-folder`).

### `State::Optional` / `free` / `differs` / `optimizable`
- `Optional` heißt: weicht von der Empfehlung ab, sperrt aber nichts. `free(true)` macht aus einem offenen Schritt oder einem Problem so einen Hinweis, `blocks` sagt, ob ein Schritt noch erledigt werden muss.
- Das gilt erst, wenn der Mod installiert ist. Bei der ersten Einrichtung bleiben Proton und Startparameter ein normaler Schritt, sonst würde das Spiel ohne VR starten.
- `optimizable` zeigt den gelben Knopf „Optimieren“. `differs` gilt auch, wenn nur ein eigener Startparameter stört (`conflicts`), dabei hilft „Optimieren“ nicht.
- `must_have` in `modding.json` bleibt Pflicht. Left 4 Dead 2 hat VAC, ohne `-insecure` droht ein Bann.

## `src/logic/mods/addons.rs`

### `install` / `put`
- Reihenfolge: laden, entpacken, planen (`plan`), Originale sichern, Liste (`record.json`) schreiben, erst dann kopieren. Bricht etwas ab, weiß die App immer, was von ihr ist.
- Liegt schon eine Einstellungsdatei (`.ini`, `.yml`) da, bleibt sie.

### `take_back`
- Entfernt wird nur, was noch die gemerkte Größe hat. Hat ein Spiel-Update die Datei ersetzt, bleibt sie, sonst käme eine alte Datei zurück.

### `switch`
- Wine nimmt normalerweise seine eigene `winmm.dll`. Der Eintrag `native,builtin` in der `user.reg` sagt: erst die aus dem Spielordner. So müssen die Startparameter nicht geändert werden, denn `WINEDLLOVERRIDES` benutzt dort oft schon der VR-Mod, und ein zweiter Eintrag würde den ersten überschreiben.
- OptiScaler heißt deshalb `winmm.dll` (sonst `version.dll` oder `wininet.dll`) und nicht `dxgi.dll`. Der Cyberpunk-VR-Mod verträgt keine zweite `dxgi.dll`.
- OpenXR CAS ist ein OpenXR-Layer. Es steht in der `system.reg` unter `ApiLayers\\Implicit`, dort sucht der OpenXR-Loader danach.

### `switch` ohne DLL
- Ist `dll` leer, gibt es nichts umzustellen (Rückspiegel, wenn RED4ext schon vorher eingerichtet war).

## `src/logic/mods/rearview.rs`

### `HELPERS` / `needed`
- VR-RearView braucht vier Hilfsmods. `marker` ist die Datei, an der die App erkennt, ob einer schon da ist. Geladen wird nur, was fehlt oder was die App früher selbst installiert hat. Diese werden bei jedem Update mit erneuert.
- RED4ext lädt über `bin/x64/winmm.dll`. Hat OptiScaler diesen Namen schon, bricht die App ab, ohne etwas zu ändern (`addons_loader_taken`). Andersherum geht es: Ist RED4ext zuerst da, nimmt OptiScaler `version.dll`.

### `should_ask` / `asked`
- Gefragt wird genau einmal (`rearview_asked` in den Einstellungen) und nur, wenn der VR-Mod da ist, das Spiel einmal lief und der Rückspiegel nicht schon von Hand installiert wurde.

### `is_own` / `remove_old_scripts`
- Eine von Hand installierte Version wird übernommen: Sie zählt nicht als Original und kommt beim Entfernen nicht zurück.
- redscript übersetzt alles im Ordner. Skripte, die es in der neuen Version nicht mehr gibt, müssen deshalb weg, sonst gibt es Fehler beim Start.

### `others_need_helpers`
- Liegen noch andere Mods im Spiel, bleiben die Hilfsmods und der Registry-Eintrag beim Entfernen da. Danach gehören sie dem Nutzer.

### Entfernen zusammen mit dem VR-Mod
- `change` in `src/widgets/mod_setup.rs` entfernt zuerst den Rückspiegel. Seine Skripte rufen Funktionen vom VR-Port auf, ohne ihn meldet das Spiel einen Skript-Fehler.

## `src/logic/mods/game_files.rs`

### `main_program`
- Unreal: `…-Shipping.exe`. Unity: die EXE mit passendem `…_Data`-Ordner. Sonst die größte EXE. Daneben müssen die Zusätze liegen.
- `anti_cheat` steht bei Easy Anti-Cheat, BattlEye und EA Anti-Cheat an. VRChat zählt immer dazu.

## `src/logic/mods/jedi.rs`

### `split_gamemode` / `add_gamemode`
- `gamemoderun` muss bei JKXRL direkt vor dem Mod-Programm stehen (`… gamemoderun jkxr-jka`). Ganz vorne würde es nur vor `cmd=(…)` stehen, und das ist kein Programm, sondern eine Liste der Shell.
- `game_settings.rs` nimmt diesen Weg nur, wenn in Steam wirklich der Mod-Befehl steht (`native`). Sonst gilt der normale Schalter-Baukasten.
- Bei `native` zeigt „Sicherungen“ die Sicherungen des Mods (`snapshot.rs`), weil es keine Proton-Umgebung gibt. „Zurückspielen“ öffnet dafür das Mod-Fenster, dort läuft schon alles mit Steam beenden und wieder starten.

### `options`
- `cmd=(%command%)` legt Steams ganzen Startbefehl in eine Liste. Der letzte Eintrag ist die EXE im Ordner `GameData`, und genau diesen Ordner braucht JKXRL. Die EXE selbst wird nicht gestartet.
- Deshalb gibt es für die Jedi-Spiele kein „Optimieren“: Der Schalter-Baukasten aus `launch_options.rs` würde den Befehl auseinandernehmen.

### `remove_runtime`
- JKXRL ändert nichts im Spielordner. Es kopiert seine Dateien beim Start nach `~/.local/share/openjk` bzw. `openjo`. Nur diese werden gelöscht, Spielstände und Einstellungen daneben bleiben.

## `src/logic/mods/snapshot.rs`

### `begin` / `note_added` / `remove_mod`
- `begin` läuft vor der ersten Änderung und merkt sich alle Dateien im Spielordner samt Größe. Kopiert werden nur Programm- und Einstellungsdateien bis 100 MB.
- `note_added` läuft, sobald alles eingerichtet ist, und merkt sich die neuen Dateien. Was später dazukommt (z. B. eigene Mods), wird beim Entfernen nicht gelöscht.
- `remove_mod` gibt zurück, wie viele Spieldateien danach noch anders sind als vorher. Dann rät die App, die Dateien von Steam prüfen zu lassen.
- War der Mod schon vor der App da, gibt es keine Sicherung „Vor dem Mod“ und deshalb auch kein „Mod entfernen“.
- Nach einem Spiel-Update legt „Mod entfernen“ die Programmdateien von vor dem Update zurück. Dann hilft „Dateien prüfen“ in Steam.

### `areas` / `without_doubles`
- Ein Spiel kann mehrere Orte haben. Jeder bekommt in der Sicherung einen eigenen Unterordner: `game` (Spielordner), `saves` (Spielstände), bei Beat Saber dazu `steam/…` und `bsmanager/…`.
- BSManager hat eine eigene Proton-Umgebung in `SharedContent/compatdata`. Punkte, die dort gemacht werden, landen nicht in der Umgebung von Steam.
- BSManager verlinkt Ordner mehrerer Versionen auf einen gemeinsamen. `without_doubles` sichert so einen Ordner nur einmal.
- Replays bleiben draußen, weil sie sehr groß werden können.

### `protect`
- Läuft direkt vor dem Entpacken eines ZIP-Mods. Es sichert die Originale, die überschrieben werden, und merkt sich genau die neuen Dateien. So löscht „Mod entfernen“ keine Spielstände, die im Spielordner liegen (Portal).

## `src/logic/mods/cpp_runtime.rs`

### `ready` / `version`
- Steam legt in die Proton-Umgebung eine alte `msvcp140.dll` (14.28). Seit Visual Studio 2022 17.10 (Laufzeit 14.40) legt `std::mutex` nichts mehr beim Erzeugen an. Eine ältere DLL liest dann beim ersten `lock()` an Adresse 0 und das Spiel stürzt ab. Der Cyberpunk-Mod ist so neu gebaut.
- Die Version steht in der DLL hinter der festen Kennung `0xFEEF04BD`. Zuerst kommt dort die kleine, dann die große Zahl.

### `install`
- `--force` ist nötig, weil Microsoft die Datei unter derselben Adresse immer wieder erneuert. Die feste Prüfsumme in winetricks passt dann nicht mehr und es würde abbrechen.

### `PROTON_VERSION`
- Protontricks sucht sonst selbst in `appinfo.vdf`, welches Proton gilt. Versionen vor 1.15.1 kennen Steams neuen Ordner nicht und stürzen ab. Steht die Version in `PROTON_VERSION`, überspringen sie die Suche (`proton::tricks_name`).

## `src/logic/mods/zip_mod.rs`

### `prefer_grip` / `with_grip`
- `menu_call` in `vrport-launcher.ini`: 0 = Auto (bei allen außer Quest 3 der linke Stick), 1 = Daumenablage, 2 = Stick, 3 = Grip.
- Nur bei der ersten Installation. Die Datei gibt es da noch nicht, darum schreibt die App die Standardwerte des Mods hinein. Ohne Breite und Höhe würde der Mod die Auflösung nicht finden.
- Seit 23.12.2026 ruft das niemand mehr auf: Die App soll am Mod nichts umstellen, ein Pop-up erklärt es nur. Die Funktionen bleiben stehen, `#[allow(dead_code)]` verhindert die Warnung.

### `ZipMod` / `steps`
- Portal, Portal 2 und Left 4 Dead 2 gibt es auch als Linux-Version. Die Mods brauchen die Windows-Version, deshalb muss erst Proton gewählt sein, dann lädt Steam sie.
- `portal2.exe` liegt auch bei der Linux-Version im Ordner. Sicher ist die Windows-Version erst, wenn auch `bin/engine.dll` da ist (`has_windows`). Schaltet man auf die Linux-Version zurück, löscht Steam diese Datei wieder.
- `files` ist eine Liste von Listen: Aus jeder inneren Liste muss eine Datei da sein. Der Cyberpunk-Mod hat seine Lade-Datei umbenannt (früher `powrprof.dll`, jetzt `xinput9_1_0.dll`), beide zählen.

### `target`
- Das ZIP von Portal hat andere Ordner als das Spiel, `move` in `modding.json` übersetzt sie. `root_marker` findet den obersten Ordner im ZIP. Die anderen drei ZIPs passen so, wie sie sind.
- Pfade mit `..`, einem Laufwerk oder leeren Teilen werden übersprungen, damit nichts außerhalb des Spielordners landet.

### `relative` / `real_path`
- Windows unterscheidet Groß und Klein nicht, Linux schon. Gibt es den Ordner `Bin` schon, landet `bin/…` darin.

### `merge`
- Beim Aktualisieren bleiben eigene Werte in der Einstellungsdatei, nur neue Einträge kommen dazu.

## Updates für Mods: `src/logic/mods/mod_updates.rs`, `src/widgets/mod_updates.rs`

### `check` / `look`
- Gesucht wird einmal pro App-Start, nur für Mods, die installiert sind. `LATEST` merkt sich die neueste Version pro Mod (Schlüssel = Steam-Nummer) und pro Zusatz (Schlüssel = z. B. `optiscaler`), nur solange die App läuft.
- Ist GitHub nicht erreichbar (z. B. App startet mit dem PC, das WLAN ist noch nicht da), versucht `look` es nach 1 Minute und dann nach 10 Minuten noch einmal. Danach erst beim nächsten Start.
- Ist „Nach Updates suchen“ in den Einstellungen aus, wird nichts geladen und nichts angezeigt. Beim Einschalten sucht die App gleich.

### `available` / `of`
- Verglichen wird immer mit der Version, die gerade installiert ist. Nach dem Update verschwindet der Hinweis deshalb von selbst.
- „Update“ heißt: andere Version als die neueste, nicht unbedingt eine höhere Zahl. Zieht ein Autor eine kaputte Version zurück, bietet die App die vorige an.
- Von Hand installierte Mods haben keine gemerkte Version. Dort steht „Version unbekannt“, ein Update wird nicht angezeigt. „Neu installieren“ holt die neueste und merkt sie sich.

### `run` / `install`
- Ein Mod nach dem anderen. Läuft das Spiel noch oder geht einer schief, macht die App mit dem nächsten weiter und nennt am Ende die Fehler. „Abbrechen“ beendet die ganze Reihe.
- Vor `run` setzt `zip_mod::start` das alte „Abbrechen“ zurück, sonst würde die Reihe nach dem ersten Mod aufhören.

## `src/logic/tools/install.rs`

### `remove_any`
- Wurde ein Programm unter einem anderen Paketnamen installiert (z. B. `bs-manager-git`), fragt es pacman, wem die Datei gehört, und entfernt dieses Paket.

## `src/widgets/mod_setup.rs`

### `install_zip` / `cyberpunk-tip`
- Ob der Mod schon da ist, wird vor dem Laden geprüft. Darum kommt das Tipp-Pop-up nur nach der ersten Installation, nicht nach einem Update und nicht nach einem Fehler.
- Das Pop-up liegt in `ui/widgets/mod_setup.slint` (`CyberpunkTipPopup`), das Bild `assets/cyberpunk_launcher.png` ist ein Ausschnitt aus dem Launcher des Mods.
- `monitor_output` im Mod: 0 = Bild des Spiels (beide Augen nebeneinander), 1 = linkes, 2 = rechtes Auge, 3 bis 5 dasselbe in einem normalen Fenster. In der Brille ändert das nichts.

### `first_backup` / `act`
- Jeder Knopf, der etwas ändert, geht erst durch `first_backup`. Klappt die Sicherung nicht, passiert nichts weiter.

### `answer` / `TASK`
- Steam muss zum Schreiben zu sein. `TASK` hebt die Aufgabe auf, bis Steam wirklich weg ist; danach startet es wieder.

## `src/logic/tools/status.rs`

### `binary`
- `start_paths` in der Tool-Liste ist der Ersatzweg für Programme, die ihr Paket nicht in `/usr/bin` ablegt (z. B. `bs-manager-bin` nach `/opt/BSManager`). Er zählt nur, wenn `start_cmd` nicht gefunden wird.

## `src/logic/tools/appimage.rs`

### `tag_prefix` / `newest_tag`
- Manche Repos veröffentlichen mehrere Programme (vrc-get: `v…` für die Konsole, `gui-v…` für Alcom). `releases/latest` zeigt dort das falsche. Mit `"tag_prefix": "gui-v"` sucht die App den höchsten Tag mit diesem Anfang. Beta- und rc-Tags zählen nicht, verglichen wird nach Zahlen (1.1.10 ist neuer als 1.1.9).
- `version_of`: der Anfang und alles ab `@` fallen weg. android-tools baut dieselbe Version immer wieder neu (`37.0.3@Datum`), das soll kein Update sein.
- `same_version`: `v2.2.0.1` und `2.2.0.1` sind gleich.
- `appimage_url` ist nur noch der Ausweg für die erste Installation, wenn GitHub nicht antwortet. Bei Updates nicht, sonst käme eine alte Version zurück.


### `write_desktop_file` / `refresh_desktop_file`
- KDE findet das Taskleisten-Icon über den Fensternamen. Kaon meldet sich als `dev.lorendb.kaon`, unsere Startdatei heißt aber `yakuda-kaon.desktop`. `StartupWMClass` (Feld `wm_class` in `tools.json`) verbindet beides.
- `refresh_desktop_file` ergänzt das bei schon installierten Programmen, sobald der Reiter „Modding“ geöffnet wird.

## `src/logic/controls/profiles.rs`
- Die Tasten-Tabellen stammen aus obah (MIT-Lizenz, © galister), wie in Python. Die Buchstaben sagen, was eine Taste kann: `c` = Klick, `t` = Berührung, `v` = Wert, `f` = Kraft.
- `area` ist die Zeichenfläche, für die `point` gilt. Sie zählt nur bei Bildern ohne Eintrag in `points.json` (Rift, Hand-Tracking).

## `src/logic/controls/games.rs`

### `find` / `is_action_file`
- Breitensuche: Die Datei, die weiter oben liegt, gewinnt. Der Name allein reicht nicht, es muss auch eine Liste `actions` drinstehen. Außerhalb von Steam und in der Proton-Umgebung ist die Zahl der Ordner begrenzt.

### `game_folder`
- Bei Nicht-Steam-Spielen zeigt der Startordner manchmal auf `/usr/bin` oder den Benutzerordner (Heroic, Lutris). Dort wird nicht gesucht, sonst liefe die Suche durchs halbe System.

### `modded`
- Bei Spielen ohne eigenes VR (Cyberpunk) reicht es, dass die Mod-Dateien da sind. Der Rest der Mod-Einrichtung muss nicht fertig sein.

## `src/logic/controls/sources.rs`

### `xrizer_files`
- xrizer liest `<Name>.json` ohne Unterstriche. Ausnahme ist Vive Focus 3: Dort heißt die Datei `vivefocus3.json`. Die Python-Version schrieb `vivefocus3controller.json`, das findet die App weiter, xrizer aber nicht.

### `save`
- `.original` entsteht nur beim allerersten Mal und wird nie überschrieben, `.bak` ist immer der Stand davor. Geschrieben wird erst in `.part`, damit bei einem Absturz keine halbe Datei bleibt.

### `empty`
- „Leere Belegung“ behält Posen, Handskelett und Vibration aus dem Standard des Spiels. Ohne sie wären im Spiel die Hände weg.

### `in_use`
- Schaut in WiVRns Config, welcher Layer gerade benutzt wird. Der steht im Speichern-Menü als „empfohlen“.

### `file` (Standard des Spiels)
- Spiele für Windows schreiben den Dateinamen manchmal anders groß und klein als er wirklich ist. `real_path` findet die Datei trotzdem.

## `src/logic/controls/editor.rs`
- Die Regeln (welche Art passt zu welcher Taste, welche Aktion passt zu welchem Teil) stammen aus obah (MIT-Lizenz, © galister), wie in Python.

### `apply`
- Die geänderten Einträge kommen an die Stelle der alten. Alles andere in der Datei bleibt, wie es war, auch Felder, die die App nicht kennt.

### `params` / `set_param`
- SteamVR speichert Zahlen als Text. Steht in einer Datei doch etwas anderes, zeigt die App es mit `json:` davor, damit der Typ beim Speichern erhalten bleibt.

### `single_root`
- Gamepad und Rift haben keine linke oder rechte Seite. Der Anfang des Pfads wird deshalb aus der vorhandenen Belegung genommen.

## `src/tabs/controls_tab.rs`

### `Step` / `ask_or_run`
- Alles, was die Belegung austauschen würde (anderes Spiel, anderer Controller, Neu suchen, Beenden), läuft hier durch. Gibt es ungespeicherte Änderungen, wird der Schritt gemerkt und nach „Speichern“ oder „Verwerfen“ nachgeholt.
- Die Auswahlfelder springen dabei zurück, bis entschieden ist.

### `unsaved`
- Zählt geänderte Tasten, nicht Klicks. Wer eine Änderung wieder zurückstellt, hat nichts Ungespeichertes mehr.

## `src/widgets/binding_editor.rs`
- Das Fenster arbeitet auf einer Kopie. Erst „Übernehmen“ schreibt sie in die Belegung, erst „Speichern“ in die Datei.
- Einträge ohne Aktion fallen beim Übernehmen weg.
- Beim Tippen in ein Textfeld wird die Liste nicht neu gebaut, sonst wäre der Cursor weg.

## `src/logic/controls/drawing.rs`

### `place`
- Die Karten sind nach der Höhe ihres Punkts auf dem Bild sortiert, damit sich die Linien möglichst wenig kreuzen.
- `HEAD` und `LINE` müssen zu den Maßen von `KeyCard` in `controller_view.slint` passen.

## `src/logic/controls/xrbinder/build.rs`

### `root` / `complete`
- Es gibt zwei mögliche Ordner: den eigenen (`yakuda-connect-rust`) und den der Python-Version. Ist der eigene nicht fertig, der von Python aber schon, wird der von Python benutzt. Gelöscht wird immer nur der eigene.
- `.yakuda-patch` enthält die Nummer der Korrekturen. Ändern sich die Skripte in `assets/xrbinder/`, muss `PATCH_LEVEL` hoch, dann wird neu gebaut.

### `build_script`
- Geladen wird genau der Stand (`REVISION`), mit dem die Korrekturen getestet sind. Gibt es ihn nicht mehr, kommt der neueste.
- `fixes.pl` ist Pflicht (zwei echte Fehler in xrBinder), `log.pl` ist nur Zugabe. Klappt das Bauen mit `log.pl` nicht, wird es ohne versucht.
- xrBinder ist von mittorn und steht unter der MIT-Lizenz.

## `src/logic/controls/xrbinder/layer.rs`

### `manifest` / `enabled`
- Die Datei heißt absichtlich genauso wie bei der Python-Version. Sonst würde xrBinder zweimal in jedes Spiel geladen.
- Eingeschaltet gilt nur, wenn die Datei auf die Bibliothek zeigt, die die App gerade benutzt.

### `write_config` / `keep_foreign`
- Eine eigene `xrBinder.ini` (ohne die Zeile „managed“ oben) wird vorher als `xrBinder.ini.bak-1` kopiert.

### `start_service`
- Der Dienst ist die Verbindung zwischen App und Spiel (Port 9011). Ohne systemd wird er direkt gestartet. Ist der Port schon belegt, läuft er bereits.

### `build.rs`: `.yakuda-done`
- `.yakuda-patch` sagt, welche Korrekturen im fertigen xrBinder stecken, und bleibt beim Neubauen liegen. Ob der Neubau geklappt hat, sagt `.yakuda-done`. So bleibt das alte xrBinder benutzbar, wenn ein Neubau scheitert oder abgebrochen wird.

### `foreign.rs`
- Sucht in allen Ordnern, in denen OpenXR nach Layern schaut, nach einem zweiten xrBinder. Verschoben wird nur im Benutzerordner und nur dateiweise: das Manifest und die vier bekannten xrBinder-Dateien daneben.

### `steam_flatpak.rs`
- Steam als Flatpak sucht OpenXR-Layer und Einstellungen nur in `~/.var/app/com.valvesoftware.Steam/`. Deshalb legt die App dort eine Kopie von Bibliothek, Manifest und den `.ini`-Dateien ab.
- Kopie statt Symlink: Das Ziel des Links liegt außerhalb der Sandbox, dort zeigt er ins Leere. Der Steam-Ordner selbst ist ohne Extra-Rechte sichtbar.
- `sync` läuft beim Einrichten und bei jedem Start der App. So klappt es auch, wenn Steam erst später installiert oder xrBinder aktualisiert wurde. Die Bibliothek wird nur ersetzt, wenn sie sich geändert hat.
- `log`: Spiele im Flatpak schreiben ihr Diagnose-Log in den Steam-Ordner. Die App zeigt das neuere von beiden.
- `openxr/state.rs`, `HIDDEN`: Diese Programme benutzen OpenXR, sind aber keine Spiele (z. B. XR HOTAS).

## `src/logic/install/steam_access.rs`
- Ein Flatpak-Steam sieht WiVRn nur mit Extra-Rechten. Die Liste stammt aus der WiVRn-README (Abschnitt „Steam Flatpak“) und geht nur mit WiVRn als Flatpak.
- `override --user` braucht kein Passwort und gilt auch, wenn Steam systemweit installiert ist.
- `missing` liest die Rechte-Dateien von Flatpak selbst. Eigene, weitere Freigaben (z. B. `home`) zählen mit, ein `!` davor sperrt. Der WiVRn-Ordner wird nur dort verlangt, wo WiVRn wirklich liegt.
- `grant` legt die beiden Config-Ordner vorher an: Flatpak bindet nur ein, was beim Start von Steam schon da ist. Deshalb soll Steam auch erst starten, wenn der WiVRn-Server läuft (der Ordner mit dem Socket entsteht nach jedem PC-Start neu).

## `src/tabs/controls_tools.rs`
- Alle 2 Sekunden wird nachgesehen, ob XR HOTAS und xrBinder laufen. Ob XR HOTAS installiert ist, wird nur beim Öffnen geprüft, das dauert länger.
- `/dev/uinput` wird zum Prüfen nur kurz geöffnet, es entsteht dabei kein Gerät.
- `vr_ready`: WiVRn trägt sich erst als VR-System (`active_runtime.json`) ein, wenn die Brille verbunden ist. Vorher findet XR HOTAS keine Runtime und bricht ab. Ein laufendes `monado-service` zählt auch, das braucht keine WiVRn-Brille.

## `src/logic/controls/xrbinder/sources.rs`
- Jede Taste steht mit vollem Pfad für links und rechts drin. X und Y gibt es bei Touch nur links, A und B nur rechts. Ein falscher Pfad würde dazu führen, dass die Runtime die ganze Belegung ablehnt.
- `touch_controller_plus` (Quest 3) fehlt im Original und ist hier ergänzt.

## `src/tabs/optional_parts.rs`
- `remove_all`: erst xrBinder, dann XR HOTAS, danach `install_tab::remove_components` für WiVRn und den Rest. Ein Fehler bei den ersten beiden hält den Rest nicht auf, er steht im Log und die Zeile zeigt weiter „installiert“.

### `install_wanted`
- Zuerst xrBinder, dann XR HOTAS, nie gleichzeitig. Bricht das erste ab, startet das zweite nicht.
- Läuft nach „Fehlende Komponenten installieren“ nur, wenn die Hauptkomponenten alle da sind.
- „Alle Komponenten entfernen“ lässt die optionalen Teile stehen.

## `src/logic/controls/openxr/`
- OpenXR-Spiele haben keine Belegungsdatei. xrBinder sitzt zwischen Spiel und Runtime, kennt deshalb die Funktionen des Spiels („Aktionen“) und kann sie auf andere Tasten legen. Regeln und Vorlage kommen aus deiner Python-Version.

### `state.rs`: `load` / `save`
- Gelesen wird zuerst der eigene Ordner, sonst der von Python. Geschrieben wird nur in den eigenen.

### `state.rs`: `complete` / `legacy`
- xrizer verrät bei alten Spielen nicht, welche Taste was macht. Die Belegung steht aber fest in xrizers Quellcode, deshalb trägt die App sie selbst ein.
- Wanderer meldet beim Griff nur `squeeze` ohne `/value`. Das wird ergänzt, sonst fehlt die Taste in der Ansicht.

### `state.rs`: `learn`
- Kommt eine leere Antwort, bleiben die schon bekannten Tasten stehen.

### `rules.rs`: `unassign`
- War die Funktion hierher verschoben, geht sie auf ihren Standard zurück. Lag sie schon immer hier, wird sie abgeschaltet (`yc_off_…`, eine Quelle ohne Taste).

### `config.rs`: `render`
- `serverPort`, `ipcMode` und `startupProfile` müssen vor dem ersten `[Abschnitt]` stehen, sonst liest xrBinder sie nicht. Ein leerer Abschnitt `[bindings]` lässt das Spiel abstürzen, deshalb die Platzhalter-Zeile.
- `aktion.any`: Unreal legt Aktionen mit Hand an, fragt sie aber ohne Hand ab. Dieses Fach braucht eine eigene Zeile. Folge: Liegt eine Funktion links und rechts verschieden, zählt bei so einem Spiel nur die erste verschobene Taste.
- `max` und `min` sind in xrBinder vertauscht, deshalb rechnet „Kippen“ nur mit `step`, `sqrt`, `+` und `*`.

### `config.rs`: `save`
- xrBinder sucht beim Neuladen nach einem Namen mit höchstens 12 Zeichen. Bei längeren Namen werden beide Dateien geschrieben.

### `packets.rs`
- Die festen Zahlen sind die Stellen in den C-Strukturen aus xrBinders `layer_events.h`. Ändert sich xrBinder, müssen sie mit.

### `packets.rs`: `reload_is_safe`
- Nimmt man eine Umbelegung im laufenden Spiel weg, stürzt das Spiel ab (Fehler in xrBinder). Die App fragt deshalb vorher, was gerade umgelegt ist, und lädt nur neu, wenn davon nichts wegfällt. Bei „Kippen“ gilt immer der nächste Spielstart.

### `ipc.rs`: `learn`
- Gleich nach dem Start kennt das Spiel seine Tasten oft noch nicht. Die App fragt deshalb alle 8 Sekunden nach, höchstens 12-mal, bis Tasten kommen.

### `link.rs`: `attach`
- Reihenfolge: laufendes Spiel (Steam-Nummer aus der Umgebung), gemerkt, bekannter Mod, gleicher Name, passende `.exe` im Spielordner. Was zu keinem Spiel passt (z. B. WayVR), bekommt einen eigenen Eintrag.
- Hat ein Spiel eine Action-Datei (VRChat), gilt die, und der OpenXR-Eintrag wird nicht extra gezeigt.

### `link.rs`: `state_of` / `add_sticks`
- Auch OpenVR-Spiele laufen mit xrizer über OpenXR, xrBinder kennt sie also. Manche verraten dort aber nicht, was auf den Sticks liegt (VRChat). Dann schaut die App in die geladene Belegung: xrizer nimmt für seine Aktionen dieselben Namen.
- Die Vorlage gibt es bei OpenVR-Spielen deshalb nicht. Sie würde alle Tasten umlegen, nur um eine Deadzone zu setzen.

### `rules.rs`: `deadzone` / `set_deadzone`
- Eine Deadzone gilt für alle Richtungen auf einem Stick, auch wenn das Spiel ihn als zwei Achsen meldet (Wanderer). Gemessen wird immer der Abstand zur Mitte aus beiden Achsen, sonst fühlt sich schräg anders an als gerade.
- Unter 5 % ist sie aus, mehr als 50 % geht nicht.
- Gilt eine Funktion für beide Sticks zugleich und hat keine eigene Hand, bleibt sie unberührt, sonst ginge der andere Stick verloren.

## `src/widgets/deadzone.rs`
- OpenXR-Spiele: „Übernehmen“ zählt als ungespeicherte Änderung wie bei einer Taste. OpenVR-Spiele: Es wird sofort gespeichert, weil dort „Speichern“ eine andere Datei schreibt.

### `lighthouse_on`
- „Ja, einschalten“ schreibt `use-steamvr-lh` sofort, das Dashboard zeigt es gleich an. Die Deadzone selbst wird erst mit „Übernehmen“ gespeichert und startet bei 0.15.
- Ausschalten setzt nur die Deadzone auf 0. Das Tracking bleibt an, damit Tracker nicht plötzlich fehlen.

## `src/logic/controls/turning/`
- `turn.rs`, `math.rs`, `monado.rs` und `worker.rs` stammen aus vrturner von Patola (https://github.com/Patola/vrturner, Stand bf34da4, GPL-3.0-or-later), übernommen und gekürzt am 23.12.2026. Die SPDX-Zeile oben in diesen Dateien muss stehen bleiben.
- Gedreht wird nicht das Spiel, sondern der Ursprung des Trackings, immer um den Kopf. Für jedes Spiel sieht das aus, als würdest du dich wirklich drehen.

### `worker.rs`: zweiter Prozess
- Die App startet sich selbst noch einmal mit `--turning-worker`. So kann ein Absturz in OpenXR oder libmonado die App nicht mitreißen.
- Eingaben kommen Zeile für Zeile über stdin. Endet stdin, nimmt der Prozess die Drehung zurück und beendet sich. Das klappt auch, wenn die App abstürzt oder abgeschossen wird.
- Läuft 5 Sekunden kein Spiel oder ist das Drehen dafür aus, wird die Drehung ebenfalls zurückgenommen.

### `manager.rs`
- Der zweite Prozess läuft nur, wenn das Drehen bei mindestens einem Spiel an ist und WiVRn oder Monado läuft.
- `XR_APILAYER_NOVENDOR_xr_binder_DISABLE=1`: Sonst würde xrBinder den Prozess für ein Spiel halten. `OXR_RECENTER_STAGE` wird entfernt, sonst liegt der Drehpunkt nach einem Recenter neben dem Kopf.
- `process_group(0)`: Strg+C im Terminal soll nur die App treffen, damit der zweite Prozess noch aufräumen kann.
- Fehler wie „keine Brille verbunden“ sind normal und werden nicht gezeigt, nur solche, an denen Warten nichts ändert (`HARD`).

### `mod.rs`: `find`
- OpenXR nennt nur den Programmnamen. Zuerst zählt die gemerkte Zuordnung aus `openxr_links.json`, dann Name und Spielordner. Deshalb werden beide mitgespeichert.

## `src/logic/controls/layout.rs`

### `load` / `from_python`
- Gibt es noch keine eigene Datei, werden Reihenfolge und zugeklappte Karten aus der Python-Version gelesen. Die Position des Controllers nicht, weil dort andere Maße gelten.
- Die Anordnung gilt pro Controller, nicht pro Spiel, wie in Python. Wer sie pro Spiel will, nimmt ein Profil.

### `picture` / `set_picture`
- Der Dateiname enthält die Uhrzeit. Slint merkt sich Bilder nach Pfad, mit demselben Namen käme sonst weiter das alte Bild.
- Gibt es nur ein Bild für eine Seite, wird es für die andere gespiegelt, die Punkte auch.

### `outer`
- Merkt sich pro Karte nur die Höhe in der äußeren Spalte. Die Reihenfolge der inneren Karten bleibt davon unberührt, deshalb landet eine Karte im schmalen Fenster wieder an ihrer alten Stelle.

### `drop_place`
- Entscheidend ist die Mitte der gezogenen Karte, nicht der Mauszeiger.

## `src/logic/controls/drawing.rs`

### `place_outer`
- Überlappen sich zwei äußere Karten, rutscht die untere direkt darunter.
- `lane` ist die Höhe, auf der die Linie an der inneren Spalte vorbeiläuft: die nächste freie Lücke zwischen zwei Karten. Jede Lücke wird nur einmal vergeben, damit sich Linien nicht verdecken. Unterhalb der inneren Karten läuft sie einfach geradeaus.

## `src/logic/controls/setups.rs`
- „Setup“ heißt im Code, was in der App „Profil“ heißt, weil `profiles.rs` schon die Controller-Profile sind.

### `fits`
- Eine Belegung passt nur zu einem Spiel und einem Controller. Andere Profile werden deshalb gar nicht erst angezeigt. Bei OpenXR-Spielen zählt nur das Spiel.

## `src/logic/controls/extras.rs`
- Welche Aktion wohin passt, kommt aus obah (MIT-Lizenz, © galister). Vibration ist die einzige Aktion mit `/out/` statt `/in/`.
- Die System-Taste gehört SteamVR und taucht bei Kombinationen nicht auf.

## `src/tabs/controls_layout.rs`

### `recolor` / `tinted`
- Färbt die mitgelieferten Bilder um, wenn das Design oder eine einzelne Farbe geändert wurde. Läuft nach jeder Änderung im Reiter „Design“ und beim Anzeigen des Controllers.
- `TINTED` merkt sich Controller und Farben. Sind beide gleich geblieben, wird nichts neu gerechnet.
- Im unveränderten Standard-Design kommt das Originalbild. Eigene Bilder werden nie umgefärbt.
- Rust holt das Originalbild über `ControlsLogic.picture`. So steckt jedes Bild nur einmal im Programm.

## `ui/widgets/controller_view.slint`

### `drag`
- Beim Ziehen bleibt die echte Karte stehen (blass) und eine Kopie folgt der Maus. Würde sich die Karte selbst bewegen, wandern die Mauskoordinaten mit und sie zittert.
- Erst ab 6 Pixeln zählt es als Ziehen, sonst wäre jeder Klick ein kleines Verschieben.

### `outer-x` / `own-x`
- `own-x` ist die Spalte, in der die gezogene Karte liegt, `outer-x` die äußere. Abgelegt wird in der Spalte, die näher ist.
- Platz für die äußere Spalte wird erst gemacht, wenn dort eine Karte liegt. Beim Ziehen würde sonst alles unter der Maus wegspringen.

## `src/tabs/openxr_controls.rs`

### `on_news`
- Kommt vom Hintergrund, sobald ein Spiel startet, endet oder seine Tasten verrät. Eigene, noch nicht gespeicherte Änderungen bleiben dabei stehen.

## `ui/tabs/controls.slint`

### `fits`
- Passen die Reiter eines Spiels nicht nebeneinander, kommt stattdessen eine Auswahlliste. Die Reihe bleibt unsichtbar da, damit ihre Breite weiter messbar ist.

## `src/logic/performance/firewall.rs`

### `script`
- Die Befehle sind Zeichen für Zeichen dieselben wie in Python (`core/firewall.py`). Der Regelname muss „wivrn“ bleiben: WiVRn schaut nach, ob `/etc/ufw/applications.d/wivrn` da ist. Ein einfaches `ufw allow 9757` reicht deshalb nicht.
- `\\n` im Rust-Text ist Absicht. In der Datei landet es erst durch `printf` als Zeilenumbruch.
- `ports=9757` ohne `/tcp` heißt bei ufw: TCP und UDP.

### `ufw_done`
- Ein offener Port allein reicht nicht. Das Profil muss `[WiVRn]` heißen und Port 9757 enthalten.
- Ob die Regel auch aktiv ist, steht in `/etc/ufw/user.rules`. Die Datei darf meist nur root lesen. Dann zählt das Profil, außer das Einrichten ist zuletzt fehlgeschlagen (`performance_ufw_failed` in `settings.json`).

### `zone_allows`
- Kennt firewalld den Dienst „wivrn“, muss genau der eingetragen sein. Nur ohne diesen Dienst zählt der offene Port, weil `script` dann auch nur den Port freigeben kann.

### `firewalld_done`
- `firewall-cmd` kann nach dem Passwort fragen, nur um den Zustand zu lesen. Darum wird die Datei der Zone gelesen. Darf die App sie nicht lesen, zählt der Merker `performance_firewalld_done` in `settings.json`, der nach dem Einrichten gesetzt wird. Python hat ihn nicht und bietet die Firewall dann jedes Mal neu an.

## `src/logic/performance/root.rs`

### `runner` / `judge`
- Alle Root-Schritte laufen in einem `pkexec`, damit das Passwort nur einmal gefragt wird. Jeder Schritt hat seine eigene `sh -c`, ein Fehler stoppt die anderen nicht.
- Die Skripte kommen als `$1`, `$2` … hinein, so muss nichts doppelt in Anführungszeichen.
- Vor jedem Schritt steht `YK:<Name>` auf stderr, danach `YK:<Name>:<Code>` auf stdout. So lässt sich die Fehlermeldung dem richtigen Schritt zuordnen.
- Code 126 ohne eine einzige Marke heißt: Passwortfenster geschlossen.

## `src/logic/performance/openxr.rs`

### `is_wivrn` / `write_runtime`
- Solange eine Brille verbunden ist, ist `active_runtime.json` eine Verknüpfung auf WiVRns eigene Datei. Das ist kein Fehler. Vor dem Schreiben wird eine Verknüpfung entfernt, sonst würde die App WiVRns Datei überschreiben.
- Während einer Sitzung wird nichts geändert. WiVRn stellt beim Trennen seine Sicherung wieder her, die Änderung wäre weg.

### `Plan::root_script`
- Prüft vorher, ob die Datei beschreibbar ist. Wenn nicht, kommt sie mit in den einen `pkexec`. Sonst schreibt die App selbst, aber erst nach den Root-Schritten: Wer das Passwortfenster schließt, bei dem ändert sich nichts.

### `usable`
- Steht im Manifest nur ein Dateiname ohne Ordner, sucht das System die Bibliothek selbst. Das gilt hier als in Ordnung. Python hält so etwas für kaputt.

## `src/logic/performance/priority.rs`

### `realtime`
- Ob Echtzeit erlaubt ist, steht in `/proc/self/limits`. Neue Gruppen wirken erst nach dem Neu-Anmelden, darum der Zustand `Relogin`.
- Ohne Echtzeit-Rechte wird die VR-Priorität nicht gesetzt, sonst kann WiVRn beim Spielstart beendet werden.
- Auf CachyOS ist Echtzeit meist schon erlaubt, dann wird nur `setcap` ausgeführt. Auf normalem Arch installiert `realtime_script` erst `realtime-privileges`, und `libcap` gleich mit, falls `setcap` oder `getcap` fehlt.
- Fedora hat dafür das Paket `realtime-setup`. Debian und Gentoo haben kein passendes Paket, darum legt `own_limits` die Gruppe und eine eigene Datei an. 98 statt 99, weil 99 mit wichtigen Kernel-Prozessen kollidieren kann (so macht es auch Arch).
- `Ignored`: Die laufende App hat die Gruppe schon (`Groups:` in `/proc/self/status`), darf aber trotzdem keine Echtzeit. Dann hat die Anmeldung die Datei nicht beachtet, und noch einmal anmelden hilft nicht.
- In der Gruppe zu sein reicht nicht. Es muss auch eine Datei geben, die ihr Echtzeit erlaubt (`limits_exist`), sonst bleibt der Schritt „offen“.
- SteamOS und Systeme mit festem `/usr` (Bazzite, Silverblue, erkannt an `/run/ostree-booted`) bleiben außen vor: `setcap` kann dort nichts ändern.
- Ein WiVRn-Update ersetzt die Datei `wivrn-server`, dabei geht `CAP_SYS_NICE` verloren. Der Schritt steht dann wieder auf „offen“.

## `ui/widgets/performance.slint`

### `PerformanceCard` / `init`
- `init` läuft jedes Mal, wenn der Reiter „VR & OpenXR“ aufgeht, und prüft alles neu.

## `src/logic/performance/runtime.rs`

### `set_steamvr` / `set_wivrn`
- In die `active_runtime.json` gehört der Pfad der Bibliothek (`steamxr_linux64.so`), nie der einer weiteren `.json`. Sonst startet Steam nicht mehr.
- SteamVR bringt sein eigenes OpenVR mit. Darum wird `openvr-compat-path` in WiVRns Config auf `null` gesetzt und der alte Wert in `settings.json` gemerkt (`openvr_compat_before_steamvr`).
- `forget_steamvr` stellt ihn nur zurück, wenn dort noch „Deaktiviert“ steht. Hast du ihn inzwischen selbst geändert, bleibt deine Einstellung.

### `steamvr_chosen`
- SteamVR trägt sich manchmal selbst als Runtime ein. Nur wenn du es in der App gewählt hast (`openxr_runtime_choice`), lässt „Alles einrichten“ es in Ruhe.

## `src/logic/tools/wayvr_design.rs`

### `install` / `replace`
- Erst laden, dann sichern, dann austauschen. Klappt der Download nicht, bleibt alles wie es war.
- Das neue Design wird neben dem alten Ordner fertig kopiert (`wayvr.part`) und dann umbenannt, damit nie ein halber Ordner übrig bleibt.

## `src/logic/audio/devices.rs`

### `device` / `group`
- `pactl list` statt der Kurzliste, weil nur dort die lesbaren Namen stehen. `LC_ALL=C` sorgt dafür, dass die Wörter davor immer Englisch sind.
- Ein „Monitor“ ist kein Mikrofon: Er hört mit, was ein Ausgang gerade abspielt. Er steht darum ganz unten in der Liste.

## `src/logic/audio/auto.rs`

### `Worker::step` / `settle`
- WiVRn legt `wivrn.sink` und `wivrn.source` erst an, wenn die Brille verbunden ist, und das dauert ein paar Sekunden. Darum wird 16 Sekunden lang alle 2 Sekunden geprüft und gesetzt. Danach fasst die App nichts mehr an, bis du die Auswahl änderst oder neu verbindest.
- Fehlt das gewählte Gerät am Ende dieser Zeit, bleibt alles wie es ist und der gelbe Hinweis erscheint.
- Erst nach 10 Sekunden ohne Verbindung gilt die Brille als getrennt. Kurze Aussetzer im WLAN schalten also nicht hin und her. Stoppt der Server, geht es sofort zurück.

### `chosen_or_headset`
- Hat noch niemand etwas gewählt, gilt die Brille. „Nicht ändern“ wird als leerer Text gespeichert und bleibt deshalb erhalten.

### `remember` / `watch` / `after_vr`
- Solange der Server auf die Brille wartet, merkt sich `remember` alle 10 Sekunden, was am PC eingestellt ist. Dorthin geht es später zurück.
- `watch` merkt sich, ob der Ton durch VR umgestellt ist. Hast du währenddessen selbst etwas anderes gewählt, bleibt deine Wahl auch nach dem Trennen.
- Verschwindet `wivrn.sink`, nimmt PipeWire irgendein anderes Gerät. `after_vr` stellt dann trotzdem das gemerkte ein.
- Ist das gemerkte Gerät nicht mehr da, nimmt `after_vr` das erste echte PC-Gerät.

### `returned`
- Durch das Zurückstellen gilt das PC-Gerät als feste Wahl, WiVRn würde beim nächsten Verbinden nicht mehr von selbst übernehmen. Bei „Nicht ändern“ stellt die App darum wieder auf die Brille, aber nur, wenn sie es vorher selbst weggestellt hat.

### `spawn` / `release`
- Der Zustand steht in `~/.cache/yakuda-connect-rust/audio.json`. Wurde die App in VR beendet, räumt `spawn` beim nächsten Start auf.
- `release` läuft beim Beenden der App, aber nur, wenn der Server aus ist. Läuft er weiter, bleibt der Ton auf der Brille.

## `src/widgets/audio.rs`

### `set_mic` / `reset_mic`
- Das Mikrofon von vorher wird nur beim ersten Setzen gemerkt (`audio_mic_original`). Setzt du mehrmals hintereinander, führt „Zurücksetzen“ zum allerersten zurück.

## `src/logic/tools/mirror.rs`

### `source`
- Ob ViewShot installiert ist, wird höchstens alle 15 Sekunden neu geprüft, weil die Prüfung `pacman` aufruft. Installierst du es im Tools-Tab, zählt das sofort.

### `install_ways` / `ways`
- Bietet nur zwei Wege an: AUR und AppImage. Das Skript und alles andere gibt es weiter im Tools-Tab. Sind paru und yay da, gewinnt paru. Der erste Weg ist der empfohlene.
- `index` ist der Platz in `install::methods`, weil `tools_tab::install_for` ihn so erwartet.

### `pids` / `is_mirror`
- Das Mirror-Fenster ist ein eigener Prozess mit `--mirror` im Befehl. Darum erkennt der Knopf auch ein Fenster, das du in ViewShot oder im Terminal geöffnet hast, und die normale ViewShot-App wird nie beendet.

### `too_old`
- `--mirror` gibt es erst ab 1.2.9. Ältere Versionen würden stattdessen die normale App öffnen. Ist die Version unbekannt (Skript, eigenes AppImage), wird einfach gestartet.

### `layer`
- Das Bild kommt vom VR-Layer von ViewShot, nicht aus dem Programm selbst. Ohne Layer bliebe das Fenster leer. Das AUR-Paket legt ihn nur bereit, eingerichtet wird er erst in ViewShot (pro Nutzer, in `~/.local`).
- Geprüft wird: Gibt es die `linuxvr_viewshot.json`, gibt es die Bibliothek, die darin steht, und steht in der Datei `VERSION` mindestens 1.2.9? Ein älterer Layer kennt den Mirror nicht.
- Ein laufendes Spiel hat den Layer schon geladen. Darum steht im Fenster, dass es neu gestartet werden muss.

## `src/widgets/mirror.rs`

### `choose_way` / `install` / `installed`
- `page` im Fenster: 0 = was fehlt noch, 1 = Weg wählen, 2 = Installation läuft. Schließt du das Fenster bei 2, läuft alles weiter, beim Öffnen siehst du wieder den Fortschritt.
- Das Terminal meldet nicht, ob paru geklappt hat. Darum wird danach nachgesehen, ob ViewShot wirklich da ist.
- Den Balken füllt `percent` aus dem Fortschrittstext. Ohne Prozentzahl läuft er hin und her.

### `show`
- „Knopf ausblenden“ (`mirror_hidden`) gilt nur, solange ViewShot nicht installiert ist. Danach kommt der Knopf von selbst wieder.

### `refresh`
- Läuft mit der Prüfung vom Dashboard alle 4 Sekunden. Schließt du das Fenster selbst, springt der Knopf dadurch zurück.

## `ui/theme.slint`

- Alle Farben der App stehen hier. Die Werte in der Datei sind das Standard-Design, Rust überschreibt sie beim Start (`widgets/design.rs`, `apply`). Ein Test prüft, dass beide Seiten dieselben Farben kennen.
- Grün `#a3be8c`, Gelb `#ebcb8b` und ihre dunklen Töne bleiben absichtlich fest in den Dateien: Sie bedeuten „läuft“ und „Achtung“.
- `card` und `popup` haben dieselbe Farbe, aber nur `card` wird durchsichtig. Popups müssen lesbar bleiben.
- `roundness` ist ein Faktor: `border-radius: 6px * Theme.roundness`. Kreise (Radio, ⓘ) haben ihn nicht, sonst wären sie bei eckigen Designs Quadrate.

## `src/logic/design/palette.rs`

### `build`
- Ein Design hat nur neun Farben (`Role`). Jede Abstufung (`Token`) behält den Helligkeitsabstand, den sie im Standard-Design zu ihrer Grundfarbe hat, wie in Python.
- Ist eine Grundfarbe unverändert, kommt genau der Standardwert heraus. So sieht das Standard-Design aus wie vorher.

- `Bound` ist die Farbe der belegten Aktionen im Controls-Tab. Im Standard-Design ist sie grün wie bisher. Sobald Akzent, Karten oder Text geändert sind, wird sie aus Text und Akzent gemischt. Das Gelb für „geändert“ bleibt.

## `src/logic/design/tint.rs`

### `ramp`
- Ordnet jeder Helligkeit von 0 bis 255 eine Farbe zu. Die mitgelieferten Controller-Bilder bestehen nur aus wenigen Helligkeiten: Gehäuse um 40, Tasten um 50, Umrisse um 94, weiße Linien (Index) um 235. Daraus werden die Farben für Flächen, Rahmen und Akzent.
- Die Umrisse sind nur zu zwei Dritteln Akzentfarbe. So stechen die belegten Punkte und Linien weiter heraus.
- Neue Controller-Bilder sollten ungefähr dieselben Helligkeiten benutzen. Keine Logos von Herstellern auf die Bilder, die System-Taste ist absichtlich leer.

## `src/logic/design/state.rs`

### `set_theme`
- Ein neues Design setzt eigene Farben und die Deckkraft zurück, sonst würden sie es überdecken. Hat es ein eigenes Bild, ersetzt es dein Hintergrundbild. Bei den schlichten bleibt dein Bild.

## `src/widgets/slint_extras.rs`

### `set_accent` / `keep_accent`
- Knöpfe, Haken und Regler von Slint nehmen ihre Farbe vom Desktop. Von außen lässt sich das nur über `private_unstable_api` ändern. Das kann sich mit einem Slint-Update ändern, dann nur diese Datei anpassen.
- Der Desktop meldet seine Farbe erst kurz nach dem Start. Darum wird nach 0,5, 2 und 6 Sekunden noch einmal nachgesetzt. Beim Standard-Design bleibt die Farbe vom Desktop.

### `copy`
- Slint hat keine öffentliche Funktion für die Zwischenablage. Der Weg ist derselbe, den Textfelder bei Strg+C nehmen.

## `src/logic/system/log.rs`

- Ab 1 MB wird die Datei weitergeschoben (`app.log.1` bis `.3`). Abstürze landen über den Panic-Hook ebenfalls darin.
- Die Uhrzeit wird selbst berechnet, `date` läuft nur einmal beim Start für die Zeitzone.

## `src/logic/system/diagnose.rs`

### `hide`
- Der Benutzername wird nur als ganzes Wort ersetzt und nie innerhalb von „yakuda-connect“. Sonst wäre der Bericht bei dir selbst unlesbar.

## `src/logic/system/release_notes.rs`

- Beide Dateien werden beim Bauen eingebaut (`include_str!`), die App braucht dafür kein Internet. Zu jeder Version gehört ein Eintrag in beiden, das prüft ein Test.

## `src/widgets/tour.rs`

- Der goldene Rahmen hängt an der Karte: `tour: "server"` in Slint und `target` in `STEPS` müssen gleich heißen. `"page"` umrahmt den ganzen Tab.
- Sind die Komponenten noch nicht installiert, bleibt die Tour bei den gesperrten Tabs im Installations-Tab und sagt warum.

## `src/logic/dashboard/known_errors.rs`

### `find` / `matched`
- Sucht im Server-Log nach den Texten aus `known_errors.json`. `{found}` im Suchtext merkt sich, was dort steht (z. B. den Namen der Bibliothek), und setzt es in die Erklärung ein.
- Zeilen mit WARN, INFO oder DEBUG zählen nicht. WiVRn probiert dort nur Encoder durch.
- `running: true` heißt: Der Server läuft trotz des Fehlers weiter. Encoder-Fehler kommen erst, wenn sich die Brille verbindet. Darum wird das Log dafür auch während des Betriebs geprüft.

## `src/logic/dashboard/repair.rs`

### `plan` / `rebuild_command`
- Ein AUR-Paket wird neu gebaut (`--rebuild`). Kommt WiVRn aus einem normalen Paketarchiv, hilft neu bauen nicht, dann wird das System aktualisiert.
- `lib32-wivrn-server` ist absichtlich nicht dabei: Der Server braucht es nicht, und es würde den Bau verlängern.
- Gibt `plan` nichts zurück, zeigt die App nur die Erklärung und „Log öffnen“. Das ist z. B. so, wenn der Encoder schon auf „Automatisch“ steht.

### `run`
- Das Terminal meldet nicht, ob der Bau geklappt hat. Darum prüft `ldd` danach, ob noch eine Bibliothek fehlt.
- Ein Programm auf dem Port bekommt nur `TERM`, nie `KILL`, damit es noch speichern kann.

## `src/widgets/server_fix.rs`

### `clear` / `forget`
- `clear` räumt den Fehler weg und läuft bei jedem Serverstart. `forget` entfernt zusätzlich „Behoben: …“ und läuft nur, wenn du selbst auf Start oder Stopp drückst. Sonst wäre die Meldung sofort wieder weg.

## `src/logic/profiles/snapshot.rs`

### `take` / `apply`
- Ein Profil ist eine einzige JSON-Datei. Darin stecken `settings.json` ohne `GLOBAL_KEYS`, die Dateien aus `FILES`, die OpenXR-Belegungen und eigene Bilder.
- Fehlt eine Datei im Profil, wird sie beim Laden gelöscht. Sie gab es beim Speichern auch nicht.
- Lässt sich eine Datei nicht lesen, bricht `take` ab. Sonst würde das Profil sie als „fehlt“ speichern und das nächste Laden sie löschen.
- `GLOBAL_KEYS` hängen am PC und nicht am Geschmack, z. B. Sprache, Renderer, Installationsstand oder die gewählte OpenXR-Runtime.

### `autostart` / `complete`
- Die Regeln „VR + Programm“ kommen nur mit, wenn der Haken an ist. Hat das Profil keine Regeln, bleiben die jetzigen stehen.
- `complete` steht nur im Profil „Vor dem Zurücksetzen“. Es bringt die Regeln immer mit, auch ohne Haken, weil sie nach dem Zurücksetzen sonst weg wären.

## `src/logic/profiles/openxr.rs`

### `apply` / `merged`
- Nur die Belegungen kommen aus dem Profil. Was die App über das Spiel gelernt hat (Aktionen, Tasten), bleibt vom jetzigen Stand, weil es neuer sein kann.
- Ist ein Spiel nicht im Profil, werden seine Belegungen geleert. Die Datei für xrBinder wird mitgeschrieben, sonst würde das Spiel die alten Tasten behalten.

## `src/logic/profiles/pictures.rs`

### `apply` / `is_plain`
- Bilder im Ordner `controls/` gelten schon, weil sie da sind. Darum löscht `apply` dort alle Controller-Bilder, die nicht im Profil sind. Cover, Icons und fremde Dateien bleiben liegen.
- Dateinamen mit `/` oder Punkt am Anfang werden abgelehnt. Ein importiertes Profil könnte sonst in fremde Ordner schreiben.

### `is_used` / `drop_unused` / `is_own`
- Ins Profil kommen nur Icons aus dem Autostart, Cover eigener Spiele und Controller-Bilder. Liegt sonst etwas in den Ordnern, z. B. ein privates Foto, bleibt es draußen.
- `drop_unused` läuft bei jedem Lesen eines Profils. So werden auch alte Profile sauber, bevor man sie exportiert oder kopiert.
- Beim Zurücksetzen löscht `remove_own` nur Dateien mit den Namen, die die App vergibt (`custom-…`, `own-…`, Controller-Bilder).

## `src/logic/profiles/pending.rs`

### `request` / `run`
- Die laufende App schreibt nur einen Auftrag (`profiles/.pending`) und startet neu. Erst die neue App führt ihn aus, bevor sie Einstellungen liest. So kann die alte App beim Beenden nichts überschreiben.
- Der Auftrag wird vor dem Ausführen gelöscht. Geht etwas schief, hängt die App nicht in einer Schleife.

## `src/logic/profiles/reset.rs`

### `clear`
- `controls_layout.json` und `controls_profiles.json` werden leer angelegt statt gelöscht. Fehlen sie, holt die App die Anordnung aus der Python-Version zurück.
- `KEPT` bleibt, weil sich am System nichts ändert, z. B. das Mikrofon von vorher oder „SteamVR ist gewählt“.

## `src/logic/system/restart.rs`

### `run_if_asked` / `program`
- `exec` ersetzt das laufende Programm. Es läuft nie eine zweite App nebenher.
- Bei einer AppImage zeigt der eigene Pfad in einen Ordner, der beim Beenden verschwindet. Darum wird `APPIMAGE` genommen.
- Wurde die App währenddessen aktualisiert, hängt Linux „ (deleted)“ an den Pfad. `without_mark` entfernt das.

## `src/widgets/profiles.rs`

### `show_outcome`
- Zeigt nach dem Neustart, ob es geklappt hat. Bei einem Fehler öffnet die App gleich die Einstellungen.

## `src/widgets/tray.rs`: `run`
- Nach einem Profilwechsel oder Zurücksetzen kommt das Fenster immer, auch wenn „Minimiert im Tray starten“ an ist. Sonst sähe es aus, als wäre die App abgestürzt.

## `src/logic/autostart/icon_size.rs`

### `shrink`
- Verkleinert nur Bilder über 256 px und speichert sie als PNG. SVG und kleine Bilder bleiben, wie sie sind. Wäre das neue Bild größer als das alte, bleibt auch das alte.
- Icons stecken im Profil. Ein Foto als Icon hat es vorher auf etwa 1 MB gebracht.

## `ui/widgets/card.slint`

### `badge` / `note` / `tip`
- Stehen rechts im Titel und sind auch bei zugeklappter Karte zu sehen: grünes Schild, grauer Text und ⓘ.

## `src/logic/profiles/snapshot.rs`: `settings_open_`
- Ob eine Karte in den Einstellungen offen ist, gehört nicht zum Profil. Sonst würde sie beim Wechseln auf- oder zugehen.

## `src/logic/install/ppa.rs`

### `check` / `judge`
- Lädt die Paketliste des PPA für die Ubuntu-Basis und sucht darin `wivrn-dashboard`. Nur nach dem Ordner zu schauen reicht nicht, er kann leer sein.
- 404 oder kein Paket heißt „nein“. Kein Internet oder ein anderer Fehler heißt „unbekannt“, dann bleibt Flatpak und ⟳ prüft noch einmal.
- Unter Mint zählt `UBUNTU_CODENAME`, nicht der Mint-Name. Debian und LMDE haben keinen, dort gibt es das PPA nicht.

### `ask_with_apt`
- Ein frisches Ubuntu hat oft kein `curl`. Dann lädt `apt-helper` die Liste, das ist auf jedem apt-System da. Bei der Installation kommt `curl` mit (`with_curl`), weil xrizer und OpenComposite es brauchen.

## `src/logic/tools/cargo.rs`

### `build_script`
- `rustup` aus den Paketquellen bringt `cargo` mit, aber noch kein Rust. Jeder Aufruf endet dann mit „no default is configured“. Darum kommt zuerst `rustup default stable`, erst danach das offizielle Skript.
- `MIN_RUST` ist 1.88, weil obah (über ratatui) das verlangt.

## `src/logic/install/opencomposite_gitlab.rs`
- Das Projekt hat keine Releases, der Link führt zum neuesten fertigen Linux-Build (`ubuntu-build`). Als Version dient das Datum des letzten Commits.
- Entpacken und Austauschen macht `xrizer_github::put_in_place`, damit es den Code nur einmal gibt.

## `src/tabs/install_tab.rs`

### `check_or_show` / `choose_apt`
- Geprüft wird nur auf Debian, Ubuntu und Mint und nur, solange WiVRn noch fehlt.
- `choose_apt` stellt genau einmal auf „apt“ (`APT_CHOSEN`). Wählt man danach selbst Flatpak, bleibt das. Liegt `wivrn-server` schon als Paket vor, wird auch ohne Prüfung „apt“ gewählt, sonst wäre die App nach einem Neustart gesperrt.

### `use_opencomposite_first`
- OpenComposite wird nur eingetragen, wenn noch nichts eingestellt ist und VR hier noch nie lief. Sonst kommt wie bisher die Frage zum xrizer-Ordner.
- `xrizer_vr_starts` zählt die VR-Starts: einmal pro Serverlauf, und nur wenn eine Brille verbunden war (`COUNTED`). Erst ab drei fragt die App nach xrizer, damit ein versehentlicher Start nicht zählt wie echtes Benutzen. Das alte `first` in `xrizer_question` gilt wie leer.
- Ist gar nichts eingestellt (`path` leer), fragt die App ohne zu warten, weil SteamVR-Spiele sonst nicht in VR starten.

## `src/logic/first_run/progress.rs`

### `Progress`
- Steht als `first_run` in `settings.json`: `0:wayvr` heißt noch nie geschlossen, zuletzt bei WayVR. Nach dem zweiten ✕ oder am Ende steht dort `done`.
- Nur ✕ zählt als Schließen. Wird die App mittendrin beendet, geht es an derselben Stelle weiter.

## `src/logic/first_run/python.rs`

### `offer`
- Angeboten wird nur, was in der Rust-Version noch fehlt oder anders ist. Darum kann man die Einrichtung wiederholen, ohne Programme doppelt zu bekommen.
- Programme vergleicht `tool_match::same_program`: `wayvr` und `/usr/bin/wayvr` sind dasselbe. Steht ein Programm in der Tool-Liste, zählt nur das Tool. Sonst müssen auch die Argumente gleich sein, damit zwei Java-Programme nicht verwechselt werden.
- Design und Schalter sind nur angehakt, wenn du hier noch nichts daran geändert hast.
- War der Hauptschalter der Autostart-Profile in Python aus, kommen die Regeln ausgeschaltet an.

### `with_own_icon`
- Eigene Icons werden in den Ordner der Rust-Version kopiert. Sonst wären sie weg, wenn man die alte Version löscht.

### `details` / `shortened`
- Die Namen unter jedem Haken. Ab fünf stehen nur drei da und dann „und 2 weitere“.
- `details` sucht auch Steam-Namen und läuft darum im Hintergrund-Thread von `look_around`.

## Hinweis auf das fertige Paket: `src/logic/system/ready_made.rs`
- Kommt genau einmal und nur, wenn pacman sagt, dass das laufende Programm zum Paket `yakuda-connect` gehört. Nutzer von AppImage, `install.sh` und `-bin` sehen ihn nie.
- **`offered`:** Vorher fragt die App das AUR, ob `yakuda-connect-bin` da und mindestens so neu ist wie die App. Zwischen dem GitHub-Release und dem Hochladen des `-bin`-Pakets würde der Befehl sonst nur das alte Paket entfernen.
- Ist die Update-Suche in den Einstellungen aus, fragt die App nicht im AUR nach und zeigt nichts.
- `finish` läuft schon beim Öffnen des Fensters, nicht erst beim Schließen. So kommt der Hinweis auch dann nicht wieder, wenn die App abstürzt oder beendet wird.
- Das Fenster wartet, bis das Dashboard frei ist (`first_run::may_start`), damit sich zwei Fenster nicht überdecken.

## `src/logic/system/scale.rs`
- Slint liest die Größe aus der Umgebungsvariable `SLINT_SCALE_FACTOR` (1.5 = 150 %). `apply` setzt sie aus der Einstellung `ui_scale`. Bei „Auto“ bleibt sie weg, dann gilt die Größe des Desktops.
- **Warum erst nach einem Neustart:** Slint merkt sich den Wert beim ersten Fenster. `apply` muss darum in `main.rs` vor allem anderen laufen.
- **`unsafe`:** `env::set_var` ist nur sicher, solange es keinen zweiten Thread gibt. Darum steht der Aufruf noch vor `log::start()`. Nicht weiter nach unten schieben.
- **`keep_from`:** Gestartete Programme erben die Umgebung. Ohne diesen Schritt würden andere Slint-Apps (z. B. LinuxVR-ViewShot im Autostart) mit vergrößert. Beim Neustart der App ist er auch nötig, sonst bliebe nach „Auto“ die alte Größe.
- Hat jemand die Variable selbst gesetzt und „Auto“ gewählt, bleibt sein Wert.
- In `ui/tabs/settings.slint` steht das „%“ nur in der Beschriftung vorn. Mit „%“ auf jedem Knopf passt „200“ nicht mehr in das kleinste Fenster.

## `src/logic/system/xrizer_ask.rs`

### `look` / `judge`
- Gefragt wird nur, wenn VR hier schon einmal lief (`~/.config/openvr`, `~/.config/openxr`, WiVRns Config-Ordner und das WiVRn-Manifest sind da), der Server aus ist und xrizer vollständig installiert ist. WiVRn liest den Pfad nur beim Start.
- „Deaktiviert“ bleibt in Ruhe, z. B. während SteamVR die Runtime ist. Als beantwortet gilt es dann nicht.
- Läuft xrizer schon (der Pfad enthält „xrizer“ oder zeigt auf denselben Ordner), ist die Frage erledigt.
- Beim WiVRn-Flatpak kommt sie nie, dort steckt xrizer fest im Flatpak.

### `switch`
- Gibt es noch keine Sicherung, wird zuerst eine angelegt. Klappt das nicht, wird nichts umgestellt. Gibt es schon eine, kommt keine neue dazu, sonst würde die ältere davor verdrängt.

### `close`
- `xrizer_question` in `settings.json`: leer → `1` nach dem ersten ✕ → `done`.

## `src/widgets/xrizer_ask.rs`

### `wait_for_dashboard`
- Schaut alle 2 Sekunden, ob das Dashboard frei ist. Gesucht wird nur einmal (`LOOKED`), und noch einmal, nachdem der Server lief. So kommt die Frage direkt nach der dritten VR-Runde.
- Wartet, bis die Einrichtung beim ersten Start fertig ist, damit nicht zwei Fenster nacheinander aufgehen.

## `src/widgets/first_run.rs`

### `wait_for_dashboard` / `may_start`
- Ein Timer schaut, ob das Dashboard offen, alles installiert und kein anderes Fenster im Weg ist. Erst dann startet die Suche im Hintergrund.
- Danach prüft `may_start` noch einmal, weil sich in der Zwischenzeit etwas geöffnet haben kann.

### `open`
- Schritte, bei denen nichts zu tun ist, fallen weg. Beim Weitermachen wird der erste Schritt gesucht, der noch da ist.

## `src/widgets/performance.rs`: `prepare` / `run_open` / `run_steps`
- Die Einrichtung benutzt dieselben Zeilen und denselben Ablauf wie die Karte in den Einstellungen. `run_steps` macht nur die genannten Schritte, z. B. nur die Firewall.

## `src/logic/tools/archive.rs`

### `install` / `build`
- Klappt die fertige Datei nicht, baut `cargo` das Programm im Terminal. Das gilt nur, solange noch keine fertige Datei installiert ist: Scheitert ein Update, bleibt die alte Datei, statt minutenlang zu bauen.
- `cargo::install` meldet auch dann „ok“, wenn im Terminal etwas schiefging. Darum prüft `build` danach, ob das Programm wirklich da ist.

### `fits`
- `ldd` sagt, ob alle Bibliotheken da sind und ob die glibc neu genug ist. Beides steht als „not found“ in der Ausgabe, der glibc-Fehler aber auf stderr. Deshalb werden beide Ausgaben gelesen.
- Skripte (VIVE Hub startet über eine `.sh`) und Systeme ohne `ldd` gelten als passend.

### `put`
- Prüfsumme und `check` laufen im Ordner `.tmp`. Erst wenn alles passt, wird der alte Ordner ersetzt.

## `src/logic/tools/install.rs`: `update_job`
- Selbst gebaute Programme (cargo) wechseln beim nächsten Update auf die fertige Datei, wenn es eine gibt. Der Ordner wird dabei ersetzt, der Link in `~/.local/bin` neu gesetzt.

## `src/logic/controls/xrbinder/prebuilt.rs`
- Das Archiv hat denselben Aufbau wie der eigene Bau (`build/XR_APILAYER_…/` und `.yakuda-patch`). So bleiben `build::library`, `layer` und der Dienst unverändert.
- `.yakuda-patch` muss zu `PATCH_LEVEL` in `build.rs` passen, sonst wird selbst gebaut. Bei neuen Korrekturen also: beide `.pl`-Dateien ins Repo `vr-tools-builds` kopieren, dort `patches/xrbinder/level` erhöhen, neues Release, dann `PATCH_LEVEL` hier.
- „Neu bauen“ im Controls-Tab baut weiterhin immer selbst.

## `src/logic/controls/uinput.rs`
- Steam als Paket bringt eine udev-Regel mit, die angemeldeten Nutzern `/dev/uinput` erlaubt. Das Steam-Flatpak kann das nicht. `allow` legt dieselbe Regel an (`60-yakuda-connect-uinput.rules`), ohne Paket und darum auf jeder Distro gleich.
- `uaccess` wirkt nur in Regeln, deren Nummer kleiner als 73 ist (`73-seat-late.rules` wertet es aus). Deshalb 60.
- `static_node=uinput` sorgt dafür, dass das Gerät auch ohne geladenes Modul da ist.

## `src/logic/install/wivrn_deb.rs`
- Gilt nur auf Debian 13 und LMDE 7 (`DEBIAN_CODENAME=trixie`) mit x86_64. Dort heißt das Paket `wivrn` und enthält Server und Dashboard, beim PPA sind es zwei Pakete.
- `latest` fragt keine GitHub-API, sondern liest nur, wohin `releases/latest` weiterleitet. So zählt es nicht gegen das API-Limit.
- Im Paket heißt die Version `26.11-0yakuda1`, im Release `v26.11-1`. Die `0` sorgt dafür, dass ein späteres offizielles Debian-Paket (`26.11-1`) als neuer gilt. `short_version` macht beide gleich. Fehlt `-0yakuda`, ist es nicht unser Paket, dann bietet die App kein Update an.
- `install_command` läuft in Klammern (eigene Shell), damit `set -e` und `trap` nicht das ganze Terminal beenden. `chmod 755`, weil apt die Datei als Nutzer `_apt` liest. `--reinstall`, weil „Reparieren“ im Dashboard denselben Befehl nimmt.

## `ui/widgets/first_run.slint`: `nothing-chosen`
- Nur die Echtzeit-Rechte sind offen und der Haken ist aus: Dann gibt es nichts zu tun, `run_steps` bekäme eine leere Liste und täte nichts. Deshalb nur „Weiter“. Die Textzeile bleibt immer da, sonst springt das Fenster beim Anhaken.

## `src/widgets/autostart_card.rs`: `add_tool`
- Trägt ein Tool nach der Installation in den Autostart ein. `apps::add` vergleicht mit `same_program`: Steht es schon drin (auch ausgeschaltet oder mit anderem Pfad), bleibt die Liste, wie sie ist.

## `ui/app-window.slint`: `icon`
- Gilt nur unter X11. Unter Wayland nimmt die Taskleiste das Icon aus der `.desktop`-Datei, die erst mit einem richtigen Paket installiert wird.

## `src/logic/system/shell.rs`: `waiting_command`
- Velocitty (Linux Mint 27) läuft nur einmal: Ist schon ein Fenster offen, gibt der zweite Aufruf den Befehl dorthin weiter und endet sofort. Eine Option wie `--wait` hat es nicht. Die App würde also denken, die Installation sei fertig.
- `WAIT_SCRIPT` umgeht das: Der Befehl im Terminal schreibt zuerst seine PID in eine Datei (`NOTE_PID`), das Skript wartet auf diesen Prozess. Kommt nach 15 s keine PID, gilt der Start als gescheitert.
- `setsid`, damit beim Beenden eines Autostart-Programms (TERM an die Gruppe) nicht das ganze Terminal mit allen Tabs zugeht, sondern nur dieser eine Befehl (HUP).
- Velocitty steht fast am Ende von `TERMINALS`: Ist ein anderes Terminal da, das selbst warten kann, nimmt die App das.

## `src/logic/install/commands.rs`: `NO_LOGIN_START`
- Das Paket aus dem PPA schaltet `wivrn.service` für alle Benutzer ein, der Server läuft dann ab dem Anmelden. Mit `NoNewPrivileges=true` im Dienst gilt `CAP_SYS_NICE` nicht, die VR-Priorität fehlt also. Außerdem kennt dieser Server die Umgebungsvariablen der App nicht.
- `systemctl --global disable` direkt nach der Installation schaltet das ab. Wer das WiVRn-Paket schon vorher hatte, behält seine Einstellung.

## `src/logic/system/terminals.rs`: Terminal-Auswahl
- `active()` nimmt den Favoriten, wenn er installiert ist, sonst das erste gefundene aus `TERMINALS`, danach die eigenen. Wird der Favorit deinstalliert, geht also nichts kaputt.
- Eigene Terminals starten immer über `waiting_command`, weil die App nicht weiß, ob sie selbst warten.
- Gespeichert in `settings.json` (`terminal_favourite`, `terminal_own`). Die Schlüssel sind nicht Teil der App-Profile (`GLOBAL_STARTS` in `snapshot.rs`), weil sie zum PC gehören.
- `try_terminal` (Knopf „Testen“): Der Befehl im Terminal legt eine Datei an. Nur wenn sie da ist, gilt das Terminal als funktionierend. Den Rückgabewert liefern Terminals zu unterschiedlich.

## `ui/widgets/first_run.slint`: „Weiter“ auf der Performance-Seite
- `changed finished` geht von selbst zur nächsten Seite, sobald alles eingerichtet ist. Bei Abbruch oder Fehler bleibt die Seite stehen und der Knopf heißt „Nochmal versuchen“.
- Die VR-Priorität wartet weiter auf die Echtzeit-Rechte, außer das WiVRn-Paket hat sie schon gesetzt (Ubuntu, Mint, LMDE).
- `set-up-firewall` ist noch da, wird aber von keinem Knopf mehr benutzt.

## `src/logic/install/distro.rs`: schreibgeschützte Systeme
- Gibt es `/run/ostree-booted`, ist `/usr` schreibgeschützt (Bazzite, Silverblue, Kinoite). Die App behandelt sie wie SteamOS (`Distro::SteamOs`): nur Flatpak, nichts mit dnf installieren, nichts selbst bauen.
- `decide` bekommt alles als Argument, damit der Test ohne echtes System läuft.

## `src/tabs/install_tab.rs`: `use_opencomposite_first`
- Unter Fedora kommt OpenComposite aus dem Paket (`/usr/lib64/opencomposite/runtime`). WiVRn sucht dort nicht selbst, darum muss der Pfad in die Config, sonst starten SteamVR-Spiele nicht in VR.
- `check_install` ist nur nach „Installieren“ wahr. `start_with` ändert nichts, wenn schon ein Pfad eingetragen ist oder VR schon benutzt wurde.
- firewalld auf Fedora: Die Standard-Zone hat 1025-65535 schon offen. `--add-port=9757` geht darin auf, in `firewall-cmd --list-all` steht also keine eigene Regel.

## OpenXR mit dem WiVRn-Flatpak (`setup.rs`, `runtime.rs`, `openxr.rs`)
- Der Server im Flatpak legt `active_runtime.json` selbst als Link an, wenn die Brille verbindet, und räumt ihn danach weg. Die App trägt dort nichts ein (`State::ByWivrn`).
- Zurück von SteamVR: `put_away` benennt die Datei von SteamVR nur um (`.bak.<Zeit>`), dann kommt die OpenVR-Einstellung zurück.

## `src/widgets/vr_runtime.rs`: `after_remove`
- Läuft nach jedem Entfernen im Installation-Tab. Nur wenn WiVRn ganz weg ist (kein Paket, kein Flatpak) und `active_runtime.json` noch darauf zeigt (`left_behind`), passiert etwas.
- Mit SteamVR kommt das Popup. „Nein“ oder ✕ löscht nur den toten Eintrag, dann gilt der Standard des Systems. Ohne SteamVR wird still aufgeräumt.
- `remove_wivrn` löscht nur Dateien, in denen „wivrn“ steht. Eine andere Runtime bleibt unberührt.

## `src/tabs/optional_parts.rs`: Updates für xrBinder und XR HOTAS
- `refresh` zeigt zuerst die installierte Version und fragt danach GitHub. Beide Dateien kommen aus demselben Release von `vr-tools-builds`, darum reicht eine Abfrage (`prebuilt::latest`).
- Ein selbst gebautes xrBinder hat keine `.installed.json`, also keine Version und keinen Knopf.
- Klappt das Update nicht, bleibt die alte Version liegen. Gebaut wird dabei nichts.
- `updates::clear` in `run_for` (`tools_tab.rs`): Sonst stünde das Update im Tools-Tab noch da, obwohl es hier schon gemacht ist.

## `src/logic/tools/updates.rs`: `current` / `external_off`
- `current` ist die Spalte „Jetzt“ im Update-Fenster. Bei Flatpak wird die Version bei der Update-Prüfung mitgeholt. Bei externen AppImages ist sie nicht bekannt (der Dateiname stimmt nach einem Update nicht mehr), dort steht „extern installiert“.
- `external_off`: Nur wenn die App das Programm auch wirklich als AppImage aktualisieren könnte, kommt der Knopf „Updates einschalten“. Er schaltet dieselbe Einstellung wie in den Einstellungen, also für alle externen AppImages.

## `src/logic/system/window_icon.rs`
- Unter Wayland darf ein Programm sein Icon nicht selbst setzen. Der Desktop sucht zur Fenster-Kennung (`app_id`) eine gleichnamige `.desktop`-Datei und nimmt das Icon daraus. Ohne Treffer kommt das Wayland-Zeichen.
- Aus `/usr` oder `/opt` gestartet, gilt die Datei aus dem Paket (`yakuda-connect.desktop`). Sonst (z. B. `cargo run`) schreibt die App eine eigene Datei `yakuda-connect-rust.desktop`. Sie ist versteckt (`NoDisplay`) und nur für das Icon da. Der eigene Name verhindert, dass sie die Python-Version im Startmenü verdeckt.

## `ui/widgets/card.slint`: `remember` / `src/widgets/fold.rs`
- Eine Karte mit `collapsible: true` und `remember: "name"` merkt sich selbst, ob sie offen ist (`card_open_name` in `settings.json`). Mehr ist für neue Karten nicht nötig.
- Zeigt die Tour auf eine zugeklappte Karte, klappt sie auf.

## `src/widgets/first_run.rs`: `start_import`
- Öffnet nur die Seite „Übernehmen“. `IMPORT_ONLY` sorgt dafür, dass das Schließen nicht als „Einrichtung abgebrochen“ zählt.

## Profil abschließen: `src/logic/profiles/lock.rs`, `ui/widgets/lock.slint`
- Die Namen stehen in `profiles/.locked.json`, nicht in der Profil-Datei. Kopie und Export sind deshalb immer offen.
- Beim Abschließen wird das aktive Profil vorher gespeichert. Danach lehnt `store` Speichern, Umbenennen und Löschen ab, auch das Speichern beim Beenden.
- Oberfläche: `LockLogic.on` ist an, solange das aktive Profil abgeschlossen ist. `LockCover` legt sich über Installation, Streaming und Controls und schluckt Klicks, das Mausrad geht durch. Eine Karte sperrt man mit `lockable: true`, ihr Kopf bleibt klickbar.
- Neue Knöpfe, die etwas ändern, brauchen `!LockLogic.on` bei `enabled`.
- Zusätzlich prüfen `tools_tab` (`run_job`, `run_for`, `update_many`) und `install_tab` (`start_job_with`) selbst, falls ein Weg an der Oberfläche vorbeiführt.
- Die Tab-Taste ist gesperrt, sonst käme man damit an Felder unter der Abdeckung.

## `src/logic/tools/old_version.rs`
- Die Python-Version legt ihre Programme in `~/.config/yakuda-connect/tools/` ab (AppImage direkt, `cargo/`, `source/`, `script/`). `find` meldet nur, was die Rust-Version nicht schon selbst verwaltet.
- `take_over` kopiert Programm und Versions-Datei. Die alten Dateien bleiben liegen.
- In `~/.local/bin` liegt bei der alten Version ein kleines Start-Skript statt eines Links. `is_starter` erkennt es an der zweiten Zeile, nur dann darf `link_binary` es ersetzen. Eigene Skripte bleiben.
- Der Startmenü-Eintrag war ein Link in den alten Ordner. `write_desktop_file` löscht den Link zuerst, sonst würde es die alte Datei überschreiben.
- Autostart-Einträge, die auf die alte Datei zeigen, werden umgestellt.
- Gefragt wird, bis übernommen oder „Nicht mehr fragen“ gewählt ist (`old_tools` in `settings.json`). Von Hand geht es über „Alte Einstellungen übernehmen“.

## Terminal-Befehle: `src/cli/`
- `main.rs` fragt zuerst `cli::run_if_asked`. Bei `--cli` läuft nur der Befehl, das Fenster wird nie erzeugt.
- **Groß und klein:** Linux unterscheidet Dateinamen, deshalb legt `shortcuts.rs` jeden Befehl in vier Schreibweisen an: `yc-gpu`, `YC-gpu`, `Yc-gpu`, `YC-GPU`. Nur die kleine ist ein Skript, die anderen sind Links darauf. Fremde Dateien bleiben (erkannt an der Zeile `# yakuda-connect cli shim`, die auch die Python-Version benutzt).
- **Karte in den Einstellungen** (`src/widgets/terminal_commands.rs`): `shortcuts::state` vergleicht das Skript `yc-help` mit dem, das die laufende App schreiben würde. Steht darin ein anderer Pfad (App verschoben, AppImage aktualisiert), heißt es „neu einrichten“.
- `seen_by_shell` fragt deine Shell, ob sie die Befehle findet, statt den PATH der App zu prüfen. Eine vom Desktop gestartete App hat oft einen anderen PATH als dein Terminal. `setsid` trennt die Shell vom Terminal, sonst könnte sie die App anhalten.
- **`host.rs`:** `yc-wivrn-toggle` startet das Programm noch einmal unsichtbar im Hintergrund (`--cli _host`, mit `setsid`, damit es das Schließen des Terminals überlebt). Dieser Helfer startet den Server und beobachtet die Brille für Autostart und Ton. Endet der Server, endet auch er.
- **`logic/autostart/remote.rs`:** App und Helfer nehmen kurze Aufträge über einen Socket an (`app.sock`, `host.sock` in `~/.cache/yakuda-connect-rust/`): zählen, beenden, neu scharf stellen, pausieren.
- Läuft der Helfer, startet die offene App keine Autostart-Programme (`watcher::allowed`), sonst kämen sie doppelt. Beim Ton ist es umgekehrt: Ist die App offen, macht sie es.
- Ist in der App „Server mit der App beenden“ an, beendet das Schließen der App auch einen Server aus dem Terminal, wie bei jedem fremden Server.
- `screen::say` statt `println!`, weil `println!` bei `yc-help | head` abstürzt.
- Bei abgeschlossenem Profil ändern `yc-openvr`, `yc-encoder` und `yc-gpu` nichts, `yc-cleanup` zeigt nur an.

## `src/logic/games/leftovers.rs`
- Lieber etwas liegen lassen als zu viel löschen: Fehlt eine Steam-Bibliothek (Platte nicht eingehängt), wird gar nichts angeboten. Nicht-Steam-Spiele, Steam-Werkzeuge und Links bleiben unangetastet. Direkt vor dem Löschen wird noch einmal geprüft, ob das Spiel wieder installiert ist.
- VRChat-Bilder werden immer vorher nach `Bilder/Backup_VRchat` verschoben, auch ohne Sicherung.
- Nach einer Sicherung fragt die App nicht, ob die Sicherung des „verschwundenen“ Spiels weg soll (`stop_asking`).

## Fenster zur APK-Installation: `ApkPopups` in `ui/tabs/install.slint`
- `apk-install` öffnet nur das Fenster „WiVRn auf der Brille beenden“, erst `apk-install-now` startet die Installation. So kommt der Hinweis bei jedem Knopf.
- Die Fenster liegen im Hauptfenster (`app-window.slint`), damit sie auch von anderen Tabs aus erscheinen können.
- `usb_connect.rs` überspringt `org.meumeu.wivrn.fast`: Fast WiVRn kann sich nicht mit dem normalen Server verbinden.

## Listen von GitHub: `src/logic/config/online.rs`, `tools/online_list.rs`, `games_list.rs`, `mods_list.rs`
- Alle drei Listen (`tools.json`, `games.json`, `modding.json`) laufen über `online.rs` und dieselbe Zustimmung. Jede hat ihre eigene Prüfung (`read`) und ihre eigene Datei (`games-remote.json` usw.).
- **`launch_options::is_safe`:** Steam führt Startparameter über eine Shell aus. Aus dem Internet dürfen deshalb nur Umgebungsvariablen, `-schalter` und einfache Programmnamen kommen. Pfade, `$`, `|`, `&` und ein `;` außerhalb von Anführungszeichen führen dazu, dass die ganze Liste abgelehnt wird.
- `Shared<T>` hält die aktuelle Liste und kann sie austauschen. `links` aus einer geladenen `modding.json` werden verworfen, die gibt es nur in der eigenen.
- Mods mit `app_version` erscheinen erst ab dieser App-Version.
- **Nur mit Zustimmung:** `tools_list_online` in `settings.json`. Fehlt der Wert oder steht dort `false`, fragt die App nie bei GitHub nach und nutzt auch eine früher geladene Liste nicht. Der Wert gilt für alle Profile.
- **Reihenfolge:** die neuere aus eingebauter und geladener Liste (`tools-remote.json`), darüber die eigene `tools.json`, danach der Filter `app_version`. Bei gleicher Version gewinnt die eingebaute.
- **`read` prüft alles, bevor etwas gespeichert wird:** Größe, gültiges JSON, Versionsnummer, keiner der drei Abschnitte leer, jeder Schlüssel nur einmal. `key` wird zum Ordnernamen und `start_cmd` zum Dateipfad, deshalb sind dort nur Buchstaben, Ziffern und `-_.` erlaubt. `start_cmd` darf auch ein ganzer Pfad sein (Intiface).
- Ein Test prüft unsere eigene `tools.json` mit denselben Regeln. Schlägt er fehl, würde die App die Liste auf GitHub ablehnen.
- Es ist mit Absicht nicht die Liste der Python-Version (`config/tools.json`): Dort fehlt der Abschnitt `system`.
- **`reload` mit `Box::leak`:** Viele Stellen halten `&'static Tool`. Die alte Liste bleibt darum im Speicher liegen, das sind einmal pro Start wenige Kilobyte.
- `check_list` in `tools_tab.rs` wartet, bis der Status-Scan fertig ist, und zeigt den Tab nur bei einer neueren Liste neu an.
- `app_version` wird mit der Version aus `Cargo.toml` verglichen. Ein Tippfehler im Feld blendet nichts aus.
- Bei jeder Änderung an `assets/config/tools.json` muss `info.version` steigen, sonst holt sie niemand ab.

## Alte Headsets entkoppeln: `src/logic/dashboard/old_headsets.rs`
- **Einmal pro App-Start:** `CHECKED` wird gesetzt, sobald die erste Liste mit Headsets da ist. Ohne laufenden Server gibt `wivrnctl` keine Liste heraus, deshalb kann das auch erst nach „Server starten“ sein. Eine geänderte Einstellung gilt darum ab dem nächsten App-Start.
- **Die höchste Nummer zuerst:** `wivrnctl unpair 3` meint den dritten Platz in der Liste, kein festes Kennzeichen. Nach jedem Entkoppeln rücken die übrigen auf. Von vorne angefangen würde das falsche Headset entfernt.
- **Das zuletzt benutzte bleibt immer:** Sonst verlöre jemand nach einer langen VR-Pause sein einziges Headset genau dann, wenn er den Server startet. Ein verbundenes Headset ist immer das zuletzt benutzte, ist also mit geschützt.
- `age == u64::MAX` heißt: letzte Verbindung unbekannt. Solche Headsets bleiben.
- Was entkoppelt wurde, steht auch im Log. Die Einstellung gilt für alle Profile.

## Programm hinzufügen: `src/logic/tools/own_tools.rs`, `src/widgets/add_tool.rs`
- **`Origin::target`** macht aus Link oder Name das, was abgefragt wird (`besitzer/repo`, Paketname, Flatpak-ID). Nur Buchstaben, Ziffern und `-_.+` sind erlaubt, das erste Zeichen ist nie ein `-`. Der Paketname landet später in einem Terminal-Befehl.
- **`check`:** Erst wird geschaut, ob es das Programm schon in der Liste gibt (geht ohne Internet), dann fragt die App GitHub, AUR oder Flathub. Gibt es bei GitHub im normalen Release keine AppImage, wird bei den Vorabversionen gesucht.
- **`added: true`** steht nur bei Einträgen aus diesem Fenster. Kommt dasselbe Programm (gleicher `key`) später in die offizielle Liste, gewinnt die offizielle Fassung. Von Hand geschriebene Einträge überschreiben sie weiterhin.
- **`change`** lässt alles andere in der eigenen `tools.json` stehen. Ist die Datei kaputt, wird sie nicht angefasst, sondern gemeldet.
- **AUR:** Der Programmname ist oft anders als der Paketname. Findet `launch.rs` ihn nicht, nimmt `package_binary` das Programm aus der Dateiliste des Pakets (`pacman -Qlq`), bei mehreren das mit dem kürzesten Namen.
- „Aus der Liste nehmen“ erscheint erst, wenn das Programm nicht (mehr) installiert ist, sonst ließe es sich nicht mehr entfernen. Dateien vom PC werden dabei nie gelöscht.
- In `add_tool.rs` zählt `ROUND` jede Änderung am Link mit. Kommt eine alte Antwort zu spät, wird sie verworfen. `FILLED` merkt sich den automatisch eingetragenen Namen, damit ein neuer Link ihn ersetzt, ein selbst getippter Name aber bleibt.

## Einreichen: `src/logic/system/relay.rs`, `src/widgets/submit.rs`
- Geht an denselben Cloudflare-Worker wie bei OSC-DreamChatbox. Er erkennt die App an `x-dcb-app: yakuda-connect` und schreibt in das Forum hinter `WEBHOOK_YC`. In der App steckt kein Geheimnis.
- `Submission` beschreibt, was gesendet wird: `tool_submit`, `game_report` oder `mod_submit`. Der fertige Eintrag steht als JSON im Text und lässt sich in die passende Liste kopieren. Danach `info.version` erhöhen.
- Der Worker schneidet bei 3500 Zeichen ab. Ist der Eintrag zu lang, lässt `payload` ihn ganz weg, denn halbes JSON nützt nichts.
- Eine E-Mail-Adresse steht nur unter „Contact“ und nie als Absendername.
- **`submit.rs`** gehört zu allen drei Fenstern: Kontakt, Notiz, Ergebnis und „Nochmal einreichen“. Der Kontakt bleibt beim nächsten Fenster stehen, die Notiz nicht.
- Hinzugefügt wird immer zuerst. Klappt das Einreichen nicht, bleibt der Eintrag in der eigenen Liste.

## Spiel-Einstellungen einreichen: `src/logic/games/suggestion.rs`
- Gesendet wird, was gespeichert ist. Bei ungespeicherten Änderungen ist der Knopf aus, sonst käme etwas an, das niemand ausprobiert hat.
- `diagnose::redact` ersetzt den Benutzerordner durch `~`, schon in der Vorschau.
- Ist das Proton keins aus `proton_builds`, steht es nur im Text, nicht im Eintrag.
- `launch_options::single_args` zerlegt eigene Parameter in einzelne Haken.
- „Getestet“ heißt: Das Spiel steht in `games.json` oder (nicht pausiert) in `modding.json`.

## Eigene Mods: `src/logic/mods/own_links.rs`
- Sie stehen als `links` in der eigenen `modding.json`, getrennt von `mods`. Ein Spiel kann so einen unterstützten Mod und eigene Links haben.
- Die App installiert sie nicht. Startparameter erscheinen aber als Haken im ⚙ des Spiels.
- Steht derselbe Link beim selben Spiel später in der offiziellen Liste, verschwindet der eigene.

## Selbst-Update: `src/logic/system/app_update.rs`
- **`FIRST_RUST_VERSION` (2.0.0):** Auf GitHub liegt auch die Python-Version (1.x). Alles unter 2.0.0 wird ignoriert, sonst würde die App sich durch die alte ersetzen.
- **`way`** entscheidet, wie aktualisiert wird. Gehört die Datei zu einem pacman-Paket, läuft das Update über `paru` / `yay`, auch wenn das Paket eine AppImage enthält. Sonst ersetzt die App ihre AppImage selbst, falls der Ordner beschreibbar ist. Bleibt beides aus, gibt es nur den Link.
- **`replace`:** Geladen wird in `….AppImage.part` daneben. Erst wenn Größe, Prüfsumme und Dateianfang stimmen, wird umbenannt. Bei jedem Fehler bleibt die alte Datei, wie sie ist. Die laufende App stört das Umbenennen nicht.
- **`upgrade`:** Ob das AUR-Update geklappt hat, zeigt der Vergleich von `pacman -Q` vorher und nachher. Das AUR ist oft etwas später dran als GitHub.
- **`notes`** nimmt die Aufzählung unter der Überschrift der eingestellten Sprache, sonst die erste, die es gibt.
- Beim Start wird nur gesucht, wenn „Nach Updates für Tools und die App suchen“ an ist. Dann erscheint nur der gelbe Knopf, das Fenster geht erst nach einem Klick auf.
- **`build`** (selbst gebaute App): Lädt `install.sh` aus dem Tag des neuen Releases, also passend zur Version. In den ersten fünf Zeilen muss `YAKUDA_CONNECT_INSTALLER=rust` stehen, sonst wird nichts gestartet. So kann nie das Python-Skript laufen.
- Ob das Skript fertig wurde, zeigt die Datei aus `YC_DONE_FILE`. Der Rückgabewert taugt nicht, weil manche Terminals ihn nicht weitergeben.
- **`restart(way)`:** Nach `Build` startet die App aus `/usr/local/bin`, auch wenn sie vorher aus `target/` lief. Dafür gibt es `ask_for` in `restart.rs`.
- SteamOS bekommt nur den Link, dort ist das System schreibgeschützt.

## `install.sh`
- Installiert und aktualisiert. Ohne Angabe nimmt es das neueste Release, mit `v2.0.1` genau diese Version. `--build` baut immer selbst, `uninstall` entfernt alles außer den Einstellungen. Liegt es neben einer `Cargo.toml`, baut es den Ordner, in dem es liegt.
- **`get_ready_made`:** Entpackt die AppImage des Releases und nimmt nur die Dateien unter `usr/`. So muss kein zusätzliches Programm hochgeladen werden, und FUSE wird nicht gebraucht. Ob es hier läuft, zeigt `--version`. Klappt etwas davon nicht (altes glibc, fehlende Bibliothek, keine AppImage), wird gebaut.
- **`find_old_image` / `replace_image`:** Die Python-AppImage startet beim Update dieses Skript und vererbt `APPIMAGE`. Dann wird genau diese Datei ersetzt, ohne Passwort, und der Name bleibt, damit Verknüpfungen weiter gehen. Danach beendet das Skript die alte App (erkannt an `starter.py` und derselben `APPIMAGE`) und startet die neue. Ob es unsere Datei ist, steht in der Update-Info. Sie wird nur gelesen, nicht mit `--appimage-updateinformation` abgefragt: Mit gesetztem `APPIMAGE_EXTRACT_AND_RUN` würde sich die App sonst endlos selbst starten.
- **`MIN_MEMORY_MB` (7500):** `rustc` braucht für die App bis zu 7 GB, weil Slint aus der Oberfläche gut 50 MB Rust-Code macht. Eine niedrigere Optimierung spart kaum etwas (gemessen: 7,0 / 6,5 / 6,3 GB bei Stufe 3 / 1 / 0). Gezählt werden freier Speicher und freie Auslagerung. Geprüft wird nur, wenn wirklich gebaut wird.
- Alles steht in Funktionen, `main "$@"` ist die letzte Zeile. Bricht der Download mittendrin ab, wird so nichts halb ausgeführt.
- Gearbeitet wird in einem Ordner unter `~/.cache`, der am Ende immer gelöscht wird.
- `RUST_MIN` ist die höchste Version, die eine der Abhängigkeiten verlangt. Nach `cargo update` prüfen.
- Ist die App über pacman installiert, bricht das Skript ab, sonst gäbe es sie doppelt. Auf SteamOS verweist es auf die AppImage.
- Die alte Python-Version in `/opt/yakuda-connect` bleibt liegen, das Skript nennt nur den Befehl zum Löschen. Ihre `YC-…`-Befehle in `/usr/local/bin` werden durch die neuen ersetzt.

## `packaging/commands.sh`
- Legt die `yc-…`-Befehle in einen Ordner, in allen Schreibweisen. AUR-Paket, AppImage und `install.sh` benutzen dasselbe Skript. Der Test `the_packages_bring_the_same_commands` meldet sich, wenn ein Befehl in `src/cli/mod.rs` dazukommt und hier fehlt.
- Bringt das Paket die Befehle mit (`shortcuts::provided`), blendet die Karte in den Einstellungen „Einrichten“ und „Entfernen“ aus.

## `scripts/build_appimage.sh`
- Baut mit `cargo zigbuild` gegen glibc 2.35. Mit normalem `cargo build` liefe die AppImage nur auf Systemen, die so neu sind wie der PC, auf dem gebaut wurde.
- `--allow-shlib-undefined`: Die Bibliotheken deines Systems brauchen selbst ein neueres glibc. Beim Linken stört das sonst, beim Nutzer spielt es keine Rolle.
- Die alte AppImage in `build/` bleibt liegen, bis die neue fertig und geprüft ist.
- Fehler fangen mit `FEHLER:` an, daran erkennt der Release-Launcher sie.

## `packaging/aur/PKGBUILD`
- `!lto` und `!debug`: makepkg würde sonst Debug-Infos einbauen, dann braucht `rustc` noch mehr Speicher.
- Kein `check()`: Die Tests würden die App ein zweites Mal bauen.

## `packaging/aur-bin/PKGBUILD`
- Paket `yakuda-connect-bin`: lädt die fertige AppImage vom GitHub-Release, packt sie aus und installiert dieselben Dateien wie das normale Paket. Es wird nichts gebaut, darum muss das Release vorher veröffentlicht sein.
- `provides` und `conflicts`: Beide Pakete liefern `/usr/bin/yakuda-connect`, darum ersetzt eins das andere. Das Update in der App fragt pacman nach dem Paketnamen und klappt mit beiden.
- `check()` startet das Programm mit `--version`. So fällt eine falsche oder kaputte AppImage vor dem Installieren auf.
- `!strip`: Das Programm ist schon beim Bauen der AppImage verkleinert worden.
- `sha256sums=('SKIP')` steht nur hier im Projekt. Im AUR-Ordner trägt `updpkgsums` die echte Prüfsumme ein, der Release-Launcher lässt den Commit sonst nicht zu.

## `scripts/bump_version.py` und `core/main.py`
- Setzt die Version in `Cargo.toml`, `Cargo.lock`, beiden `PKGBUILD`s, `README.md` und `core/main.py`. Die Überschrift im Changelog schreibst du selbst, das Skript erinnert nur daran.
- **`core/main.py` nicht löschen:** Die Python-Version 1.x liest dort auf GitHub `APP_VERSION`. Ohne die Datei erfahren ihre Nutzer nie von einem Update.
- `dc_bot.txt` steht zweimal in `.gitignore`: `/dc_bot.txt` versteht nur Git, `tar --exclude-vcs-ignores` braucht den Eintrag ohne Schrägstrich. Sonst landet die Datei im Quell-Archiv.

## An yakuda schreiben: `src/widgets/feedback.rs`
- Nutzt dieselbe Leitung wie das Einreichen (`relay.rs`), mit den Arten `bug`, `wish` und `feedback`, die der Worker schon kannte.
- Der Anhang ist `diagnose::report(true)`, dasselbe wie „Ansehen“ zeigt. Ordner- und Benutzername sind darin ersetzt.
- **`post` in `relay.rs`** gibt den Text über die Standardeingabe an `curl`. Als Argument wäre ein langes Log zu groß, und andere Programme könnten es in der Prozessliste lesen.
- `kind = -1` heißt: noch nichts gewählt (Knopf im Dashboard).

## Proton-Reste als Fenster: `src/widgets/leftovers.rs`
- Gesucht und gelöscht wird in `logic/games/leftovers.rs`, genau wie bei `yc-cleanup`. Das Fenster ist nur eine zweite Oberfläche dafür.
- Am Anfang ist nichts angehakt. Der Shader-Cache ist die letzte Zeile der Liste, darum prüft `work` ihn mit `checked.get(found.games.len())`.
- Läuft Steam, wird es erst beendet und danach wieder gestartet. Lässt es sich nicht beenden, wird nichts gelöscht.
- Klappt die Sicherung eines Spiels nicht, bleibt dieses Spiel liegen, die anderen laufen weiter.
- `delete` prüft direkt vor dem Löschen noch einmal, ob das Spiel inzwischen wieder installiert ist.

## `src/logic/tools/osc_query.rs`
- Setzt in der Einstellungsdatei des Programms genau einen Schalter. Reihenfolge, andere Werte und Dateirechte bleiben. Bei einem Link wird die echte Datei geändert, der Link bleibt.
- Fehlt die Datei, wird keine angelegt: OSCLeash stürzt mit unvollständigen Einstellungen ab.
- Neues Programm: Zeile in `PROGRAMS` ergänzen, mehr nicht.

## Sprache beim ersten Start: `src/logic/system/i18n.rs`
- Reihenfolge: gespeicherte Sprache, dann `language` aus der `config.json` der Python-Version, dann `LC_ALL`, `LC_MESSAGES`, `LANG`. Gibt es die Sprache nicht, bleibt Englisch.
