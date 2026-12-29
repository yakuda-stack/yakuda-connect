# 🇬🇧 English

| File | Content |
|---|---|
| `tools.json` | programs in the Tools tab |
| `games.json` | launch options and recommended Proton version per game |
| `modding.json` | games in the "Modding" page, including download and launch options of the mod |
| `themes.json` | designs in Settings → Design |
| `known_errors.json` | known errors of the WiVRn server and how to fix them |

- The files are built into the app. After a change: `cargo build`. If a comma is missing, the build stops and names file and line.
- `cargo test` also checks that every entry is complete.
- **Without rebuilding:** put a file with the same name into `~/.config/yakuda-connect-rust/config/`. It only holds what is added or different. The same app ID (or the same `key` for tools) replaces the whole entry. Then restart the app.
- The app ID is in the Steam address of the game: `store.steampowered.com/app/620980` → `620980`.
- `text`, `tag`, `desc` and `info` take a key from `locales/*.json` (then in all languages) or simply plain text.

## Add a game (`games.json`, under `games`)

```json
"123456": {
  "name": "My game",
  "launch_options": [
    { "text": "My switch", "arg": "FOO=1", "group": "game", "recommended": true }
  ]
}
```

| Field | Meaning |
|---|---|
| `name` | only for a better overview in the file |
| `launch_options` | checkboxes in the game settings |
| `arg` | the launch option. If it starts with `-` or `+` it goes after `%command%`, otherwise before it |
| `group` | `game`, `video` or `general` (the heading it is listed under) |
| `vendor` | `amd` or `nvidia`: only show with this graphics card. Leave out = always |
| `recommended` | `true` = star, "Optimize" switches it on |
| `also_recommended` | general options that are also recommended for this game, e.g. `["gamemoderun"]` |
| `proton` | own recommendation, the first one is the best. Leave out = `proton_default` |

At the top of the file are the Proton versions (`proton_builds`), the default recommendation (`proton_default`) and the options for all games (`launch_options`).

## Add a mod (`modding.json`, under `mods`)

Mod as a ZIP from GitHub:

```json
{
  "appid": "123456",
  "name": "My game",
  "mod_name": "My game VR",
  "info": "Short description",
  "flat": true,
  "author": "Name of the author",
  "site": "https://github.com/author/mod",
  "guide": "https://github.com/author/mod#readme",
  "launch_options": [
    { "text": "games_toggle_vr_mod", "arg": "WINEDLLOVERRIDES=\"d3d9=n,b\"", "group": "game", "recommended": true }
  ],
  "zip": {
    "github_repo": "author/mod",
    "asset_start": "MyMod",
    "exe": "game.exe",
    "files": [["bin/d3d9.dll"]],
    "own_dirs": ["VR"]
  }
}
```

Mod through a program from `tools.json`: use `"tool": "key-of-the-program"` instead of `zip`.

| Field | Meaning |
|---|---|
| `flat` | `true` = normal game that gets VR through the mod. `false` = already a VR game |
| `app_version` | from which app version the mod shows up. Leave out = always |
| `paused` | `true` = do not offer it, only show it when the mod is already there |
| `asset_start` / `asset_without` | the name of the ZIP file starts like this / this word (lower case) must not be in it |
| `exe` | program file of the game |
| `files` | how the app knows that the mod is there. One file of every inner bracket has to exist |
| `own_dirs` | folders that belong only to the mod. **They are deleted when the mod is removed** |
| `settings_file` | settings of the mod, kept when updating |
| `conflicts` | launch options that break the mod |
| `must_have` | required launch options. Without them "Play in VR" stays locked |
| `blocker` | file that breaks the mod |
| `cpp_runtime` | `true` = the mod needs the new Microsoft C++ runtime |
| `linux_build` / `windows_file` | the game also exists for Linux, but the mod needs the Windows version / file that only exists there |
| `install_step` | own text for the step "Install the VR mod" |
| `root_marker` / `move` | only if the ZIP is laid out differently from the game folder: from → to, folders end with `/` |

Dead Space and the Jedi games have their own steps in the code (`dead_space.rs`, `jedi.rs`). Only their texts, links, Proton and launch options are here.

## Before publishing a change

`tools.json`, `games.json` and `modding.json` are fetched from GitHub by apps whose users agreed. **Raise `info.version` at the top with every change**, otherwise no app fetches the file. Launch options (`arg`) may only be variables (`FOO=1`), switches (`-x`, `+x`) or a plain program name, without paths, `$`, `|` or `&`; otherwise the apps refuse the whole file.

## Programs (`tools.json`)

- **Raise `info.version` at the top with every change.** Apps with the program list switched on only fetch the file from GitHub if this number is higher than theirs.
- `app_version` (optional, e.g. `"0.2.0"`): from which app version the program shows up. Use it when an entry needs something older apps do not know yet. Leave out = always.
- `key` and `start_cmd`: only letters, digits, `-`, `_` and `.` (`start_cmd` may also be a full path).

## Add a known WiVRn error (`known_errors.json`)

```json
{
  "errors": [
    {
      "key": "my_error", "match": ["text from the server log"], "running": false, "fix": "",
      "text": { "en": "What it means and what to do.", "de": "…", "fr": "…" }
    }
  ]
}
```

| Field | Meaning |
|---|---|
| `match` | one of these texts must be in the log. `{found}` remembers what is there, usable in `text` |
| `running` | `true` = also check while the server is running |
| `fix` | `rebuild`, `port`, `encoder` or `bit_depth` shows the "Fix" button. Empty = only the explanation |

## Add a design (`themes.json`)

```json
{
  "themes": [
    {
      "key": "mine", "name": "My design",
      "window": "#101010", "sidebar": "#181818", "card": "#1c1c1c", "inner": "#2a2a2a",
      "border": "#3a3a3a", "text": "#f0f0f0", "secondary": "#9a9a9a",
      "accent": "#ff8800", "danger": "#d04040",
      "image": "/home/me/Pictures/background.jpg"
    }
  ]
}
```

The app works out all shades from these nine colours. Everything else is optional:

| Field | Meaning |
|---|---|
| `image` | background picture: a file from `assets/themes/` or a full path |
| `opacity` | card opacity in percent, 20 to 100 |
| `title`, `nav`, `nav_text` | colour of headings, of the active tab in the sidebar and its text |
| `decor`, `decor_color` | `neon` or `hud` draws corners on the cards, and their colour |
| `capitals` | `true` = headings in capital letters |
| `roundness` | 0 = square corners, 1 = normal |

---

# 🇩🇪 Deutsch

| Datei | Inhalt |
|---|---|
| `tools.json` | Programme im Tools-Tab |
| `games.json` | Startparameter und empfohlene Proton-Version pro Spiel |
| `modding.json` | Spiele im Reiter „Modding“, samt Download und Startparametern des Mods |
| `themes.json` | Designs unter Einstellungen → Design |
| `known_errors.json` | bekannte Fehler des WiVRn-Servers und was dagegen hilft |

- Die Dateien werden beim Bauen in die App eingebaut. Nach einer Änderung: `cargo build`. Fehlt ein Komma, bricht der Bau ab und nennt Datei und Zeile.
- `cargo test` prüft zusätzlich, ob alle Einträge vollständig sind.
- **Ohne neu zu bauen:** Lege eine Datei mit demselben Namen in `~/.config/yakuda-connect-rust/config/`. Dort steht nur, was dazukommt oder anders sein soll. Gleiche App-ID (oder gleicher `key` bei Tools) ersetzt den ganzen Eintrag. Danach die App neu starten.
- Die App-ID steht in der Steam-Adresse des Spiels: `store.steampowered.com/app/620980` → `620980`.
- Bei `text`, `tag`, `desc` und `info` kann ein Schlüssel aus `locales/*.json` stehen (dann in allen Sprachen) oder einfach normaler Text.

## Spiel hinzufügen (`games.json`, unter `games`)

```json
"123456": {
  "name": "Mein Spiel",
  "launch_options": [
    { "text": "Mein Schalter", "arg": "FOO=1", "group": "game", "recommended": true }
  ]
}
```

| Feld | Bedeutung |
|---|---|
| `name` | nur zur Übersicht in der Datei |
| `launch_options` | Haken in den Spiel-Einstellungen |
| `arg` | der Startparameter. Beginnt er mit `-` oder `+`, kommt er hinter `%command%`, sonst davor |
| `group` | `game`, `video` oder `general` (Überschrift, unter der er steht) |
| `vendor` | `amd` oder `nvidia`: nur bei dieser Grafikkarte zeigen. Weglassen = immer |
| `recommended` | `true` = Stern, „Optimieren“ schaltet ihn ein |
| `also_recommended` | allgemeine Parameter, die bei diesem Spiel zusätzlich empfohlen sind, z. B. `["gamemoderun"]` |
| `proton` | eigene Empfehlung, die erste ist die beste. Weglassen = `proton_default` |

Oben in der Datei stehen die Proton-Versionen (`proton_builds`), die Standard-Empfehlung (`proton_default`) und die Parameter für alle Spiele (`launch_options`).

## Mod hinzufügen (`modding.json`, unter `mods`)

Mod als ZIP von GitHub:

```json
{
  "appid": "123456",
  "name": "Mein Spiel",
  "mod_name": "Mein Spiel VR",
  "info": "Kurze Beschreibung",
  "flat": true,
  "author": "Name des Autors",
  "site": "https://github.com/autor/mod",
  "guide": "https://github.com/autor/mod#readme",
  "launch_options": [
    { "text": "games_toggle_vr_mod", "arg": "WINEDLLOVERRIDES=\"d3d9=n,b\"", "group": "game", "recommended": true }
  ],
  "zip": {
    "github_repo": "autor/mod",
    "asset_start": "MeinMod",
    "exe": "spiel.exe",
    "files": [["bin/d3d9.dll"]],
    "own_dirs": ["VR"]
  }
}
```

Mod über ein Programm aus `tools.json`: statt `zip` einfach `"tool": "key-des-programms"`.

| Feld | Bedeutung |
|---|---|
| `flat` | `true` = normales Spiel, das durch den Mod VR bekommt. `false` = ist schon ein VR-Spiel |
| `app_version` | ab welcher App-Version der Mod erscheint. Weglassen = immer |
| `paused` | `true` = nicht anbieten, nur zeigen, wenn der Mod schon da ist |
| `asset_start` / `asset_without` | so beginnt der Name der ZIP-Datei / dieses Wort (klein geschrieben) darf nicht darin vorkommen |
| `exe` | Programmdatei des Spiels |
| `files` | daran erkennt die App, dass der Mod da ist. Aus jeder inneren Klammer muss eine Datei da sein |
| `own_dirs` | Ordner, die nur dem Mod gehören. **Beim Entfernen werden sie gelöscht** |
| `settings_file` | Einstellungen des Mods, bleiben beim Aktualisieren erhalten |
| `conflicts` | Startparameter, die den Mod stören |
| `must_have` | Pflicht-Startparameter. Ohne sie bleibt „In VR spielen“ gesperrt |
| `blocker` | Datei, die den Mod stört |
| `cpp_runtime` | `true` = der Mod braucht die neue Microsoft-C++-Laufzeit |
| `linux_build` / `windows_file` | das Spiel gibt es auch für Linux, der Mod braucht die Windows-Version / Datei, die nur bei dieser da ist |
| `install_step` | eigener Text für den Schritt „VR-Mod installieren“ |
| `root_marker` / `move` | nur, wenn die ZIP anders aufgebaut ist als der Spielordner: woher → wohin, Ordner mit `/` am Ende |

Dead Space und die Jedi-Spiele haben eigene Schritte im Code (`dead_space.rs`, `jedi.rs`). Hier stehen nur ihre Texte, Links, Proton und Startparameter.

## Vor dem Veröffentlichen einer Änderung

`tools.json`, `games.json` und `modding.json` holen sich die Apps von GitHub, wenn der Nutzer zugestimmt hat. **Oben bei jeder Änderung `info.version` erhöhen**, sonst holt keine App die Datei. Startparameter (`arg`) dürfen nur Variablen (`FOO=1`), Schalter (`-x`, `+x`) oder ein einfacher Programmname sein, ohne Pfade, `$`, `|` oder `&`; sonst lehnen die Apps die ganze Datei ab.

## Programme (`tools.json`)

- **Oben bei jeder Änderung `info.version` erhöhen.** Apps mit eingeschalteter Programmliste holen die Datei nur von GitHub, wenn diese Nummer höher ist als ihre.
- `app_version` (freiwillig, z. B. `"0.2.0"`): ab welcher App-Version das Programm erscheint. Nötig, wenn ein Eintrag etwas braucht, das ältere Apps noch nicht können. Weglassen = immer.
- `key` und `start_cmd`: nur Buchstaben, Ziffern, `-`, `_` und `.` (`start_cmd` darf auch ein ganzer Pfad sein).

## Bekannten WiVRn-Fehler hinzufügen (`known_errors.json`)

```json
{
  "errors": [
    {
      "key": "mein_fehler", "match": ["Text aus dem Server-Log"], "running": false, "fix": "",
      "text": { "de": "Was es bedeutet und was hilft.", "en": "…", "fr": "…" }
    }
  ]
}
```

| Feld | Bedeutung |
|---|---|
| `match` | einer dieser Texte muss im Log stehen. `{found}` merkt sich, was dort steht, und lässt sich in `text` benutzen |
| `running` | `true` = auch prüfen, während der Server läuft |
| `fix` | `rebuild`, `port`, `encoder` oder `bit_depth` zeigt den Knopf „Beheben“. Leer = nur die Erklärung |

## Design hinzufügen (`themes.json`)

```json
{
  "themes": [
    {
      "key": "meins", "name": "Mein Design",
      "window": "#101010", "sidebar": "#181818", "card": "#1c1c1c", "inner": "#2a2a2a",
      "border": "#3a3a3a", "text": "#f0f0f0", "secondary": "#9a9a9a",
      "accent": "#ff8800", "danger": "#d04040",
      "image": "/home/ich/Pictures/background.jpg"
    }
  ]
}
```

Aus diesen neun Farben berechnet die App alle Abstufungen selbst. Alles andere ist freiwillig:

| Feld | Bedeutung |
|---|---|
| `image` | Hintergrundbild: eine Datei aus `assets/themes/` oder ein ganzer Pfad |
| `opacity` | Deckkraft der Karten in Prozent, 20 bis 100 |
| `title`, `nav`, `nav_text` | Farbe der Überschriften, des aktiven Tabs in der Seitenleiste und dessen Schrift |
| `decor`, `decor_color` | `neon` oder `hud` zeichnet Ecken an die Karten, dazu deren Farbe |
| `capitals` | `true` = Überschriften in Großbuchstaben |
| `roundness` | 0 = eckig, 1 = normal |
