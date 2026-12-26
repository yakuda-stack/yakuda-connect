#!/usr/bin/env python3
"""
tests/test_deadspace_vr.py — Dead Space VR Mod: EXE-Zustand und Terminal-Zeile
==============================================================================
state() muss dieselben Faelle unterscheiden wie dsvr-patch-exe.sh selbst,
sonst zeigt die Karte "vorbereitet", waehrend das Skript noch patchen wuerde.
"""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "core"))

import deadspace_vr as dsvr          # noqa: E402


def write_exe(folder, flags, section):
    head = bytearray(4096)
    head[0:2] = b"MZ"
    head[60:64] = (128).to_bytes(4, "little")
    head[150:152] = flags.to_bytes(2, "little")
    head[400:400 + len(section)] = section
    with open(os.path.join(folder, dsvr.EXE_NAME), "wb") as f:
        f.write(head)


class StateTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="ycdsvr")

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def test_no_exe(self):
        self.assertEqual(dsvr.state(self.tmp), "no_game")

    def test_steam_exe_without_mod(self):
        write_exe(self.tmp, 0x102, b".bind")
        self.assertEqual(dsvr.state(self.tmp), "no_mod")

    def test_steam_exe_with_mod(self):
        write_exe(self.tmp, 0x102, b".bind")
        os.mkdir(os.path.join(self.tmp, "dsvr"))
        self.assertEqual(dsvr.state(self.tmp), "unpatched")

    def test_patched(self):
        write_exe(self.tmp, 0x122, b".text")
        self.assertEqual(dsvr.state(self.tmp), "patched")

    def test_laa_but_still_wrapped(self):
        write_exe(self.tmp, 0x122, b".bind")
        os.mkdir(os.path.join(self.tmp, "dsvr"))
        self.assertEqual(dsvr.state(self.tmp), "unpatched")

    def test_ea_app(self):
        write_exe(self.tmp, 0x102, b".ooa")
        self.assertEqual(dsvr.state(self.tmp), "ea_app")

    def test_backup(self):
        self.assertFalse(dsvr.has_backup(self.tmp))
        open(os.path.join(self.tmp, dsvr.EXE_NAME + dsvr.BACKUP_SUFFIX), "w").close()
        self.assertTrue(dsvr.has_backup(self.tmp))


class TerminalLineTest(unittest.TestCase):
    def test_valid_bash(self):
        for undo in (False, True):
            line = dsvr.terminal_line("/games/Dead Space", undo=undo)
            rc = subprocess.run(["bash", "-n", "-c", line]).returncode
            self.assertEqual(rc, 0)

    def test_path_with_space_is_quoted(self):
        line = dsvr.terminal_line("/games/Dead Space")
        self.assertIn("'/games/Dead Space'", line)

    def test_undo_flag(self):
        self.assertIn("--undo", dsvr.terminal_line("/g", undo=True))
        self.assertNotIn("--undo", dsvr.terminal_line("/g", undo=False))


if __name__ == "__main__":
    unittest.main()
