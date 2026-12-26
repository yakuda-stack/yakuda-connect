#!/usr/bin/env python3
"""
source_installer.py — Tools direkt aus dem Quellcode bauen
===========================================================
Installationsmethode "source" im Tools-Tab: fuer Projekte, die fuer
WiVRn/Monado noch kein fertiges Paket (AUR, AppImage, Flatpak) haben, aber
mit einem einzigen Build-Befehl gebaut werden koennen — z. B. QuestLHSync
(WiVRn-App ``questlhsync-xr`` aus dem Branch ``linux-support``).

Ablauf fuer QuestLHSync (key="questlhsync", start_cmd="questlhsync-xr"):

  1. Ordner anlegen:
        ~/.config/yakuda-connect/tools/source/questlhsync/

  2. Dort ein Skript install.sh schreiben und in einem SICHTBAREN Terminal
     ausfuehren. Das Skript
        * installiert fehlende Build-Pakete der Distro (sudo noetig),
        * klont das Repo flach (git clone --depth 1 --branch <branch>),
        * fuehrt ``source_build`` im Quellordner aus,
        * kopiert ``source_bin`` nach <ordner>/bin/<start_cmd>,
        * merkt sich den Commit in <ordner>/.revision,
        * verlinkt ~/.local/bin/<start_cmd> -> <ordner>/bin/<start_cmd>,
        * loescht den Quellordner wieder (spart Platz, ein Update klont neu).

  3. Jede Ausgabe landet zusaetzlich in <ordner>/install.log.

Felder in config/tools.json:
  source_git      : Git-URL des Projekts (Pflicht)
  source_branch   : Branch (Standard: der Standard-Branch des Repos)
  source_build    : Shell-Befehl, der im Quellordner baut (Pflicht)
  source_bin      : Pfad der gebauten Datei, relativ zum Quellordner (Pflicht)
  source_sys_deps : {"arch": [...], "fedora": [...], "debian": [...], "suse": [...]}
                    Pakete, die vor dem Build da sein muessen. Geprueft wird
                    ueber "provides" (pacman -T, rpm --whatprovides), damit
                    z. B. sdl2 auch von sdl2-compat erfuellt wird.

Update-Check: Commit in .revision gegen ``git ls-remote <url> <branch>``.
"""
import json
import os
import shlex
import shutil
import subprocess
import time
import urllib.error
import urllib.request

from PySide6.QtCore import QThread, Signal

from appimage_installer import TOOLS_DIR, LOCAL_BIN, _ensure_local_bin_on_path
from cargo_installer import MAX_WAIT_S, _pid_alive, _read, terminal_command
from logging_setup import get_logger

log = get_logger("source_installer")

SOURCE_TOOLS_DIR = os.path.join(TOOLS_DIR, "source")

SCRIPT_NAME   = "install.sh"
LOG_NAME      = "install.log"
STATUS_NAME   = ".yakuda-status"
PID_NAME      = ".yakuda-pid"
REVISION_NAME = ".revision"


# --------------------------------------------------------------------------- #
#  Pfade
# --------------------------------------------------------------------------- #
def git_url(tool):
    return tool.get("source_git") or ""


def branch(tool):
    return tool.get("source_branch") or ""


def sys_deps(tool):
    deps = tool.get("source_sys_deps") or {}
    return {k: list(v) for k, v in deps.items() if isinstance(v, list) and v}


def binary_name(tool):
    return tool.get("start_cmd") or tool["key"]


def tool_root(tool):
    """~/.config/yakuda-connect/tools/source/<key>"""
    return os.path.join(SOURCE_TOOLS_DIR, tool["key"])


def binary_path(tool):
    return os.path.join(tool_root(tool), "bin", binary_name(tool))


def link_path(tool):
    return os.path.join(LOCAL_BIN, binary_name(tool))


def log_path(tool):
    return os.path.join(tool_root(tool), LOG_NAME)


def available(tool):
    """Kann "source" angeboten werden? Braucht nur die Pflichtfelder —
    git und Compiler zieht das Skript selbst nach."""
    return bool(git_url(tool) and tool.get("source_build") and tool.get("source_bin"))


# --------------------------------------------------------------------------- #
#  Status
# --------------------------------------------------------------------------- #
def installed_revision(tool):
    try:
        with open(os.path.join(tool_root(tool), REVISION_NAME), encoding="utf-8") as fh:
            return fh.read().strip()
    except OSError:
        return ""


def display_version(tool):
    """'linux-support · c10dc6f' bzw. nur der Commit."""
    rev = installed_revision(tool)[:7]
    br = branch(tool)
    if br and rev:
        return f"{br} · {rev}"
    return rev


def local_status(tool):
    """(installiert, version) — rein lokal, ohne Netz."""
    path = binary_path(tool)
    installed = os.path.isfile(path) and os.access(path, os.X_OK)
    return installed, (display_version(tool) if installed else "")


def latest_revision(tool, timeout=8):
    """Neuester Commit des Branches (bzw. HEAD), '' bei Fehler."""
    url = git_url(tool)
    if not url:
        return ""
    ref = f"refs/heads/{branch(tool)}" if branch(tool) else "HEAD"
    if shutil.which("git"):
        try:
            res = subprocess.run(["git", "ls-remote", url, ref],
                                 capture_output=True, text=True, timeout=timeout)
            if res.returncode == 0 and res.stdout.strip():
                return res.stdout.split()[0]
        except (OSError, subprocess.TimeoutExpired) as exc:
            log.debug("git ls-remote fehlgeschlagen: %s", exc)
    prefix = "https://github.com/"
    if url.startswith(prefix):
        repo = url[len(prefix):].removesuffix(".git").strip("/")
        req = urllib.request.Request(
            f"https://api.github.com/repos/{repo}/commits/{branch(tool) or 'HEAD'}",
            headers={"User-Agent": "yakuda-connect", "Accept": "application/vnd.github+json"})
        try:
            with urllib.request.urlopen(req, timeout=timeout) as r:
                return json.loads(r.read().decode("utf-8", "ignore")).get("sha", "")
        except (urllib.error.URLError, TimeoutError, OSError, ValueError) as exc:
            log.debug("GitHub-API nicht erreichbar: %s", exc)
    return ""


def update_available(tool):
    """True bei neuerem Commit. Kein Netz -> False."""
    have = installed_revision(tool)
    latest = latest_revision(tool)
    return bool(have and latest and not (latest.startswith(have) or have.startswith(latest)))


def uninstall(tool):
    """Link (nur unseren) und Tool-Ordner entfernen. Build-Pakete bleiben."""
    link = link_path(tool)
    try:
        if os.path.islink(link) and os.path.realpath(link) == os.path.realpath(binary_path(tool)):
            os.remove(link)
    except OSError as exc:
        log.debug("uninstall: Link ignoriert — %s", exc)
    shutil.rmtree(tool_root(tool), ignore_errors=True)


# --------------------------------------------------------------------------- #
#  Installationsskript
# --------------------------------------------------------------------------- #
_TEXTS = {
    "de": {
        "title":     "Baue {name} aus dem Quellcode",
        "step_deps": "Build-Pakete (Compiler, Bibliotheken, git)",
        "step_clone": "Quellcode laden ({ref})",
        "step_build": "Bauen (dauert meist unter einer Minute)",
        "found":     "alles da",
        "missing":   "fehlt — wird installiert (sudo-Passwort noetig)",
        "no_pm":     "Unbekannte Distribution — bitte diese Pakete von Hand installieren: {hint}",
        "steamos":   "SteamOS: Das System ist schreibgeschuetzt und hat keine Entwicklerpakete. Baue das Tool in einer Distrobox (z. B. Arch).",
        "err_deps":  "Die Build-Pakete konnten nicht installiert werden.",
        "err_clone": "Der Quellcode konnte nicht geladen werden (Internet? Branch umbenannt?).",
        "err_build": "Der Build ist fehlgeschlagen (Fehlermeldung siehe oben).",
        "err_bin":   "Build meldet Erfolg, aber die Datei fehlt:",
        "failed":    "Installation fehlgeschlagen",
        "logfile":   "Komplettes Protokoll:",
        "enter":     "Enter druecken zum Schliessen ... ",
        "done":      "Fertig! Startbefehl:",
        "closing":   "Dieses Fenster schliesst sich gleich automatisch ...",
    },
    "en": {
        "title":     "Building {name} from source",
        "step_deps": "Build packages (compiler, libraries, git)",
        "step_clone": "Fetching the source ({ref})",
        "step_build": "Building (usually takes less than a minute)",
        "found":     "all there",
        "missing":   "missing — installing (sudo password required)",
        "no_pm":     "Unknown distribution — please install these packages manually: {hint}",
        "steamos":   "SteamOS: the system is read-only and has no development packages. Build the tool inside a Distrobox (e.g. Arch).",
        "err_deps":  "The build packages could not be installed.",
        "err_clone": "Could not fetch the source (internet? branch renamed?).",
        "err_build": "The build failed (see the error message above).",
        "err_bin":   "Build reported success, but the file is missing:",
        "failed":    "Installation failed",
        "logfile":   "Full log:",
        "enter":     "Press Enter to close ... ",
        "done":      "Done! Start command:",
        "closing":   "This window will close automatically ...",
    },
}


def build_script(tool, lang="de"):
    """Inhalt von install.sh — eigene Funktion, damit Tests ihn pruefen koennen."""
    t = _TEXTS.get(lang, _TEXTS["en"])
    q = shlex.quote
    name = tool.get("name", tool["key"])
    ref = branch(tool) or "HEAD"

    def msg(key, **kw):
        return q(t[key].format(name=name, ref=ref, **kw))

    deps = sys_deps(tool)
    names = (["step_deps"] if deps else []) + ["step_clone", "step_build"]
    total = len(names)

    def step(key):
        return q(f"{names.index(key) + 1}/{total}  " + t[key].format(name=name, ref=ref))

    if deps:
        def arr(key):
            return " ".join(q(p) for p in deps.get(key, []))
        hint = " / ".join(" ".join(v) for v in deps.values())
        deps_block = f"""
# ------------------------------------------------------- Build-Pakete
step {step("step_deps")}
MISSING=()
if   is_steamos; then fail {msg("steamos")}
elif is_arch;   then for p in {arr("arch")};   do pacman -T "$p" >/dev/null 2>&1 || MISSING+=("$p"); done
elif is_fedora; then for p in {arr("fedora")}; do rpm -q --whatprovides "$p" >/dev/null 2>&1 || MISSING+=("$p"); done
elif is_debian; then for p in {arr("debian")}; do dpkg -s "$p" >/dev/null 2>&1 || MISSING+=("$p"); done
elif is_suse;   then for p in {arr("suse")};   do rpm -q --whatprovides "$p" >/dev/null 2>&1 || MISSING+=("$p"); done
else fail {q(t["no_pm"].format(hint=hint))}
fi
if [ ${{#MISSING[@]}} -eq 0 ]; then
    ok {msg("found")}
else
    echo {msg("missing")}: "${{MISSING[*]}}"
    if   is_arch;   then sudo pacman -S --needed --noconfirm "${{MISSING[@]}}"
    elif is_fedora; then sudo dnf install -y "${{MISSING[@]}}"
    elif is_debian; then sudo apt-get update; sudo apt-get install -y "${{MISSING[@]}}"
    elif is_suse;   then sudo zypper install -y "${{MISSING[@]}}"
    fi || fail {msg("err_deps")}
    ok "${{MISSING[*]}}"
fi
"""
    else:
        deps_block = ""

    branch_args = f"--branch {q(branch(tool))} " if branch(tool) else ""

    return f"""#!/usr/bin/env bash
# Automatisch erzeugt von yakuda-connect — Build von {name} aus dem Quellcode.
# Kann jederzeit von Hand erneut gestartet werden:  bash {SCRIPT_NAME}

ROOT={q(tool_root(tool))}
SRC="$ROOT/src"
BIN={q(binary_path(tool))}
LINK={q(link_path(tool))}
LOG="$ROOT/{LOG_NAME}"
STATUS="$ROOT/{STATUS_NAME}"

mkdir -p "$ROOT" && cd "$ROOT" || exit 1
rm -f "$STATUS"
echo $$ > "$ROOT/{PID_NAME}"
trap 'rm -f "$ROOT/{PID_NAME}"' EXIT

exec > >(tee "$LOG") 2>&1

step() {{ echo; printf '\\033[1;36m=== %s ===\\033[0m\\n' "$1"; }}
ok()   {{ printf '\\033[1;32m✔\\033[0m %s\\n' "$1"; }}

fail() {{
    echo
    printf '\\033[1;31m✖ %s\\033[0m\\n' {msg("failed")}
    echo "  $1"
    echo
    echo {msg("logfile")} "$LOG"
    echo fail > "$STATUS"
    echo
    read -rp {msg("enter")} _
    exit 1
}}

OS_IDS=""
if [ -r /etc/os-release ]; then
    . /etc/os-release
    OS_IDS="$ID $ID_LIKE"
fi
is_steamos() {{ [[ " $OS_IDS " == *" steamos "* || " $OS_IDS " == *" chimeraos "* ]]; }}
is_arch()   {{ [[ "$OS_IDS" == *arch* ]] || command -v pacman >/dev/null; }}
is_fedora() {{ [[ "$OS_IDS" == *fedora* || "$OS_IDS" == *rhel* ]] || command -v dnf >/dev/null; }}
is_debian() {{ [[ "$OS_IDS" == *debian* || "$OS_IDS" == *ubuntu* ]] || command -v apt-get >/dev/null; }}
is_suse()   {{ [[ "$OS_IDS" == *suse* ]] || command -v zypper >/dev/null; }}

printf '\\033[1m%s\\033[0m\\n' {msg("title")}
echo "→ $ROOT"
{deps_block}
# ------------------------------------------------------------ Quellcode
step {step("step_clone")}
rm -rf "$SRC"
git clone --depth 1 {branch_args}{q(git_url(tool))} "$SRC" || fail {msg("err_clone")}
REV=$(git -C "$SRC" rev-parse HEAD)
ok "$REV"

# ------------------------------------------------------------ Build
step {step("step_build")}
( cd "$SRC" && {tool["source_build"]} ) || fail {msg("err_build")}
[ -x "$SRC/{tool["source_bin"]}" ] || fail {msg("err_bin")}" $SRC/{tool["source_bin"]}"

mkdir -p "$(dirname "$BIN")" "$(dirname "$LINK")"
install -m 755 "$SRC/{tool["source_bin"]}" "$BIN"
echo "$REV" > "$ROOT/{REVISION_NAME}"
ln -sfn "$BIN" "$LINK"
rm -rf "$SRC"

echo ok > "$STATUS"
echo
ok {msg("done")}" $(basename "$LINK")"
echo {msg("closing")}
sleep 4
"""


# --------------------------------------------------------------------------- #
#  Worker
# --------------------------------------------------------------------------- #
class SourceInstallWorker(QThread):
    """Schreibt install.sh in den Tool-Ordner und fuehrt es im Terminal aus."""
    status_signal = Signal(str)
    finished_signal = Signal(bool)

    def __init__(self, tool, lang="de"):
        super().__init__()
        self.tool = tool
        self.lang = lang

    def run(self):
        from install_worker import find_terminal
        from translations import tr

        root = tool_root(self.tool)
        script = os.path.join(root, SCRIPT_NAME)
        status_file = os.path.join(root, STATUS_NAME)
        pid_file = os.path.join(root, PID_NAME)

        terminal, exec_flags = find_terminal()
        if terminal is None:
            self.status_signal.emit(tr("tools_cargo_no_terminal"))
            self.finished_signal.emit(False)
            return

        try:
            os.makedirs(root, exist_ok=True)
            for p in (status_file, pid_file):
                if os.path.exists(p):
                    os.remove(p)
            with open(script, "w", encoding="utf-8") as fh:
                fh.write(build_script(self.tool, self.lang))
            os.chmod(script, 0o755)
            _ensure_local_bin_on_path()
        except OSError as exc:
            log.warning("install.sh nicht schreibbar: %s", exc)
            self.status_signal.emit(f"{tr('tools_install_error')}: {exc}")
            self.finished_signal.emit(False)
            return

        self.status_signal.emit(tr("tools_source_running"))
        started = time.time()
        try:
            subprocess.Popen(terminal_command(terminal, exec_flags, script)).wait()
        except OSError as exc:
            log.warning("Terminal '%s' nicht startbar: %s", terminal, exc)
            self.status_signal.emit(f"{tr('tools_install_error')}: {exc}")
            self.finished_signal.emit(False)
            return

        while not os.path.exists(status_file) and time.time() - started < MAX_WAIT_S:
            pid = _read(pid_file)
            if pid.isdigit() and _pid_alive(int(pid)):
                time.sleep(1)
                continue
            if not pid and time.time() - started < 15:
                time.sleep(0.5)
                continue
            break

        ok = _read(status_file) == "ok" and local_status(self.tool)[0]
        if not ok:
            log.warning("Quellcode-Build von %s fehlgeschlagen — siehe %s",
                        self.tool.get("key"), log_path(self.tool))
        self.finished_signal.emit(ok)
