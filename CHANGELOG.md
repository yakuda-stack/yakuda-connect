# Changelog - yakuda-connect

Bis Version 1.6.3 war yakuda-connect in Python geschrieben. Diese Änderungen stehen in [legacy/CHANGELOG.md](legacy/CHANGELOG.md). Was sich zwischen beiden unterscheidet: [VERGLEICH.md](VERGLEICH.md).

Up to version 1.6.3 yakuda-connect was written in Python. Those changes are in [legacy/CHANGELOG.md](legacy/CHANGELOG.md). What differs between the two: [VERGLEICH.md](VERGLEICH.md).


### 🚀 v2.0.3 — 2026-12-30

#### 🇩🇪 Deutsch

* **Neu: Rückspiegel für Cyberpunk 2077.** Mein eigener Mod [VR-RearView](https://github.com/yakuda-stack/VR-RearView) zeigt im Auto auf einem Tablet, was hinter dir ist, ganz ohne Raytracing.
* **Kein Zwang:** Nach der Installation des VR-Mods fragt die App einmal, ob du ihn haben willst. Wer den VR-Mod schon hat, wird beim Öffnen von Cyberpunk im Modding-Reiter gefragt. Später geht es jederzeit unter „Zusätze“, und im Spiel kannst du ihn ausschalten.
* **Alles dabei:** Die App lädt auch RED4ext, redscript, ArchiveXL und Mod Settings, wenn sie fehlen. Was schon da ist, bleibt unverändert.
* **Updates für Zusätze auf der Modding-Seite:** Eine neue Version des Rückspiegels oder von OptiScaler steht jetzt auch auf der Karte des Spiels, „⬆ Aktualisieren“ nimmt alles zusammen.
* **WayVR startet wieder sofort**, sobald die Brille verbunden ist, wie in der Python-Version: ohne Wartezeit und ohne auf den VR-Ton zu warten. Gilt für alle Programme mit „⚡ zuerst“ im Reiter „VR“. Schließt sich WayVR gleich wieder, weil die VR-Sitzung noch nicht bereit ist, versucht die App es jetzt nach 1 statt 4 Sekunden erneut.
* **Behoben: Autostart startete gar nicht.** Hast du die App neu geöffnet, während der WiVRn-Server weiterlief, hielt sie ihn für extern gestartet. War „Auch bei extern gestartetem Server“ aus, startete dann kein Programm. Jetzt erkennt sie ihren eigenen Server wieder.
* **Klarer Pfeil:** Bei „Zusätze“ erscheint der gelbe Knopf „⬆ Aktualisieren“ nur noch, wenn es ein Update gibt. Neu installieren heißt jetzt „↻“.

#### 🇬🇧 English

* **New: rear-view mirror for Cyberpunk 2077.** My own mod [VR-RearView](https://github.com/yakuda-stack/VR-RearView) shows what is behind you on a tablet in the car, no ray tracing needed.
* **Your choice:** after installing the VR mod the app asks once whether you want it. If you already have the VR mod, it asks when you open Cyberpunk on the Modding page. Later you find it under "Extras" at any time, and you can turn it off in the game.
* **Everything included:** the app also downloads RED4ext, redscript, ArchiveXL and Mod Settings if they are missing. What is already there stays unchanged.
* **Updates for extras on the Modding page:** a new version of the mirror or of OptiScaler now also shows on the card of the game, "⬆ Update" takes everything together.
* **WayVR starts right away again** as soon as the headset connects, as in the Python version: without a wait and without waiting for the VR sound. Applies to all programs marked "⚡ first" on the "VR" tab. If WayVR closes again because the VR session is not ready yet, the app now tries again after 1 second instead of 4.
* **Fixed: autostart did not start at all.** If you reopened the app while the WiVRn server kept running, it took the server for an external one. With "Also when the server was started externally" turned off, no program started then. Now the app recognizes its own server.
* **Clearer arrow:** under "Extras" the yellow button "⬆ Update" only appears when there is an update. Installing again is now "↻".


### 🚀 v2.0.2 — 2026-12-29

#### 🇩🇪 Deutsch

* **VR-Mikro und VR-Kopfhörer sind jetzt Standard.** Verbindet sich die Brille, stellt die App Mikrofon und Ton von selbst auf WiVRn um. Hast du in Einstellungen → Audio etwas anderes gewählt, bleibt das so.
* **Neu: Größe der Oberfläche.** In Einstellungen → Sprache & Darstellung von 50 bis 200 %. „Auto“ nimmt wie bisher die Größe deines Desktops. Gilt nach einem Neustart der App. **Danke für die Idee aus der Community!**
* **WayVR startet mit dem VR-Ton:** Programme mit „⚡ zuerst“ im Autostart starten, sobald VR-Mikro und VR-Kopfhörer da sind, statt eine feste Zeit zu warten.
* **Mods starten auch mit eigenen Startparametern.** Bisher verschwand „In VR spielen“, sobald Proton oder die Startparameter von der Empfehlung abwichen. Jetzt bleibt der Knopf da, und „Optimieren“ steht daneben. Gilt für Cyberpunk 2077, Portal, Portal 2, Left 4 Dead 2 und Dead Space.
* **Deine Startparameter bleiben:** „Optimieren“ ergänzt die empfohlenen und lässt deine eigenen stehen.
* **Behoben:** Solche Spiele verschwanden dadurch auch aus dem Games-Tab.
* **Ausnahme Left 4 Dead 2:** Ohne `-insecure` bleibt „In VR spielen“ auf der Modding-Seite gesperrt, sonst droht ein VAC-Bann.
* **Neu im AUR: `yakuda-connect-bin`** mit dem fertigen Programm. Installieren und Aktualisieren dauert damit Sekunden statt 5 bis 30 Minuten. Hast du das normale AUR-Paket, zeigt die App einmalig den Befehl zum Umsteigen. **Danke an Ketsu Anaguma für die Idee!**

#### 🇬🇧 English

* **VR microphone and VR headphones are now the default.** When the headset connects, the app switches microphone and sound to WiVRn by itself. If you chose something else in Settings → Audio, it stays that way.
* **New: size of the interface.** In Settings → Language & rendering from 50 to 200 %. "Auto" uses the size of your desktop, as before. Applies after restarting the app. **Thanks to the community for the idea!**
* **WayVR starts with the VR sound:** programs marked "⚡ first" in the autostart start as soon as the VR microphone and VR headphones are there, instead of waiting for a fixed time.
* **Mods start with your own launch options too.** Until now "Play in VR" disappeared as soon as Proton or the launch options differed from the recommendation. Now the button stays, with "Optimize" next to it. Applies to Cyberpunk 2077, Portal, Portal 2, Left 4 Dead 2 and Dead Space.
* **Your launch options stay:** "Optimize" adds the recommended ones and keeps your own.
* **Fixed:** such games also disappeared from the Games tab.
* **Exception Left 4 Dead 2:** without `-insecure`, "Play in VR" on the Modding page stays locked, otherwise you risk a VAC ban.
* **New in the AUR: `yakuda-connect-bin`** with the ready-made program. Installing and updating takes seconds instead of 5 to 30 minutes. If you have the normal AUR package, the app shows the command for switching once. **Thanks to Ketsu Anaguma for the idea!**


### 🚀 v2.0.1 — 2026-12-28

#### 🇩🇪 Deutsch

* **Neu: Updates für Mods.** Die App sucht bei jedem Start auf GitHub nach neuen Versionen von Cyberpunk VR Port, Portal VR, Portal 2 VR und L4D2 VR, dazu OptiScaler, OpenXR CAS und VR Performance Toolkit.
* **Modding-Seite:** Gibt es etwas Neues, steht dort zum Beispiel „v0.1.6 → v0.1.7“ mit dem Knopf „⬆ Aktualisieren“. Im Fenster des Mods zeigt „Was ist neu?“ die Neuerungen.
* **Ein Fenster für alles:** Die Zahl bei „Games“ in der Seitenleiste zählt jetzt Mods und Proton zusammen. Ein Klick aktualisiert alle oder nur die ausgewählten.
* **Abschaltbar** mit „Nach Updates für Tools, Mods und die App suchen“ in den Einstellungen.

#### 🇬🇧 English

* **New: updates for mods.** On every start the app looks on GitHub for new versions of Cyberpunk VR Port, Portal VR, Portal 2 VR and L4D2 VR, plus OptiScaler, OpenXR CAS and VR Performance Toolkit.
* **Modding page:** if there is something new, it shows for example "v0.1.6 → v0.1.7" with the button "⬆ Update". "What's new?" in the window of the mod shows the changes.
* **One window for everything:** the number next to "Games" in the sidebar now counts mods and Proton together. One click updates all or only the selected ones.
* **Can be turned off** with "Check for tool, mod and app updates" in the settings.


### 🚀 v2.0.0 — 2026-12-26

#### 🇩🇪 Deutsch

**Die erste Version in Rust.** Sie ersetzt die Python-Version 1.x.

* **Wechsel von Version 1:** Aktualisiere wie gewohnt (AUR, Curl-Befehl oder Update-Knopf). Beim ersten Start fragt die App, ob sie deine Einstellungen und Programme übernehmen soll. Die alten Dateien bleiben liegen.
* **Neu im Games-Tab:** Suche, Favoriten, „Alles optimieren“, mehrere Sicherungen pro Spiel und die Seite „Modding“, zum Beispiel für Beat Saber, Portal 2 und Cyberpunk 2077.
* **Neu im Dashboard:** VR Mirror für Livestreams, automatisches Umschalten von Mikrofon und Ton, alte Headsets entkoppeln.
* **Neu im Controls-Tab:** Drehen mit dem Stick, eigene Controller-Bilder. xrBinder und XR HOTAS kommen fertig gebaut.
* **Neu im Tools-Tab:** eigene Programme hinzufügen, alle Updates auf einmal, .deb-Pakete.
* **Neu für alles:** 16 Designs, Profile mit Schloss, Tray-Icon, Terminal-Befehle `yc-…`, Feedback direkt aus der App.
* **Mehr Systeme:** Gentoo, Bazzite, Silverblue und Kinoite; WiVRn ohne Flatpak auf Debian 13 und LMDE 7.
* **Anders als vorher:** Eine Paketverwaltung für alles statt einer Auswahl pro Komponente. Auflösung, Bitrate und Codec stellst du in der Brille ein (seit WiVRn 25.12).
* **Nicht mehr dabei:** Shelly, VRCVideoCacher und der Advanced Mode.

#### 🇬🇧 English

**The first version in Rust.** It replaces the Python version 1.x.

* **Coming from version 1:** update as usual (AUR, curl command or update button). On the first start the app asks whether to take over your settings and programs. The old files stay where they are.
* **New in the Games tab:** search, favorites, "Optimize all", several backups per game and the "Modding" page, for example for Beat Saber, Portal 2 and Cyberpunk 2077.
* **New on the dashboard:** VR Mirror for live streams, microphone and sound switch automatically, unpair old headsets.
* **New in the Controls tab:** turning with the stick, your own controller pictures. xrBinder and XR HOTAS come ready-built.
* **New in the Tools tab:** add your own programs, all updates at once, .deb packages.
* **New everywhere:** 16 designs, profiles with a lock, tray icon, terminal commands `yc-…`, feedback straight from the app.
* **More systems:** Gentoo, Bazzite, Silverblue and Kinoite; WiVRn without Flatpak on Debian 13 and LMDE 7.
* **Different from before:** one package manager for everything instead of a choice per component. Resolution, bitrate and codec are set in the headset (since WiVRn 25.12).
* **No longer included:** Shelly, VRCVideoCacher and the Advanced Mode.


### 🔧 v0.1.3 — 2026-12-26 (Entwicklung / development)

#### 🇩🇪 Deutsch

* **Autostart beim Verbinden der Brille:** Ein Hintergrund-Wächter startet die Autostart-Apps, sobald die Brille verbunden ist, auch bei einem außerhalb der App gestarteten Server (Option, standardmäßig an). Stoppt der Server, werden die Apps beendet (`src/logic/autostart/watcher.rs`).
* **Neu: Apps beenden, wenn die Brille länger getrennt ist.** Ist die Brille 15 Sekunden am Stück weg, werden die Autostart-Apps beendet; beim nächsten Verbinden starten sie wieder. Kurze Verbindungsabbrüche zählen nicht. Die Statuszeile zeigt „Brille länger getrennt: Autostart-Apps wurden beendet.“
* **Neu: Name der verbundenen Brille in der Headset-Karte**, auch über WLAN (z. B. „PICO 4 HMD“). Kommt direkt von WiVRn (D-Bus `SystemName`).
* **Neu: Option „Autostart-Apps beim Trennen beenden“** (standardmäßig an) in der Karte „Autostart-Apps“. Aus = die Apps laufen beim Trennen weiter.
* **Neu: WiVRn-Server neu starten, wenn die Brille ausgeschaltet wird** (Option, standardmäßig an, nur beim von der App gestarteten Server). Die hängende alte Sitzung wird so aufgeräumt, die Autostart-Apps werden dabei beendet.
* **Autostart-Apps: ⚙-Popup pro Programm** mit Name, Befehl, Debug (im Terminal starten, Fehler sichtbar) und eigenem Kill-Befehl, der vor dem normalen Beenden läuft (für Programme wie VRCX, die sich lösen). Der Kill-Befehl steckt hinter dem Haken „Eigener Kill-Befehl“, „Vorschlag“ füllt ihn aus dem Befehl. Die Zeilen zeigen jetzt nur noch den Namen.
* **Neu: Programm-Auswahl bei „+ Programm“** mit Suche: erkennt automatisch die über den Tools-Tab installierten VR-Programme und installierte Flatpak-Apps, jeweils mit Icon. Ein Klick setzt das Programm direkt in die Liste. Dazu „Eigener Befehl / Pfad“.
* **Neu: „Auswählen …“ im ⚙-Popup** öffnet einen Datei-Dialog. `.sh`-Skripte ohne Ausführungsrecht starten automatisch über `bash`, bei anderen Dateien bietet die App an, sie ausführbar zu machen.
* **Icons in der Autostart-Liste;** in der Programm-Auswahl stehen Programme mit Icon zuerst. Auch Programme, die per Befehl hinzugefügt werden, bekommen automatisch ihr Icon (aus dem Tools-Tab, der `.desktop`-Datei oder dem System). Im ⚙-Popup lässt sich ein eigenes Icon wählen oder wieder „Automatisch“ setzen. Die Suche nutzt auch das aktuelle Icon-Theme (Breeze, Papirus …), erkennt Steam- und Flatpak-Starts und gibt schönere Namen (z. B. `VRCX.AppImage` → „VRCX“).
* **Autostart wartet beim Koppeln:** Solange das Koppel-Popup offen ist, starten keine Autostart-Apps.
* **WiVRn-Port aus der config.json:** Wer den Port in WiVRn geändert hat, wird trotzdem als verbunden erkannt (Standard 9757), und „Über USB verbinden“ leitet den Tunnel an diesen Port weiter.
* **Fix:** Die Verbindung zur Brille wurde nie erkannt, weil der Port falsch umgerechnet war (`2625` = 9765 statt `261D` = 9757). Dadurch starteten die Autostart-Apps nicht, und „verbunden (USB/WLAN)“ fehlte.
* **Fix:** „Gekoppelte Headsets“ blieb leer, wenn der Server mit der App gestartet wurde. Die Liste wird jetzt nach dem Serverstart bis zu 10 Sekunden lang erneut abgefragt.
* **Fix:** Compiler-Warnung „unused import `is_own`“ behoben.
* **Autostart mit Auslöser-Programmen (Grundlage, noch ohne Oberfläche):** Regeln wie „Brille verbunden + VRChat läuft → VRCX starten“. Bei mehreren Auslöser-Programmen müssen **alle** laufen. Endet ein Auslöser, werden die Programme der Regel nach 3 Sekunden beendet. Erkennung direkt über `/proc`, auch Proton-Spiele (`VRChat.exe`) und Steam-Spiele (`[AppId=…]`). Jede Regel beendet nur ihre eigenen Programme.
* **Neu: Regeln „VR + Programm“ mit Oberfläche.** In der Programm-Auswahl gibt es den Reiter „VR + Programm“ mit „+ Neue Regel“. Im Regel-Popup trägst du Auslöser-Programme (z. B. VRChat) und die Programme ein, die mitstarten (z. B. VRCX), dazu den Haken „Programme beenden, wenn ein Auslöser-Programm endet“. Die Regeln stehen in der Karte „Autostart-Apps“ unter der VR-Liste, mit Haken zum An-/Ausschalten, ⚙ und ✕. Ausgeschaltete oder gelöschte Regeln beenden ihre Programme sofort. Jedes Programm einer Regel hat sein eigenes ⚙ (Debug, Kill-Befehl, eigener Befehl / Pfad, Icon).
* **Programm-Auswahl:** Die Reiter heißen jetzt „Mit VR“ und „VR + Programm“, mit einer kurzen Erklärung darunter.
* **Neu: Auslöser-Auswahl.** „+ Trigger“ zeigt Steam-Spiele, installierte Programme (Tools-Tab, Flatpak, Startmenü) und laufende Programme, jeweils mit Icon, in einklappbaren Gruppen mit Suche. Proton und Steam-Runtimes werden ausgeblendet. „Eigener …“ nimmt einen Programmnamen, eine Datei oder einen Teil der Befehlszeile (z. B. `java -jar MeinTool.jar`).
* **Neu: Start-Zeiten** im ⚙ der Karte „Autostart-Apps“: Wartezeit vor dem Start (bis 300 s) und Abstand zwischen den Programmen (bis 60 s), für beide Reiter. Beispiel: VRChat läuft → 10 s → VRCX → 3 s → nächstes Programm. Ein Stopp mitten in der Wartezeit bricht den Rest ab. Standard: 5 s Wartezeit, 3 s Abstand. Einzelne Programme (z. B. WayVR) können im ⚙ auf „Sofort starten“ gestellt werden, dann ignorieren sie den Timer. Der Einstellungen-Knopf der Karte hat jetzt einen Rahmen und heißt „⚙ Einstellungen“.
* **Karte „Autostart-Apps“ neu aufgebaut:** zwei Reiter „Mit VR“ und „VR + Programm“, jedes Programm und jede Regel in einem eigenen Kasten mit Haken (an/aus), ▶ / ■ zum Testen, ⚙ und ✕. Die Optionen stecken jetzt hinter dem ⚙ neben dem Titel.
* **Neu: Programm-Auswahl zeigt alle installierten Programme.** Bei „+ Programm“ gibt es jetzt die Gruppe „Installierte Programme“ mit allem aus dem Startmenü (`.desktop`-Dateien), mit Icon. Was schon im Tools-Tab oder bei Flatpak steht, kommt nicht doppelt. Programme mit `Terminal=true` starten automatisch mit Debug.
* **Programm-Auswahl mit einklappbaren Gruppen** (wie bei den Auslösern): „VR-Programme (Tools-Tab)“, „Flatpak“ und „Installierte Programme“ mit Anzahl. Beim Öffnen sind nur die VR-Programme aufgeklappt, beim Suchen gehen die Gruppen mit Treffern auf.
* **Neu: WiVRn wird auch nach Absturz oder `kill -9` beendet.** Ein kleiner Wächter-Prozess (`yakuda-guard`) merkt, wenn die App ohne Aufräumen endet, und beendet dann Server, Autostart-Apps und eigene Kill-Befehle – wie der Server-Schalter im Dashboard. Nur aktiv, wenn „Server mit der App beenden“ an ist und der Server läuft.
* **Karte „Gekoppelte Headsets“ neu:** Jede Brille steht in einem eigenen Kasten mit farbigem Punkt (grün = verbunden, gelb = am Kabel, aber nicht bereit, grau = nicht verbunden), „WLAN“/„USB“ und den passenden Knöpfen: „Über USB verbinden“, „Trennen“, „Entkoppeln“. Die Anzahl steht im Titel.
* **Neu: „🔧 adb reparieren“** (wie in Python): Klemmt adb, erscheint unter der Brille der Grund und der Knopf. Er startet den adb-Server neu, bei fehlenden Rechten lädt er vorher die udev-Regeln neu (fragt nach dem Passwort). Die App merkt sich, mit welcher android-tools-Version es zuletzt lief, und sagt, wenn seitdem ein Update kam; eine offene MTP-Sitzung im Dateimanager wird ebenfalls erwähnt.
* **Neu: Hinweis auf veraltete Pakete** (wie Python): Ist z. B. noch das alte AUR-Paket `intiface-central` installiert, fragt die App kurz nach dem Start: „Löschen und neu installieren“, „Nur löschen“ oder „Abbrechen“. Abbrechen wird gemerkt.
* **„Zuletzt verbunden“ übersetzt:** In der Headset-Liste steht jetzt z. B. „vor 3 Tagen“ statt „3 days ago“ (DE/EN/FR).
* **Neu: Karte „OpenVR-Kompatibilität“** ganz oben im Streaming-Tab: Standard (WiVRn sucht selbst), jeder gefundene Layer (xrizer, OpenComposite, VapoR und auch jeder andere Ordner mit `vrclient.so`), eigener Pfad oder deaktiviert. Zeigt, was gerade in WiVRns Config steht, und warnt bei Ordnern ohne Bibliothek.
* **Neu: Karte „Verbindung & Bildqualität“** im Streaming-Tab (wie Python): Farbtiefe 8 / 10 Bit, „Nur TCP“, eigener Servername und Erkennung automatisch oder manuell per IP mit Port. Bei „Manuell“ zeigt die Karte, welche IP und welchen Port du im Headset einträgst, und warnt, wenn der Port nicht 9757 ist. Speichert direkt in WiVRns `config.json`.
* **Autostart-Karte:** Der Einstellungen-Knopf zeigt nur noch das ⚙ im Rahmen, ohne Wort.
* **vaapi kodiert jetzt auf der gewählten Grafikkarte:** Ist im Streaming-Tab eine Karte gewählt, schreibt die App deren Render-Node (z. B. `/dev/dri/renderD128`) als `device` in WiVRns Encoder-Einstellung, wie in Python. Sonst konnte das Kodieren auf einer anderen Karte landen als das Rendern.
* **Tool-Liste 1.3.9** (mit Python abgeglichen): Intiface Central kommt aus dem AUR jetzt als `intiface-central-bin` (das alte Paket funktioniert nicht mehr), bei VRCFaceTracking erscheint wieder der Hinweis auf die Steam-Beta `avalonia`.
* **Neu: Einstellungen mit Unter-Reitern** (wie Python): „Allgemein & Updates“ und „VR & OpenXR“, im Karteikarten-Stil (der aktive Reiter geht in den Strich darunter über).
* **Neu: VR-Backup** (wie Python): Karte „VR-Umgebung Sicherung & Wiederherstellung“ in Einstellungen → „VR & OpenXR“ mit 💾 Sichern, ↺ Wiederherstellen und ⬇ GitHub-Sync. Gibt es schon eine VR-Umgebung, aber noch kein Backup, legt die App beim Start selbst eins an. Wiederherstellen passt fremde Bibliothekspfade an dieses System an; System-Ordner werden nur angefasst (mit Passwort), wenn das Backup von genau diesem System stammt.
* **Neu: Tray** in Einstellungen → „Fenster & Tray“: Minimieren in den Tray, Schließen-Knopf minimiert in den Tray (Beenden über das Tray-Menü), minimiert starten. Im Tray-Menü: Fenster zeigen/verstecken, WiVRn-Server starten/stoppen, Beenden. Ohne Tray (z. B. GNOME ohne AppIndicator-Erweiterung) sind die Schalter ausgegraut.
* **Fix:** Im Englischen fehlte der Text für das Befehlsfeld im Autostart (der Schlüssel `dashboard_autostart_cmd` stand doppelt drin).
* **Neu: Games-Tab** mit deinen installierten VR-Spielen als Kacheln mit Cover, Suche und „⟳ Spiele scannen“. Erkannt über Steams VR-Kennzeichnung, sonst über OpenVR-/OpenXR-Dateien im Spielordner. Beim Drüberfahren startet ▶ das Spiel über Steam. Tools wie VRCFaceTracking stehen nur im Tools-Tab.
* **Neu: Spiel-Einstellungen** („⚙ Einstellungen“ auf der Kachel): Proton-Version wählen und Startparameter setzen, direkt in Steam. Vorhandene Parameter bleiben erhalten. Läuft Steam, fragt die App vorher, ob sie es beenden darf, und startet es danach wieder.
* **Neu: Startparameter pro Spiel** (VRChat, Beat Saber, Dead Space, Wanderer) mit ★ Empfehlungen, dazu GameMode direkt installieren, wenn es fehlt.
* **Neu: VRChat-Extras:** Cache-Größe, Bilder-Fix, Bilderordner öffnen und ein erweiterter Videoplayer-Check. Sicherungen lassen sich jetzt per 📂 öffnen.
* **Neu: Favoriten und eigene Spiele:** Stern vor dem Namen setzt ein Spiel nach oben. „+ Spiel hinzufügen“ holt fehlende Steam-Spiele, eigene Programme und Windows-Spiele in den Games-Tab.
* **Neu: Spiele optimieren:** ein Klick setzt empfohlenes Proton und Startparameter, einzeln oder mit „Alles optimieren“ für alle Spiele. Dazu Spiele ausblenden und fehlende Cover automatisch laden.
* **Neu: Reiter „Modding“ im Games-Tab** für Beat Saber (BSManager), Dead Space, Jedi Academy, Jedi Outcast und X4: Mod-Werkzeuge installieren und starten, Mods Schritt für Schritt einrichten.
* **Neu: Sicherungen für gemoddete Spiele:** automatisch vor dem Mod, dazu eigene. „Mod entfernen“ stellt das Spiel wieder so her wie vorher. Bei Beat Saber sind auch Punkte und Playlists aus BSManager dabei.
* **Neu im Reiter „Modding“:** Filter (Alle, Installiert, Nicht installiert), Kaon als eigene Karte, ⓘ mit Autor und Webseite. Kaon bekommt sein Icon in der Taskleiste.
* **Neu: VR-Mods direkt einrichten** für Portal 2, Left 4 Dead 2 und Cyberpunk 2077: Proton, Startparameter und Download vom Autor, mit Sicherung vorher, Aktualisieren und Entfernen. Bei Cyberpunk aktualisiert die App auch die alte Microsoft-C++-Laufzeit, mit der der Mod abstürzt.
* **Reiter „Modding“:** Auch nicht installierte Spiele wie X4: Foundations haben jetzt ein Cover.
* **Neu: Übersicht aller Sicherungen** („⚙ Sicherungen“ rechts neben „Games“ und „Modding“): alle Sicherungen pro Spiel, auch von gelöschten Spielen, einzeln oder zusammen löschbar.
* **⚙ bei gemoddeten Spielen im Games-Tab** zeigt jetzt Proton, Sicherungen und Startparameter wie bei jedem Spiel, dazu „Mod verwalten …“. GameMode geht auch bei Jedi Academy und Jedi Outcast. Neu für Cyberpunk 2077 mit Proton-CachyOS: Schalter für OptiScaler.
* **Autostart:** Programme mit dem Haken „Abstand ignorieren“ (z. B. WayVR) starten jetzt zusammen mit dem ersten Programm, nicht mehr davor.
* **Cyberpunk 2077:** Nach der Installation des Mods erklärt ein Pop-up, wie du das VR-Menü auf den Grip legst (schont den Stick) und wie beim Streamen nur ein Auge auf dem Monitor zu sehen ist. Umstellen tust du es selbst im Launcher des Mods.
* **Eigene Einträge für Spiele, Mods und Tools:** Startparameter, Proton-Empfehlungen und Mods stehen jetzt in `games.json`, `modding.json` und `tools.json` (`assets/config/`). Eigene Dateien mit demselben Namen in `~/.config/yakuda-connect-rust/config/` ergänzen oder ersetzen Einträge. Die bisherige eigene `tools.json` gilt weiter.
* **Neu: Warnung vor dem Spielstart**, wenn die OpenVR-Einstellung nicht zu WiVRn passt und das Spiel deshalb nur flach auf dem Monitor laufen würde.
* **Neu: Zusätze** im ⚙ eines Spiels: OpenXR CAS (schärferes Bild), VR Performance Toolkit (mehr FPS) und OptiScaler per Knopf installieren und wieder entfernen. Sie erscheinen nur, wo sie passen, und nie bei Spielen mit Anti-Cheat.
* **Automatische Sicherungen abschaltbar** („⚙ Automatik“ in der Übersicht): beim Optimieren, beim Proton-Wechsel und im Reiter „Modding“.
* **Mod-Fenster:** Proton-Version und Startparameter direkt dort ändern; jede Sicherung hat Ordner- und Löschen-Knopf.
* **Neu: Mod-Programme deinstallieren** (BSManager, JKXRL, X4VRMOD) über ⚙ im Reiter „Modding“.
* **Neu: Filter im Games-Tab** (Alle, Favoriten, VR-Spiele, Mit Mods) und „MOD“-Schild auf dem Cover.
* **Neu: fertige Arch-Pakete aus GitHub-Releases** lassen sich installieren (`pacman -U`).
* **Neu: Warnung bei älterem Proton:** Passt die Proton-Umgebung eines Spiels nicht zur gewählten älteren Version, warnt die App und kann die Umgebung neu anlegen.
* **Neu: Fenster „Proton-Version geändert“** nach dem Optimieren und nach großen Proton-Updates: zeigt die betroffenen Spiele und wie man Einstellungen zurückholt.
* **Neu: Alte Sicherungen werden automatisch gelöscht** (älter als 30 Tage, abschaltbar). Die 2 neuesten pro Spiel, von Hand angelegte und „Vor dem Mod“ bleiben immer.
* **Neu: Frage nach Sicherungen gelöschter Spiele** beim Start der App: löschen, behalten oder nicht mehr fragen (abschaltbar).
* **Fix:** Die Empfehlung „Proton-RTSP Latest“ konnte ein altes Systempaket nehmen, VRChat stürzte dann ab. Jetzt zählt der neueste Bau.
* **Neu: Sicherungen pro Spiel:** Einstellungen und Spielstände aus der Proton-Umgebung sichern, zurückspielen und löschen, auch automatisch vor einem Proton-Wechsel. Registry-Einstellungen (z. B. von VRChat) sind dabei.
* **Neu: Proton-Empfehlungen** pro Spiel (★ oben in der Liste), dazu Proton direkt installieren und aktualisieren. „⬆“ bei „Games“ in der Seitenleiste zeigt Updates.
* **Neu: Proton-Umgebung löschen** mit Erklärung und Sicherung vorher.
* **Fix:** WayVR mit „Sofort starten“ startete beim Verbinden der Brille manchmal nicht, weil die VR-Sitzung noch nicht bereit war. Beendet es sich in den ersten 10 Sekunden wieder, startet die App es nach 4 Sekunden erneut, bis zu 6-mal (`src/logic/autostart/watcher.rs`).
* **Fix:** Spiele und Cover werden auch mit Steams neuem Zwischenspeicher gefunden (Ordner `appcache/appinfo` statt `appinfo.vdf`). Mod-Installer laufen auch mit älteren Protontricks-Versionen, die daran abstürzen.
* **Neu: Controls-Tab, erster Teil (nur zum Anschauen):** Spiel, Controller und Belegung wählen und beide Controller mit Karten und Linien ansehen. Spiele mit Action-Datei werden automatisch gefunden, auch in der Proton-Umgebung, sonst lässt sich die Datei von Hand wählen.
* **Neu: xrBinder und XR HOTAS im Installations-Tab**, beide optional und schon angehakt. Ohne xrBinder ist der Controls-Tab gesperrt und zeigt einen großen Knopf zum Installieren. Ein schon von der Python-Version gebautes xrBinder wird weiterbenutzt.
* **Controls-Tab erkennt gemoddete Spiele** wie Cyberpunk 2077 und zeigt sie mit „MOD“.
* **Controls-Tab: Tasten bearbeiten.** Ein Klick auf eine Taste öffnet das Fenster mit Art, Aktionen und Feineinstellung. Gespeichert wird für xrizer, VapoR oder OpenComposite, die alte Datei wird vorher gesichert. Bei ungespeicherten Änderungen fragt die App nach.
* **Controls-Tab: Spielauswahl mit Suchzeile.**
* **Controls-Tab:** Die Spielliste zeigt jetzt „OpenVR“ oder „OpenXR“, sobald die Tasten bekannt sind.
* **Controls-Tab: Deadzone** für linken, rechten oder beide Sticks, pro Spiel, auch für VRChat. Dazu eine Deadzone für Lighthouse-Controller wie die Index. Ist Lighthouse-Tracking aus, fragt die App und schaltet es auf Wunsch gleich mit ein.
* **Controls-Tab: Drehen mit dem Stick.** Du kannst dich mit dem rechten Stick drehen, auch in Spielen, die das nicht können. Weich oder in Schritten, pro Spiel. Grundlage ist vrturner von Patola (GPL-3.0-or-later).
* **Controls-Tab: neuer Reiter „Werkzeuge“.** XR HOTAS starten und beenden, xrBinder neu bauen, Diagnose-Log öffnen und ein doppeltes xrBinder aufräumen.
* **Controls-Tab im Vollbild:** Karten lassen sich in eine zweite Spalte ganz außen ziehen.
* **Behoben:** Im Controls-Tab liefen die Linien der Controller teilweise über offene Fenster. Dafür ist Slint jetzt Version 1.19.1.
* **Controls-Tab: OpenXR- und alte Spiele.** Spiele ohne Action-Datei (Cyberpunk 2077, Wanderer, Gal*Gun 2 …) haben jetzt dieselbe Ansicht. Die App liest die Tasten von selbst aus, während das Spiel läuft, und übernimmt Änderungen sofort, wenn das sicher ist. Dazu „Vorlage verwenden“ und „Kippen = Drücken“. Umbelegungen aus der Python-Version bleiben erhalten.
* **Controls-Tab: eigene Anordnung und Profile.** Karten und Controller lassen sich verschieben, Rechtsklick klappt eine Karte zu, „Aufgeräumt“ alle. Eigene Controller-Bilder mit verschiebbaren Punkten (✎). Profile merken sich Belegung und Anordnung pro Spiel.
* **Controls-Tab: Posen, Handskelett, Vibration und Tastenkombinationen** ansehen, ändern, hinzufügen und löschen.
* **Neu: Performance-Setup** in Einstellungen → „VR & OpenXR“: Firewall, Netzpuffer, OpenXR, Echtzeit-Rechte und VR-Priorität mit einem Klick und einer Passwortabfrage. Jeder Schritt zeigt, ob er offen oder eingerichtet ist, und bei Fehlern den Grund. Auf normalem Arch installiert der Knopf fehlende Pakete für die VR-Priorität gleich mit. Echtzeit-Rechte gehen auch auf Fedora, Debian und Gentoo (noch nicht auf echten Systemen getestet). Bei der Firewall zählt nur eine Regel mit dem Namen „wivrn“.
* **Neu: WLAN-Energiesparen dauerhaft aus- und einschalten**, gegen Ruckler im Stream. Im Performance-Setup erscheint es nur, wenn der PC am WLAN hängt.
* **Neu: OpenXR-Runtime umschalten** zwischen WiVRn und SteamVR, z. B. wenn du die Brille wechselst. Deine OpenVR-Einstellung wird gemerkt und kommt mit WiVRn zurück.
* **Neu: WayVR-Design von cubee-cb** installieren und wieder löschen, mit Sicherung vorher. Fehlt WayVR, installiert die App es auf Wunsch mit. Ein Klick auf das Bild zeigt es groß.
* **VR-Backup:** Die letzten zwei Backups bleiben erhalten, beim Wiederherstellen wählst du eins aus.
* **Einstellungen-Tab:** Der Inhalt lässt sich jetzt scrollen.
* **Neu: Reiter „Audio“ in den Einstellungen.** Standard-Mikrofon sofort setzen und zurücksetzen. Dazu wählst du, welches Mikrofon und welcher Ton gelten, sobald die Brille verbunden ist. Beim Trennen geht es auf Wunsch zurück auf den PC.
* **Neu: Knopf „VR Mirror“** in der Headset-Karte: zeigt in einem Fenster, was du in VR siehst, z. B. für Livestreams. Braucht LinuxVR-ViewShot ab 1.2.9 und dessen VR-Layer. Fehlt etwas, ist der Knopf grau und zeigt beim Klick, was zu tun ist. ViewShot lässt sich dort direkt installieren: auf Arch per paru oder yay, sonst als AppImage. Ohne ViewShot lässt sich der Knopf ausblenden. Klappt mit Vulkan-Spielen.
* **Neu: Knopf „Beheben“ beim WiVRn-Server.** Stoppt der Server mit einem bekannten Fehler, nennt die App den Grund und bietet an, ihn zu beheben: WiVRn nach einem System-Update neu bauen, ein Programm auf dem Port beenden, den Encoder auf „Automatisch“ stellen oder 10-Bit ausschalten. Neue Fehler lassen sich in `known_errors.json` ergänzen.
* **Neu: Reiter „Design“ in den Einstellungen.** 16 Themen: 8 schlichte und 8 Spielwelten mit eigenem Bild, darunter Cyberpunk. Dazu eigene Farben, eigenes Hintergrundbild und die Deckkraft der Karten. Im Controls-Tab nehmen auch die Controller-Bilder und die belegten Aktionen die Farben an. Das Steam-Logo auf den Touch- und Focus-3-Bildern ist entfernt, der rechte Controller zeigt jetzt A und B statt X und Y.
* **Neu: Karte „Community & Updates“** mit Discord, Ko-fi, Changelog, Highlights und einer Tour durch die App.
* **Neu: Karte „Diagnose & Log“:** Log öffnen und kopieren, Diagnose kopieren, Bericht speichern. Benutzername und Home-Pfad werden dabei entfernt.
* **Neu: App-Profile.** Ein Profil merkt sich alle Einstellungen der App: Autostart, Design, Audio, Favoriten, eigene Spiele, OpenXR-Belegungen und mehr. Wechseln unten links in der Seitenleiste; umbenennen, kopieren, exportieren und importieren in den Einstellungen.
* **Neu: „App zurücksetzen“** in Einstellungen → „Allgemein & Updates“. Auf Wunsch wird der jetzige Stand vorher als Profil gesichert.
* **Neu: Einrichtung beim ersten Start.** Ein Fenster führt durch alles: Einstellungen der Python-Version übernehmen, Performance-Setup, WayVR und zum Schluss die Tour. Jeder Schritt lässt sich überspringen. Auf Fedora, Debian und anderen noch wenig getesteten Distributionen ist das Performance-Setup optional, dort gibt es „Nur Firewall“. Wiederholen geht in Einstellungen → „Community & Updates“.
* **Neu: Frage zu xrizer.** Ist xrizer installiert, aber nicht in Benutzung, fragt die App einmal, ob sie umstellen soll.
* **Linux Mint und Ubuntu:** Gibt es WiVRn als Paket für dein System (Mint 27, Ubuntu 26.04), ist jetzt „apt“ statt Flatpak vorausgewählt. OpenComposite wird mitinstalliert und für den ersten VR-Start eingestellt.
* **Fix:** Tools, die mit Rust gebaut werden (obah, XR HOTAS), scheiterten, wenn `rustup` da war, aber noch kein Rust.
* **Neu: obah, XR HOTAS und xrBinder als fertige Dateien.** Die App lädt sie aus `yakuda-stack/vr-tools-builds`, prüft die Prüfsumme und ob sie zum System passen. Auf dem eigenen PC gebaut wird nur noch, wenn das nicht klappt. XR HOTAS bringt die OpenXR-Bibliothek mit und wird damit auch auf SteamOS angeboten.
* **Controls-Tab:** XR HOTAS startet erst, wenn die Brille verbunden ist. Vorher sagt die App das, statt ein Terminal mit Fehlern zu öffnen.
* **Neu: „Rechte beheben“ bei XR HOTAS.** Ist Steam als Flatpak installiert, fehlt oft das Recht, einen Joystick anzulegen. Ein Klick setzt es.
* **Neu: WiVRn nativ auf Debian 13 und LMDE 7.** „apt“ ist dort vorausgewählt und lädt das fertige Paket aus `yakuda-stack/wivrn-builds`. Neue Versionen zeigt die App als Update an.
* **Fix:** Linux Mint 27: Das neue Terminal Velocitty wird erkannt. Vorher startete die Installation dort nicht.
* **Fix:** Ubuntu/Mint: Der WiVRn-Server startet nach der Installation nicht mehr bei jedem Anmelden von selbst.
* **Fix:** Fedora: Nach der Installation wird jetzt wie auf Ubuntu/Mint zuerst OpenComposite benutzt. Die Frage nach xrizer kommt auf jeder Distro erst nach dem dritten VR-Start.
* **Fix:** Bazzite, Silverblue und Kinoite: Die App bietet jetzt Flatpak an statt dnf, das dort nicht installieren kann.
* **Fix:** WiVRn als Flatpak: Von SteamVR kannst du jetzt wieder auf WiVRn umstellen, und im Performance-Setup steht bei OpenXR nicht mehr „nicht als Paket gefunden“.
* **Neu:** Nach dem Entfernen von WiVRn fragt die App, ob deine Spiele über SteamVR laufen sollen (nur wenn SteamVR installiert ist). Der alte WiVRn-Eintrag bleibt nicht mehr liegen.
* **Neu:** xrBinder und XR HOTAS zeigen im Installation-Tab ihre Version und lassen sich dort mit „Aktualisieren“ auf den neuesten Stand bringen.
* **Neu: Terminal auswählen** (Einstellungen → Erweitert): Favorit wählen, eigenes Terminal hinzufügen und testen.
* **Einrichtung:** „Weiter“ richtet jetzt alles auf einmal ein (Firewall, Netzpuffer, OpenXR), Echtzeit-Rechte nur mit Haken.
* **Fix:** „Alle Komponenten entfernen“ entfernt jetzt auch xrBinder und XR HOTAS.
* **Einrichtung:** WayVR kommt nach der Installation in den Autostart (Haken ist schon gesetzt, lässt sich abwählen).
* **Fix:** Fehlen in der Einrichtung nur noch die freiwilligen Echtzeit-Rechte und der Haken ist aus, steht dort jetzt „Weiter“. Der Knopf „Alles einrichten“ tat dann nichts.
* **Fix:** Das Programm hat jetzt ein Icon in der Taskleiste (X11, z. B. Linux Mint).
* **Fix:** Startmenü-Einträge von Terminal-Programmen (z. B. obah) öffnen jetzt ein Terminal.
* **Einstellungen übersichtlicher:** „Allgemein & Updates“ hat weniger Karten und eine neue Reihenfolge. „Profile“ und „Fenster, Tray & Tools“ lassen sich ein- und ausklappen, die App merkt sich das.
* **Fix:** Ein Profil nimmt nur noch Bilder mit, die die App wirklich benutzt. Vorher kam alles mit, was in ihren Bilderordnern lag.
* **Autostart-Icons:** Große Bilder werden beim Auswählen verkleinert.
* **Fix:** XR HOTAS steht im Controls-Tab nicht mehr als Spiel in der Liste.
* **Steam als Flatpak:** Die App richtet xrBinder jetzt auch dort ein. Vorher haben die Spiele es nie geladen.
* **Neu: „Steam freigeben“** im Installations-Tab: Sind Steam und WiVRn als Flatpak installiert, gibt ein Klick Steam den nötigen Lesezugriff auf WiVRn. Ohne Passwort.
* **Update-Fenster im Tools-Tab** zeigt jetzt die alte und die neue Version.
* **Tools-Tab:** Bei extern installierten AppImages steht jetzt, warum es keine Updates gibt, mit dem Knopf „Updates einschalten“.
* **Fix:** Alcom, android-tools und OSC Leash als AppImage bekommen jetzt neue Versionen von GitHub. Vorher blieben sie auf der Version stehen, die in der Tool-Liste stand.
* **Fix:** Unter Wayland zeigt das Fenster jetzt das Icon der App statt des Wayland-Zeichens.
* **Fix:** Der Installations-Tab lässt sich scrollen, wenn alles aufgeklappt ist.
* **Tools-Tab:** gleiche Reiter wie in Games, Controls und Einstellungen.
* **Karten zum Einklappen:** „Verbindung & Bildqualität“, „Performance-Setup“, „Themes“ und „Sprache & Darstellung“. Die App merkt sich den Zustand.
* **Einstellungen:** neue Karte „Einrichtung“ mit Tour, Einrichtung und „Alte Einstellungen übernehmen“.
* **WiVRn-APK installieren:** Vorher erinnert ein Fenster daran, die WiVRn-App auf der Brille zu beenden.
* **Neu: Terminal-Befehle** wie in der alten Version: Server an/aus, OpenVR, Encoder, Grafikkarte, Kopplung, Autostart und Proton-Reste ohne Oberfläche. Groß- und Kleinschreibung ist egal (`yc-gpu` = `YC-GPU`). Einrichten in Einstellungen → Erweitert. Der Server läuft weiter, wenn das Terminal zugeht, und die Autostart-Programme starten auch ohne offene App.
* **Neu: Programmliste von GitHub.** Neue Programme und Korrekturen im Tools-Tab kommen ohne App-Update. Die Einrichtung fragt vorher, ohne Zustimmung lädt die App nichts. Änderbar in Einstellungen → Fenster, Tray & Tools.
* **Neu: Alte Headsets automatisch entkoppeln.** Headsets, die sich 60 Tage nicht verbunden haben (z. B. von Gästen), verschwinden aus der Liste. Dein zuletzt benutztes bleibt immer. Zeit einstellbar oder abschaltbar in Einstellungen → VR & OpenXR.
* **Neu: Programm hinzufügen.** Im Tools-Tab kannst du eigene Programme eintragen: Link von GitHub, AUR oder Flathub einfügen oder eine Datei vom PC wählen. Mit „Hinzufügen und einreichen“ schlägst du es gleichzeitig für die Liste aller Nutzer vor.
* **Games:** Jedes Spiel zeigt jetzt, ob es getestet ist. Im ⚙ kannst du deine Einstellungen einreichen, mit Bewertung, Notiz und Kontakt.
* **Neu: Updates für die App selbst.** Das Dashboard zeigt oben rechts die Version und einen Knopf, sobald es eine neue gibt. AppImage und AUR aktualisieren sich mit einem Klick. Mit dem Ein-Zeilen-Befehl installiert oder selbst gebaut: Das Update läuft im Terminal und lädt das fertige Programm.
* **Neu: Proton-Reste aufräumen.** Im Games-Tab siehst du, was gelöschte Spiele auf der Platte liegen lassen, und löschst es mit ein paar Klicks. Spielstände werden vorher gesichert.
* **Neu: OSCQuery einschalten** für OSCLeash und OscGoesBrrr, in Einstellungen → VR & OpenXR.
* **Neu: An yakuda schreiben.** Feedback, Wünsche und Fehler direkt aus der App senden, bei Fehlern auf Wunsch mit Diagnose und Log.
* **Dashboard:** Die Karten oben sind niedriger, „VR Mirror“ steht neben „Über USB verbinden“, der PICO-Tipp steckt im ⓘ.
* **Modding:** Eigene Mods verlinken und auf Wunsch gleich für alle einreichen.
* **Spiele- und Mod-Liste** kommen jetzt auch von GitHub, mit derselben Zustimmung wie die Programmliste.
* **Tools-Tab:** Programme, die eine neuere App-Version brauchen, werden ausgeblendet (Feld `app_version`).
* **Einstellungen sortiert:** Community & Updates, Einrichtung, Sprache & Darstellung, Profile, Fenster & Tray, Diagnose, App zurücksetzen.
* **Neu: Profile abschließen.** Mit dem Schloss in Einstellungen → Profile lässt sich nichts mehr ändern, installieren oder aktualisieren. Server, Brille, Spiele, Programme und der Profilwechsel gehen weiter.
* **Neu: Programme der alten Version übernehmen.** Die App findet, was Yakuda Connect 1.x installiert hat, und übernimmt es auf Wunsch samt Version. Danach kommen dafür wieder Updates.

#### 🇬🇧 English

* **Autostart when the headset connects:** a background watcher starts the autostart apps as soon as the headset is connected, also with a server started outside the app (option, on by default). When the server stops, the apps are closed (`src/logic/autostart/watcher.rs`).
* **New: close the apps when the headset stays disconnected.** If the headset is gone for 15 seconds in a row, the autostart apps are closed; they start again on the next connect. Short drop-outs don't count. The status line shows "Headset disconnected for a while: autostart apps closed."
* **New: name of the connected headset in the Headset card**, also over Wi-Fi (e.g. "PICO 4 HMD"). Comes straight from WiVRn (D-Bus `SystemName`).
* **New: option "Close autostart apps on disconnect"** (on by default) in the "Autostart apps" card. Off = the apps keep running when the headset disconnects.
* **New: restart the WiVRn server when the headset is switched off** (option, on by default, only for a server started by the app). This clears the stuck old session; the autostart apps are closed along the way.
* **Autostart apps: ⚙ popup per program** with name, command, Debug (start in a terminal, errors visible) and an own kill command that runs before the normal stop (for programs like VRCX that detach). The kill command sits behind the tick box "Custom kill command", "Suggest" fills it from the command. Rows now only show the name.
* **New: program picker on "+ Program"** with search: automatically finds the VR programs installed via the Tools tab and installed Flatpak apps, each with an icon. One click adds the program to the list. Plus "Custom command / path".
* **New: "Browse …" in the ⚙ popup** opens a file dialog. `.sh` scripts without the execute bit start through `bash` automatically; for other files the app offers to make them executable.
* **Icons in the autostart list;** in the program picker, programs with an icon come first. Programs added by command get their icon automatically too (from the Tools tab, the `.desktop` file or the system). In the ⚙ popup you can choose your own icon or go back to "Automatic". The search also uses the current icon theme (Breeze, Papirus …), detects Steam and Flatpak starts and gives nicer names (e.g. `VRCX.AppImage` → "VRCX").
* **Autostart waits while pairing:** while the pairing popup is open, no autostart apps start.
* **WiVRn port from config.json:** a changed port in WiVRn is still detected as connected (default 9757), and "Connect via USB" forwards the tunnel to that port.
* **Fix:** the headset connection was never detected because the port was converted wrongly (`2625` = 9765 instead of `261D` = 9757). Because of that the autostart apps did not start and "connected (USB/Wi-Fi)" was missing.
* **Fix:** "Paired headsets" stayed empty when the server was started together with the app. The list is now asked again for up to 10 seconds after the server starts.
* **Fix:** compiler warning "unused import `is_own`" fixed.

---
* **Autostart with trigger programs (groundwork, no UI yet):** rules like "headset connected + VRChat running → start VRCX". With several trigger programs, **all** of them must be running. When a trigger ends, the rule's programs are closed after 3 seconds. Detection straight from `/proc`, also Proton games (`VRChat.exe`) and Steam games (`[AppId=…]`). Each rule only closes its own programs.
* **New: "VR + program" rules with UI.** The program picker has a "VR + program" tab with "+ New rule". In the rule popup you enter trigger programs (e.g. VRChat) and the programs that start along (e.g. VRCX), plus the tick box "Close the programs when a trigger program ends". The rules show in the "Autostart apps" card below the VR list, with a tick box to switch them on/off, ⚙ and ✕. Switched-off or deleted rules close their programs right away. Each program in a rule has its own ⚙ (Debug, kill command, own command / path, icon).
* **Program picker:** the tabs are now called "With VR" and "VR + program", with a short explanation below.
* **New: trigger picker.** "+ Trigger" shows Steam games, installed programs (Tools tab, Flatpak, start menu) and running programs, each with an icon, in collapsible groups with search. Proton and Steam runtimes are hidden. "Custom …" takes a program name, a file or part of the command line (e.g. `java -jar MyTool.jar`).
* **New: start timing** in the ⚙ of the "Autostart apps" card: wait before starting (up to 300 s) and gap between programs (up to 60 s), for both tabs. Example: VRChat running → 10 s → VRCX → 3 s → next program. Stopping during the wait cancels the rest. Default: 5 s wait, 3 s gap. Single programs (e.g. WayVR) can be set to "Start right away" in their ⚙ and then ignore the timer. The card's settings button now has a frame and reads "⚙ Settings".
* **"Autostart apps" card rebuilt:** two tabs "With VR" and "VR + program", every program and rule in its own box with a tick box (on/off), ▶ / ■ for testing, ⚙ and ✕. The options now sit behind the ⚙ next to the title.
* **New: the program picker shows all installed programs.** "+ Program" now has the group "Installed programs" with everything from the start menu (`.desktop` files), with icons. Programs already listed from the Tools tab or Flatpak are not shown twice. Programs with `Terminal=true` start with Debug automatically.
* **Program picker with collapsible groups** (like the trigger picker): "VR programs (Tools tab)", "Flatpak" and "Installed programs" with counts. When opened only the VR programs are expanded; while searching, groups with matches open.
* **New: WiVRn is also stopped after a crash or `kill -9`.** A small guard process (`yakuda-guard`) notices when the app ends without cleaning up and then stops the server, autostart apps and own kill commands – just like the server switch in the Dashboard. Only active when "Stop server with app" is on and the server is running.
* **New "Paired headsets" card:** every headset sits in its own box with a coloured dot (green = connected, yellow = on the cable but not ready, grey = not connected), "Wi-Fi"/"USB" and the matching buttons: "Connect via USB", "Disconnect", "Unpair". The count is in the title.
* **New: "🔧 Repair adb"** (like in Python): when adb is stuck, the reason and the button show up below the headset. It restarts the adb server; with missing permissions it first reloads the udev rules (asks for your password). The app remembers which android-tools version last worked and tells you if it was updated since; an open MTP session in the file manager is mentioned too.
* **New: notice about outdated packages** (like Python): if e.g. the old AUR package `intiface-central` is still installed, the app asks shortly after start: "Remove and install new", "Only remove" or "Cancel". Cancel is remembered.
* **"Last connected" translated:** the headset list now shows e.g. "vor 3 Tagen" instead of "3 days ago" (DE/EN/FR).
* **New: "OpenVR compatibility" card** at the top of the Streaming tab: Default (WiVRn searches by itself), every layer found (xrizer, OpenComposite, VapoR and any other folder with `vrclient.so`), custom path or disabled. Shows what is currently in WiVRn's config and warns about folders without the library.
* **New: "Connection & picture quality" card** in the Streaming tab (like Python): colour depth 8 / 10 bit, "TCP only", own server name and discovery automatic or manual by IP with port. With "Manual" the card shows which IP and port to enter in the headset and warns when the port is not 9757. Saves straight into WiVRn's `config.json`.
* **Autostart card:** the settings button now only shows the ⚙ in its frame, without the word.
* **vaapi now encodes on the chosen graphics card:** when a card is picked in the Streaming tab, the app writes its render node (e.g. `/dev/dri/renderD128`) as `device` into WiVRn's encoder setting, like Python. Before, encoding could end up on a different card than rendering.
* **Tool list 1.3.9** (synced with Python): Intiface Central now comes from the AUR as `intiface-central-bin` (the old package no longer works); VRCFaceTracking shows the hint about the Steam beta `avalonia` again.
* **New: Settings with sub-tabs** (like Python): "General & Updates" and "VR & OpenXR", in folder-tab style (the active tab merges into the line below).
* **New: VR backup** (like Python): card "VR environment backup & restore" in Settings → "VR & OpenXR" with 💾 Back up, ↺ Restore and ⬇ GitHub sync. If a VR environment exists but no backup yet, the app creates one by itself at start. Restore adapts foreign library paths to this system; system folders are only touched (with password) when the backup comes from this exact system.
* **New: tray** in Settings → "Window & tray": minimize to tray, close button minimizes to tray (quit from the tray menu), start minimized. The tray menu can show/hide the window, start/stop the WiVRn server and quit. Without a tray (e.g. GNOME without the AppIndicator extension) the switches are greyed out.
* **Fix:** the English text for the autostart command field was missing (the key `dashboard_autostart_cmd` existed twice).
* **New: Games tab** with your installed VR games as tiles with cover, search and "⟳ Scan games". Detected through Steam's VR marking, otherwise through OpenVR/OpenXR files in the game folder. Hovering shows ▶, which starts the game through Steam. Tools such as VRCFaceTracking are only listed in the Tools tab.
* **New: game settings** ("⚙ Settings" on the tile): choose the Proton version and set launch options, directly in Steam. Existing options are kept. If Steam is running, the app asks before closing it and starts it again afterwards.
* **New: launch options per game** (VRChat, Beat Saber, Dead Space, Wanderer) with ★ recommendations, plus installing GameMode directly if it is missing.
* **New: VRChat extras:** cache size, picture fix, open pictures folder and an extended video player check. Backups can now be opened with 📂.
* **New: favorites and own games:** the star in front of the name moves a game to the top. "+ Add game" brings missing Steam games, own programs and Windows games into the Games tab.
* **New: optimize games:** one click sets the recommended Proton and launch options, one by one or with "Optimize all" for every game. Also hide games and load missing covers automatically.
* **New: "Modding" page in the Games tab** for Beat Saber (BSManager), Dead Space, Jedi Academy, Jedi Outcast and X4: install and start mod tools, set up mods step by step.
* **New: backups for modded games:** automatically before the mod, plus your own. "Remove mod" puts the game back the way it was. For Beat Saber this includes scores and playlists from BSManager.
* **New in the "Modding" page:** filter (All, Installed, Not installed), Kaon as its own card, ⓘ with author and website. Kaon gets its icon in the taskbar.
* **New: set up VR mods directly** for Portal 2, Left 4 Dead 2 and Cyberpunk 2077: Proton, launch options and download from the author, with a backup first, updating and removing. For Cyberpunk the app also updates the old Microsoft C++ runtime that makes the mod crash.
* **"Modding" page:** games that are not installed, like X4: Foundations, now have a cover too.
* **New: overview of all backups** ("⚙ Backups" to the right of "Games" and "Modding"): all backups per game, also of removed games, to delete one by one or all at once.
* **⚙ of modded games in the Games tab** now shows Proton, backups and launch options like any other game, plus "Manage mod …". GameMode also works with Jedi Academy and Jedi Outcast. New for Cyberpunk 2077 with Proton-CachyOS: a switch for OptiScaler.
* **Autostart:** programs with "ignore gap" (e.g. WayVR) now start together with the first program, no longer before it.
* **Cyberpunk 2077:** after installing the mod, a popup explains how to put the VR menu on the grip (spares the stick) and how to show only one eye on the monitor when streaming. You change it yourself in the mod's launcher.
* **Own entries for games, mods and tools:** launch options, Proton recommendations and mods now live in `games.json`, `modding.json` and `tools.json` (`assets/config/`). Own files with the same name in `~/.config/yakuda-connect-rust/config/` add or replace entries. An existing own `tools.json` keeps working.
* **New: warning before starting a game** when the OpenVR setting does not fit WiVRn and the game would only run flat on the monitor.
* **New: extras** in ⚙ of a game: install and remove OpenXR CAS (sharper picture), VR Performance Toolkit (more FPS) and OptiScaler with one button. They only show where they fit and never for games with anti-cheat.
* **Automatic backups can be switched off** ("⚙ Automatic" in the overview): when optimizing, when changing Proton and in the "Modding" page.
* **Mod window:** change Proton version and launch options right there; every backup has a folder and a delete button.
* **New: uninstall mod programs** (BSManager, JKXRL, X4VRMOD) through ⚙ in the "Modding" page.
* **New: filter in the Games tab** (All, Favorites, VR games, With mods) and a "MOD" label on the cover.
* **New: ready-made Arch packages from GitHub releases** can be installed (`pacman -U`).
* **New: warning for older Proton:** if a game's Proton environment does not match the older version you picked, the app warns you and can recreate the environment.
* **New: "Proton version changed" window** after optimizing and after big Proton updates: shows the affected games and how to get settings back.
* **New: old backups are deleted automatically** (older than 30 days, can be switched off). The 2 newest per game, manual ones and "Before the mod" always stay.
* **New: question about backups of removed games** at app start: delete, keep or don't ask again (can be switched off).
* **Fix:** the recommendation "Proton-RTSP Latest" could pick an old system package, which made VRChat crash. Now the newest build counts.
* **New: backups per game:** back up, restore and delete settings and saved games from the Proton environment, also before changing Proton. Registry settings (e.g. from VRChat) are included.
* **New: Proton recommendations** per game (★ at the top of the list), plus installing and updating Proton directly. "⬆" on "Games" in the sidebar shows updates.
* **New: delete the Proton environment**, with explanation and backup first.
* **Fix:** WayVR with "start immediately" sometimes did not start when the headset connected, because the VR session was not ready yet. If it closes again within the first 10 seconds, the app starts it again after 4 seconds, up to 6 times (`src/logic/autostart/watcher.rs`).
* **Fix:** games and covers are also found with Steam's new cache (folder `appcache/appinfo` instead of `appinfo.vdf`). Mod installers also run with older Protontricks versions that crash on it.
* **New: Controls tab, first part (view only):** choose game, controller and layout and see both controllers with cards and lines. Games with an action file are found automatically, also in the Proton environment; otherwise you can choose the file by hand.
* **New: xrBinder and XR HOTAS in the Installation tab**, both optional and already ticked. Without xrBinder the Controls tab is locked and shows a big install button. An xrBinder already built by the Python version is reused.
* **Controls tab recognises modded games** such as Cyberpunk 2077 and marks them with "MOD".
* **Controls tab: edit buttons.** Clicking a button opens a window with kind, actions and fine tuning. Layouts are saved for xrizer, VapoR or OpenComposite, the old file is backed up first. The app asks before unsaved changes are lost.
* **Controls tab: game choice with a search field.**
* **Controls tab:** the game list now shows "OpenVR" or "OpenXR" once the buttons are known.
* **Controls tab: deadzone** for the left, right or both sticks, per game, also for VRChat. Plus a deadzone for Lighthouse controllers such as the Index. If Lighthouse tracking is off, the app asks and turns it on if you like.
* **Controls tab: turning with the stick.** You can turn with the right stick, even in games that cannot do it. Smooth or in steps, per game. Based on vrturner by Patola (GPL-3.0-or-later).
* **Controls tab: new "Tools" page.** Start and stop XR HOTAS, rebuild xrBinder, open the diagnostic log and clean up a second xrBinder.
* **Controls tab in full screen:** cards can be dragged into a second column on the outside.
* **Fixed:** in the Controls tab the controller lines were partly drawn over open windows. For this, Slint is now version 1.19.1.
* **Controls tab: OpenXR and old games.** Games without an action file (Cyberpunk 2077, Wanderer, Gal*Gun 2 …) now have the same view. The app reads the buttons by itself while the game runs and applies changes at once when that is safe. Plus "Use template" and "Tilt = press". Changes from the Python version are kept.
* **Controls tab: own arrangement and profiles.** Cards and controllers can be moved, a right click folds one card, "Tidy" folds all. Own controller pictures with movable dots (✎). Profiles remember layout and arrangement per game.
* **Controls tab: view, change, add and delete poses, hand skeleton, vibration and button combinations.**
* **New: performance setup** in Settings → "VR & OpenXR": firewall, network buffers, OpenXR, real-time rights and VR priority with one click and one password prompt. Every step shows whether it is open or set up and, on errors, the reason. On plain Arch the button also installs missing packages for the VR priority. Real-time rights also work on Fedora, Debian and Gentoo (not tested on real systems yet). For the firewall only a rule named "wivrn" counts.
* **New: turn Wi-Fi power saving off and on permanently**, against stutter in the stream. In the performance setup it only shows up when the PC is on Wi-Fi.
* **New: switch the OpenXR runtime** between WiVRn and SteamVR, e.g. when you change headsets. Your OpenVR setting is remembered and comes back with WiVRn.
* **New: WayVR design by cubee-cb**: install it and delete it again, with a backup first. If WayVR is missing, the app installs it too if you want. A click on the picture shows it large.
* **VR backup:** the last two backups are kept, you choose one when restoring.
* **Settings tab:** the content can be scrolled now.
* **New: "Audio" tab in the settings.** Set and reset the default microphone right away. You also choose which microphone and which sound apply once the headset is connected. On disconnect it goes back to the PC if you want.
* **New: "VR Mirror" button** in the Headset card: shows what you see in VR in a window, e.g. for live streams. Needs LinuxVR-ViewShot 1.2.9 or newer and its VR layer. If something is missing, the button is grey and a click shows what to do. ViewShot can be installed right there: with paru or yay on Arch, otherwise as an AppImage. Without ViewShot the button can be hidden. Works with Vulkan games.
* **New: "Fix" button for the WiVRn server.** If the server stops with a known error, the app names the reason and offers to fix it: rebuild WiVRn after a system update, close a program on the port, set the encoder to "Automatic" or turn off 10-bit. New errors can be added in `known_errors.json`.
* **New: "Design" tab in the settings.** 16 themes: 8 plain ones and 8 game worlds with their own picture, including cyberpunk. Plus your own colours, your own background picture and the card opacity. In the Controls tab the controller pictures and the assigned actions take on the colours too. The Steam logo on the Touch and Focus 3 pictures is gone, and the right controller now shows A and B instead of X and Y.
* **New: "Community & updates" card** with Discord, Ko-fi, changelog, highlights and a tour through the app.
* **New: "Diagnostics & log" card:** open and copy the log, copy diagnostics, save a report. Your user name and home path are removed.
* **New: app profiles.** A profile remembers all settings of the app: autostart, design, audio, favourites, your own games, OpenXR bindings and more. Switch at the bottom left of the sidebar; rename, copy, export and import in the settings.
* **New: "Reset app"** in Settings → "General & Updates". If you like, the current state is saved as a profile first.
* **New: setup on the first start.** One window guides you through everything: take over the settings of the Python version, performance setup, WayVR and the tour at the end. Every step can be skipped. On Fedora, Debian and other distributions that are not well tested yet, the performance setup is optional, there is "Firewall only". Repeat it in Settings → "Community & updates".
* **New: question about xrizer.** If xrizer is installed but not in use, the app asks once whether to switch.
* **Linux Mint and Ubuntu:** if WiVRn is available as a package for your system (Mint 27, Ubuntu 26.04), "apt" is now preselected instead of Flatpak. OpenComposite is installed too and set for the first VR start.
* **Fix:** tools built with Rust (obah, XR HOTAS) failed when `rustup` was there but no Rust yet.
* **New: obah, XR HOTAS and xrBinder as finished files.** The app downloads them from `yakuda-stack/vr-tools-builds`, checks the checksum and whether they fit the system. They are only built on your PC if that fails. XR HOTAS brings the OpenXR library along, so it is now offered on SteamOS too.
* **Controls tab:** XR HOTAS only starts once the headset is connected. Before that the app says so instead of opening a terminal with errors.
* **New: "Fix permissions" for XR HOTAS.** With Steam as a Flatpak, the right to create a joystick is often missing. One click sets it.
* **New: WiVRn natively on Debian 13 and LMDE 7.** "apt" is preselected there and downloads the finished package from `yakuda-stack/wivrn-builds`. New versions show up as an update.
* **Fix:** Linux Mint 27: the new terminal Velocitty is recognised. Before, the installation did not start there.
* **Fix:** Ubuntu/Mint: the WiVRn server no longer starts by itself at every login after the installation.
* **Fix:** Fedora: after the installation OpenComposite is used first, as on Ubuntu/Mint. On every distro the question about xrizer only comes after the third VR start.
* **Fix:** Bazzite, Silverblue and Kinoite: the app now offers Flatpak instead of dnf, which cannot install there.
* **Fix:** WiVRn as Flatpak: you can switch back from SteamVR to WiVRn, and the performance setup no longer says "package not found" for OpenXR.
* **New:** after removing WiVRn the app asks whether your games should run through SteamVR (only if SteamVR is installed). The old WiVRn entry is no longer left behind.
* **New:** xrBinder and XR HOTAS show their version in the Installation tab and can be updated there with "Update".
* **New: choose your terminal** (Settings → Advanced): pick a favourite, add your own terminal and test it.
* **Setup:** "Next" now sets up everything at once (firewall, network buffers, OpenXR), real-time rights only if ticked.
* **Fix:** "Remove all components" now removes xrBinder and XR HOTAS too.
* **Setup:** WayVR is added to autostart after the installation (already ticked, can be unticked).
* **Fix:** if only the optional realtime rights are left in the setup and the box is unticked, the button now says "Next". "Set up everything" did nothing in that case.
* **Fix:** the program now has an icon in the taskbar (X11, e.g. Linux Mint).
* **Fix:** start menu entries of terminal programs (e.g. obah) now open a terminal.
* **Clearer settings:** "General & Updates" has fewer cards and a new order. "Profiles" and "Window, tray & tools" can be folded, the app remembers it.
* **Fix:** a profile only takes pictures the app really uses. Before, everything in its picture folders came along.
* **Autostart icons:** big pictures are made smaller when you choose them.
* **Fix:** XR HOTAS is no longer listed as a game in the Controls tab.
* **Steam as a Flatpak:** the app now sets up xrBinder there too. Before, the games never loaded it.
* **New: "Allow access"** in the Installation tab: if Steam and WiVRn are installed as Flatpaks, one click gives Steam the read access to WiVRn it needs. No password.
* **Update window in the Tools tab** now shows the old and the new version.
* **Tools tab:** AppImages installed by something else now say why they get no updates, with the button "Turn on updates".
* **Fix:** Alcom, android-tools and OSC Leash as AppImage now get new versions from GitHub. Before, they stayed on the version written in the tool list.
* **Fix:** on Wayland the window now shows the icon of the app instead of the Wayland sign.
* **Fix:** the Installation tab can be scrolled when everything is unfolded.
* **Tools tab:** same tabs as in Games, Controls and Settings.
* **Cards that fold:** "Connection & picture quality", "Performance setup", "Themes" and "Language & display". The app remembers it.
* **Settings:** new card "Setup" with the tour, the setup and "Import old settings".
* **Installing the WiVRn APK:** a window first reminds you to close the WiVRn app on the headset.
* **New: terminal commands** like in the old version: server on/off, OpenVR, encoder, graphics card, pairing, autostart and Proton leftovers without the window. Upper or lower case does not matter (`yc-gpu` = `YC-GPU`). Set up in Settings → Advanced. The server keeps running when the terminal closes, and autostart programs start without the app being open.
* **New: program list from GitHub.** New programs and fixes in the Tools tab arrive without an app update. The setup asks first; without your consent the app downloads nothing. Can be changed in Settings → Window, tray & tools.
* **New: unpair old headsets automatically.** Headsets that have not connected for 60 days (e.g. from guests) leave the list. The one you used last always stays. Adjust the time or switch it off in Settings → VR & OpenXR.
* **New: add a program.** You can add your own programs in the Tools tab: paste a link from GitHub, AUR or Flathub, or choose a file on your PC. "Add and submit" also suggests it for everyone's list.
* **Games:** every game now shows whether it is tested. In the ⚙ you can submit your settings, with a rating, a note and a contact.
* **New: updates for the app itself.** The dashboard shows the version at the top right and a button as soon as there is a new one. AppImage and AUR update with one click. Installed with the one-line command or self-built: the update runs in a terminal and downloads the ready-made program.
* **New: clean up Proton leftovers.** The Games tab shows what removed games leave on your drive, and you delete it with a few clicks. Saves are backed up first.
* **New: turn on OSCQuery** for OSCLeash and OscGoesBrrr, in Settings → VR & OpenXR.
* **New: write to yakuda.** Send feedback, wishes and bugs straight from the app, bugs with diagnostics and log if you like.
* **Dashboard:** the cards at the top are lower, "VR Mirror" sits next to "Connect via USB", the PICO tip is in the ⓘ.
* **Modding:** link your own mods and, if you like, submit them for everyone.
* **Game and mod lists** now come from GitHub too, with the same consent as the program list.
* **Tools tab:** programs that need a newer app version are hidden (field `app_version`).
* **Settings sorted:** Community & updates, setup, language & look, profiles, window & tray, diagnostics, reset app.
* **New: lock profiles.** With the lock in Settings → Profiles nothing can be changed, installed or updated any more. Server, headset, games, programs and switching profiles keep working.
* **New: take over programs of the old version.** The app finds what Yakuda Connect 1.x installed and takes it over with its version if you like. After that they get updates again.

### 🔧 v0.1.2 — 2026-12-03

#### 🇩🇪 Deutsch

* **Extern installierte AppImages aktualisieren** (Schalter in den Einstellungen, standardmäßig aus): Vergleich per SHA-256 bzw. Größe mit dem neuesten Release, die Datei wird am selben Ort ersetzt.
* **Updates abschaltbar:** standardmäßig an, global in den Einstellungen oder pro Programm auf der Karte.
* **WiVRn-APK ohne `adb`:** Ein Popup installiert android-tools, danach läuft die APK-Installation weiter (ganzer Ablauf noch nicht getestet). Die android-tools-AppImage legt `adb` und `fastboot` als Links an (`extra_links`, `assets/tools.json` 1.3.7); `adb` wird auch in `~/.local/bin` gefunden.
* **Neu im Tools-Tab: native Pakete RPM (Fedora) und deb (Debian/Ubuntu/Mint)** vom GitHub-Release (`src/logic/tools/native.rs`). Download mit Prozentanzeige, Paketname wird aus der Datei gelesen, Installation per `sudo dnf install` bzw. `sudo apt-get install` im Terminal. Steht in der Methodenliste ganz vorne. Updates wie bei AppImage, Entfernen über `dnf remove` / `apt-get remove`.
* RPM für VRCX-0, SlimeVR, SpaceCal und OscGoesBrrr, deb für VRCX-0, SlimeVR und SpaceCal (`assets/tools.json` 1.3.6). SpaceCal ist damit auch auf Fedora und Debian installierbar.
* **Fix:** Bei `.rpm`/`.deb` wird jetzt die richtige Architektur gewählt (SlimeVR listet das ARM-Paket zuerst).
* **Tools-Tab erkennt jetzt auch AppImages, die andere Programme installiert haben** (Shelly, CachyOS-Paketmanager, Gear Lever, AppImageLauncher oder von Hand), z. B. `~/.local/bin/ALCOM_1.1.9-beta.0_x86_64.AppImage`. Gesucht wird in `~/.local/bin`, `~/Applications`, `~/AppImages`, `~/.local/share/AppImages` und in den Startmenü-Einträgen. Die Karte zeigt „AppImage · extern installiert“, ▶ Starten startet genau diese Datei (`src/logic/tools/external.rs`).
* **Neu im Dashboard: Karte „Autostart-Apps“** (aufklappbar) mit Programmliste, „+ Programm“, ✕ und „▶ Apps starten“ / „■ Apps beenden“ zum Testen. Jedes Programm läuft in einer eigenen Prozessgruppe, damit beim Beenden auch alles mitgeht, was es selbst gestartet hat. Die Liste liegt in `~/.config/yakuda-connect-rust/autostart.json`. Der automatische Start beim Verbinden der Brille kam am 07.12.2026 dazu.

#### 🇬🇧 English

* **Update AppImages installed elsewhere** (switch in Settings, off by default): compared by SHA-256 or size with the newest release, the file is replaced in place.
* **Updates can be switched off:** on by default, globally in Settings or per program on its card.
* **WiVRn APK without `adb`:** a popup installs android-tools, then the APK install continues (full flow not tested yet). The android-tools AppImage creates `adb` and `fastboot` links (`extra_links`, `assets/tools.json` 1.3.7); `adb` is also found in `~/.local/bin`.
* **New in the Tools tab: native packages RPM (Fedora) and deb (Debian/Ubuntu/Mint)** from the GitHub release (`src/logic/tools/native.rs`). Download with percentage, the package name is read from the file, installed with `sudo dnf install` or `sudo apt-get install` in a terminal. Listed first among the methods. Updates like AppImage, removal via `dnf remove` / `apt-get remove`.
* RPM for VRCX-0, SlimeVR, SpaceCal and OscGoesBrrr, deb for VRCX-0, SlimeVR and SpaceCal (`assets/tools.json` 1.3.6). SpaceCal can now be installed on Fedora and Debian too.
* **Fix:** for `.rpm`/`.deb` the right architecture is picked now (SlimeVR lists the ARM package first).
* **The Tools tab now also detects AppImages installed by other programs** (Shelly, CachyOS package manager, Gear Lever, AppImageLauncher or by hand), e.g. `~/.local/bin/ALCOM_1.1.9-beta.0_x86_64.AppImage`. It looks in `~/.local/bin`, `~/Applications`, `~/AppImages`, `~/.local/share/AppImages` and in the start menu entries. The card shows "AppImage · installed elsewhere", ▶ Start runs exactly that file (`src/logic/tools/external.rs`).
* **New on the Dashboard: "Autostart apps" card** (collapsible) with a program list, "+ Program", ✕ and "▶ Start apps" / "■ Stop apps" for testing. Every program runs in its own process group, so stopping it also ends everything it started itself. The list is stored in `~/.config/yakuda-connect-rust/autostart.json`. Starting automatically when the headset connects was added on 2026-12-07.

---

### 🔧 v0.1.1 — 2026-12-02

#### 🇩🇪 Deutsch

* **Neue Installationsart „source“ im Tools-Tab** (`src/logic/tools/source.rs`), für Projekte ohne fertiges Paket. Die App schreibt `~/.config/yakuda-connect-rust/tools/source/<key>/install.sh` und startet es im Terminal: fehlende Build-Pakete aus `source_sys_deps` nachinstallieren (Prüfung über `pacman -T`, `rpm -q --whatprovides`, `dpkg -s`), Branch flach klonen, mit `source_build` bauen, Datei nach `bin/` kopieren, Link in `~/.local/bin`, Quellordner löschen. Die Karte zeigt „Branch · Commit“, ein neuer Commit erscheint als Update. Nicht auf SteamOS.
* **Neu im Tools-Tab: QuestLHSync (Beta)** in der Kategorie „Tracking“ neben SpaceCal, gebaut über die neue Installationsart „source“, mit Root-Hinweis pro Brille vor der Installation (`assets/tools.json` 1.3.5).
* **Neu: Update-Hinweis in der Seitenleiste.** Haben Tools ein Update, steht neben „Tools“ ein gelbes Abzeichen „⬆ n“. Ein Klick darauf öffnet ein Popup mit allen Updates: „⬆ Alle aktualisieren“ oder einzelne abhaken und „Ausgewählte aktualisieren“. AUR- und Flatpak-Updates laufen zusammen in einem Terminal (ein Passwort). Am Ende zeigt das Popup „Fertig: n von n Tools aktualisiert“ und einen Knopf „✔ Fertig“.
* **Status- und Update-Prüfung der Tools läuft jetzt schon beim App-Start** im Hintergrund, nicht erst beim Öffnen des Tools-Tabs.

#### 🇬🇧 English

* **New install method "source" in the Tools tab** (`src/logic/tools/source.rs`), for projects without a ready-made package. The app writes `~/.config/yakuda-connect-rust/tools/source/<key>/install.sh` and runs it in a terminal: install missing build packages from `source_sys_deps` (checked with `pacman -T`, `rpm -q --whatprovides`, `dpkg -s`), shallow-clone the branch, build with `source_build`, copy the file to `bin/`, link in `~/.local/bin`, delete the source folder. The card shows "branch · commit", a new commit shows up as an update. Not on SteamOS.
* **New in the Tools tab: QuestLHSync (beta)** in the "Tracking" category next to SpaceCal, built with the new "source" method, with a root note per headset before installing (`assets/tools.json` 1.3.5).
* **New: update hint in the sidebar.** When tools have an update, a yellow "⬆ n" badge appears next to "Tools". Clicking it opens a popup with all updates: "⬆ Update all", or untick single ones and "Update selected". AUR and Flatpak updates run together in one terminal (one password). At the end the popup shows "Done: n of n tools updated" and a "✔ Done" button.
* **The tools status and update check now runs at app start** in the background, not only when the Tools tab is opened.

---

### 🔧 v0.1.0 — bis / up to 2026-12-01 (Grundstand / baseline)

#### 🇩🇪 Deutsch

**App**
* Slint-Fenster mit Seitenleiste und 7 Tabs; Tabs außer Installation und Einstellungen bleiben gesperrt, bis alle Komponenten installiert sind (WiVRn als Flatpak schaltet auch frei).
* Sprachen Englisch, Deutsch, Französisch, umschaltbar im laufenden Betrieb.
* Renderer: Software (Standard, belegt kein VRAM) oder GPU (femtovg), Rückfall auf Software, wenn die GPU nicht klappt.
* Eigener Config-Ordner `~/.config/yakuda-connect-rust/`.
* Schnellerer Start: Ist alles installiert, öffnet die App direkt das Dashboard und prüft im Hintergrund.

**Installations-Tab**
* Distro-Erkennung und passende Paketverwaltung: yay, paru, pikaur, trizen (Arch, CachyOS), dnf (Fedora), apt mit PPA (Debian/Ubuntu/Mint), emerge mit GURU (Gentoo), Flatpak (SteamOS, Debian-Familie; auf Arch/CachyOS nur per Haken „Flatpak anbieten“ mit Warnung).
* Komponentenliste mit Version und Update; alles installieren, pro Komponente aktualisieren, mehrere Updates in einem Befehl, alles entfernen (nur wirklich Installiertes). Aufträge laufen im Terminalfenster.
* xrizer: auf Arch aus dem AUR, sonst vom GitHub-Release mit Prozentanzeige, auf Wunsch als `openvr-compat-path` in WiVRns Config; Updates werden erkannt.
* Kein AUR-Helper? Popup beim Start, paru wird installiert (CachyOS per pacman, Arch über `paru-bin`).
* WiVRn-APK für die Brille: per adb installieren (Version passend zum Server), herunterladen oder Meta-Store-Seite öffnen; mit Abbrechen, Fortschritt und Wiederholversuchen.
* Hilfeboxen für AUR-Helper und dnf, Infokästen zu Erststart, Backups und Performance.

**Dashboard**
* Server-Karte: WiVRn-Server starten/stoppen (nativ oder Flatpak), Ampel, Neuprüfung alle 4 s, Meldung bei Absturz direkt nach dem Start.
* Headset-Karte: USB-Erkennung ohne Root (Meta, Pico, HTC), Verbindung über USB oder WLAN, „Über USB verbinden“ (auch automatisch beim Einstecken), PICO-Tipp zum USB-Modus.
* Gekoppelte Headsets mit „Entkoppeln“, „Verbindung trennen“, „+ Brille koppeln“ mit PIN-Popup, ältere Geräte eingeklappt.
* Optionen: Server mit der App starten/beenden, SteamVR-Lighthouse-Geräte mit Extrapolations-Schieber, Hinweis „Jetzt neu starten“.
* Server wird auch bei Strg+C, `pkill` und geschlossenem Terminal sauber beendet.

**Streaming-Tab**
* Encoder (Auto / nvenc / vaapi / Vulkan / x264) im Format ab WiVRn 25.12.
* Grafikkarten-Auswahl mit Erkennung über `/sys` und `vulkaninfo`, Hinweis bei fehlendem Mesa-Layer.

**Tools-Tab**
* Tool-Liste aus `assets/tools.json` plus eigene `tools.json`, drei Tabs (Anwendungen, Hilfsprogramme, OSC-Apps), Suche und Filter nach Kategorie und Status, Icons, „🌐 Webseite“.
* Status, Version und ▶ Starten pro Tool; Installieren, Aktualisieren und Entfernen über AUR-Helper, Flatpak, AppImage, tar.gz, cargo, curl-Skript und Steam.
* Updates werden einmal pro App-Start gesucht; ⟳ prüft alles neu.
* „⇄ ersetzen“ (VRCX → VRCX-0) und Rückfrage-Popup vor der ersten Installation (`install_notice`).

#### 🇬🇧 English

**App**
* Slint window with sidebar and 7 tabs; tabs other than Installation and Settings stay locked until all components are installed (a WiVRn Flatpak unlocks them too).
* English, German, French, switchable while running.
* Renderer: software (default, uses no VRAM) or GPU (femtovg), falls back to software if the GPU fails.
* Own config folder `~/.config/yakuda-connect-rust/`.
* Faster start: once everything is installed, the app opens straight on the Dashboard and checks in the background.

**Installation tab**
* Distro detection and matching package manager: yay, paru, pikaur, trizen (Arch, CachyOS), dnf (Fedora), apt with PPA (Debian/Ubuntu/Mint), emerge with GURU (Gentoo), Flatpak (SteamOS, Debian family; on Arch/CachyOS only via the "Offer Flatpak" box with a warning).
* Component list with version and update; install all, update per component, several updates in one command, remove all (only what is really installed). Jobs run in a terminal window.
* xrizer: from the AUR on Arch, otherwise from the GitHub release with a percentage, optionally set as `openvr-compat-path` in WiVRn's config; updates are detected.
* No AUR helper? Popup at startup, paru gets installed (CachyOS via pacman, Arch via `paru-bin`).
* WiVRn APK for the headset: install via adb (version matched to the server), download, or open the Meta Store page; with cancel, progress and retries.
* Help boxes for AUR helpers and dnf, info boxes for first start, backups and performance.

**Dashboard**
* Server card: start/stop the WiVRn server (native or Flatpak), traffic light, re-check every 4 s, message on a crash right after starting.
* Headset card: USB detection without root (Meta, Pico, HTC), connection via USB or Wi-Fi, "Connect via USB" (also automatically on plug-in), PICO tip about the USB mode.
* Paired headsets with "Unpair", "Disconnect", "+ Pair headset" with PIN popup, older devices collapsed.
* Options: start/stop the server with the app, SteamVR lighthouse devices with extrapolation slider, "Restart now" hint.
* The server is also stopped cleanly on Ctrl+C, `pkill` and a closed terminal.

**Streaming tab**
* Encoder (Auto / nvenc / vaapi / Vulkan / x264) in the format from WiVRn 25.12 on.
* Graphics card selection detected via `/sys` and `vulkaninfo`, hint when the Mesa layer is missing.

**Tools tab**
* Tool list from `assets/tools.json` plus your own `tools.json`, three tabs (Applications, Utilities, OSC apps), search and filter by category and status, icons, "🌐 Website".
* Status, version and ▶ Start per tool; install, update and remove via AUR helpers, Flatpak, AppImage, tar.gz, cargo, curl script and Steam.
* Updates are checked once per app start; ⟳ checks everything again.
* "⇄ Replace" (VRCX → VRCX-0) and a confirmation popup before the first install (`install_notice`).
