#!/usr/bin/env python3
"""
tests/test_wivrn_lh.py — SteamVR-Lighthouse-Schluessel in WiVRns config.json
============================================================================
Gleiches Verhalten wie die Rust-Version: "Begrenzen" ist AN, sobald
lh-max-extrapolation eine Zahl ist, AUS entfernt den Schluessel. Fremde
Schluessel in WiVRns Datei muessen erhalten bleiben.
"""
import json
import os
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "core"))

import wivrn_lh                      # noqa: E402


class WivrnLhTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="yclh")
        self.path = os.path.join(self.tmp, "config.json")
        with open(self.path, "w", encoding="utf-8") as f:
            json.dump({"encoder": "vaapi", "port": 9757}, f)

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def data(self):
        with open(self.path, encoding="utf-8") as f:
            return json.load(f)

    def test_defaults(self):
        self.assertFalse(wivrn_lh.steamvr_lh(self.path))
        self.assertFalse(wivrn_lh.lh_clamp(self.path))
        self.assertEqual(wivrn_lh.lh_extrapolation(self.path), 50)

    def test_enable_keeps_other_keys(self):
        self.assertTrue(wivrn_lh.set_steamvr_lh(True, self.path))
        d = self.data()
        self.assertIs(d["use-steamvr-lh"], True)
        self.assertEqual(d["encoder"], "vaapi")
        self.assertEqual(d["port"], 9757)

    def test_clamp_on_writes_default(self):
        wivrn_lh.set_lh_clamp(True, self.path)
        self.assertEqual(self.data()["lh-max-extrapolation"], 50)
        self.assertTrue(wivrn_lh.lh_clamp(self.path))

    def test_clamp_on_keeps_value(self):
        wivrn_lh.set_lh_extrapolation(30, self.path)
        wivrn_lh.set_lh_clamp(True, self.path)
        self.assertEqual(wivrn_lh.lh_extrapolation(self.path), 30)

    def test_clamp_off_removes_key(self):
        wivrn_lh.set_lh_extrapolation(30, self.path)
        wivrn_lh.set_lh_clamp(False, self.path)
        self.assertNotIn("lh-max-extrapolation", self.data())
        self.assertFalse(wivrn_lh.lh_clamp(self.path))

    def test_value_is_clamped_to_range(self):
        wivrn_lh.set_lh_extrapolation(500, self.path)
        self.assertEqual(wivrn_lh.lh_extrapolation(self.path), 100)
        wivrn_lh.set_lh_extrapolation(-3, self.path)
        self.assertEqual(wivrn_lh.lh_extrapolation(self.path), 0)

    def test_reset(self):
        wivrn_lh.set_lh_extrapolation(80, self.path)
        wivrn_lh.reset_lh_extrapolation(self.path)
        self.assertEqual(wivrn_lh.lh_extrapolation(self.path), 50)

    def test_bool_is_not_a_number(self):
        with open(self.path, "w", encoding="utf-8") as f:
            json.dump({"lh-max-extrapolation": True}, f)
        self.assertFalse(wivrn_lh.lh_clamp(self.path))

    def test_stick_deadzone_default(self):
        self.assertEqual(wivrn_lh.lh_stick_deadzone(self.path), 0.0)

    def test_stick_deadzone_steps_and_range(self):
        wivrn_lh.set_lh_stick_deadzone(0.23, self.path)
        self.assertEqual(self.data()["lh-stick-deadzone"], 0.25)
        wivrn_lh.set_lh_stick_deadzone(2, self.path)
        self.assertEqual(wivrn_lh.lh_stick_deadzone(self.path), 0.9)
        wivrn_lh.set_lh_stick_deadzone(-1, self.path)
        self.assertEqual(wivrn_lh.lh_stick_deadzone(self.path), 0.0)
        self.assertEqual(self.data()["encoder"], "vaapi")

    def test_missing_file(self):
        missing = os.path.join(self.tmp, "nope", "config.json")
        self.assertFalse(wivrn_lh.steamvr_lh(missing))


if __name__ == "__main__":
    unittest.main()
