#!/usr/bin/env python3
"""
tests/test_install_help.py — „Neu bei Linux?“-Tabelle aus den Sprachdateien
===========================================================================
Jede Sprache muss sich in Zeilen mit fettem Anfang zerlegen lassen, sonst
landet ein Hinweis unlesbar in der falschen Spalte.
"""
import json
import os
import sys
import unittest

ROOT = os.path.join(os.path.dirname(__file__), "..")
sys.path.insert(0, os.path.join(ROOT, "ui"))

import install_help as ih            # noqa: E402


def help_text(lang):
    with open(os.path.join(ROOT, "locales", f"{lang}.json"), encoding="utf-8") as f:
        return json.load(f)["install_aur_help"]


class InstallHelpTest(unittest.TestCase):
    def test_every_language_splits(self):
        for lang in ("de", "en", "fr"):
            items = ih.split_items(help_text(lang))
            self.assertEqual(len(items), 5, lang)
            labels = [ih.split_label(i)[0] for i in items]
            self.assertTrue(all(labels[:4]), lang)
            self.assertEqual(labels[4], "", lang)

    def test_label_is_closed(self):
        label, rest = ih.split_label("<b>Passwort:</b> einfach tippen")
        self.assertEqual(label, "<b>Passwort</b>")
        self.assertEqual(rest, "einfach tippen")

    def test_colon_after_bold(self):
        label, rest = ih.split_label("<b>A</b> oder <b>B</b>: <b>Enter</b> drücken")
        self.assertEqual(label, "<b>A</b> oder <b>B</b>")
        self.assertEqual(rest, "<b>Enter</b> drücken")

    def test_html_has_one_row_per_item(self):
        html = ih.help_html(help_text("de"))
        self.assertEqual(html.count("<tr"), 5)
        self.assertIn("colspan='2'", html)


if __name__ == "__main__":
    unittest.main()
