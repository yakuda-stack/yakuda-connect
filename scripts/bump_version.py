#!/usr/bin/env python3
import argparse
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
VERSION = re.compile(r"^\d+\.\d+\.\d+([-_][A-Za-z0-9]+)?$")
HEADING = re.compile(r"^### \S+ v(\d+\.\d+\.\d+\S*)(.*)$", re.M)
NOTES = ("CHANGELOG.md", "HIGHLIGHTS.md")
PLACES = (
    ("Cargo.toml", r'^version = "([^"]+)"', "-"),
    ("Cargo.lock", r'^name = "yakuda-connect"\nversion = "([^"]+)"', "-"),
    ("packaging/aur/PKGBUILD", r"^pkgver=(\S+)", "_"),
    ("packaging/aur-bin/PKGBUILD", r"^pkgver=(\S+)", "_"),
    ("core/main.py", r'^APP_VERSION = "v([^"]+)"', "-"),
    ("README.md", r"badge/Version-v([0-9A-Za-z._]+?)-[0-9a-f]{6}", "_"),
)


def plain(version):
    return version.replace("_", "-")


def read(name):
    path = ROOT / name
    return path.read_text(encoding="utf-8") if path.exists() else ""


def find(name, pattern):
    return re.search(pattern, read(name), re.M)


def check(expect):
    problems, hints = [], []
    wanted = plain(expect.lstrip("v")) if expect else None
    for name, pattern, _ in PLACES:
        found = find(name, pattern)
        version = plain(found.group(1)) if found else None
        print(f"{name:<26} {version or '-'}")
        wanted = wanted or version
        if version != wanted:
            problems.append(f"{name}: steht auf {version or 'nichts'}, erwartet {wanted}")
    for name in NOTES:
        top = HEADING.search(read(name))
        print(f"{name:<26} oben: {top.group(0).strip('# ') if top else '-'}")
        if not top or plain(top.group(1)) != wanted:
            hints.append(f"{name}: der oberste Block ist noch nicht v{wanted}")
        elif "in Arbeit" in top.group(2):
            hints.append(f"{name}: der oberste Block heißt noch „in Arbeit“")
    for hint in hints:
        print(f"ℹ {hint}")
    for problem in problems:
        print(f"FEHLER: {problem}")
    if not problems:
        print("✔ Alle Versionsangaben stimmen überein.")
    return 1 if problems else 0


def bump(version):
    if not VERSION.match(version):
        print(f"FEHLER: ungültige Version {version} (erwartet: 2.0.0 oder 2.0.0-beta)")
        return 1
    texts = {}
    for name, pattern, separator in PLACES:
        found = find(name, pattern)
        if not found:
            print(f"FEHLER: {name}: Version nicht gefunden, nichts wurde geändert.")
            return 1
        text = read(name)
        text = text[:found.start(1)] + re.sub("[-_]", separator, version) + text[found.end(1):]
        if name.endswith("PKGBUILD"):
            text = re.sub(r"^pkgrel=\S+", "pkgrel=1", text, count=1, flags=re.M)
        texts[name] = text
    for name, text in texts.items():
        (ROOT / name).write_text(text, encoding="utf-8")
        print(f"✔ {name}")
    return 0


def main():
    parser = argparse.ArgumentParser(description="Version von yakuda-connect setzen oder prüfen")
    parser.add_argument("version", nargs="?", help="neue Version, z. B. 2.0.0")
    parser.add_argument("--check", action="store_true", help="nur prüfen")
    parser.add_argument("--expect", help="diese Version wird erwartet")
    args = parser.parse_args()
    if args.check or not args.version:
        return check(args.expect)
    return bump(args.version)


if __name__ == "__main__":
    sys.exit(main())
