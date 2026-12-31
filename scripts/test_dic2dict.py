#!/usr/bin/env python3
#
# SPDX-License-Identifier: Apache-2.0
#
# Copyright 2026 Branislav Klocok
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
"""Tests for the extra entries of dic2dict.py (superlatives, data/supplement.tsv) and for the
part-of-speech flags both scripts share.

    python3 -m unittest discover -s scripts -p 'test_*.py'
"""
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import aff2annotations  # noqa: E402
import dic2dict  # noqa: E402
from dic2dict import read_extra_entries  # noqa: E402


class ExtraEntries(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def write(self, name, text):
        path = os.path.join(self.dir.name, name)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
        return path

    def test_comments_notes_and_blank_lines(self):
        path = self.write("s.tsv", "# comment\n\nten\tpronoun\tdeleted in 961b77c\nnašom\tpronoun\n")
        self.assertEqual(list(read_extra_entries(path)), [("ten", "pronoun"), ("našom", "pronoun")])

    def test_supplement_entries_are_written_unless_the_source_has_them(self):
        dic = self.write("sk.dic", "2\npes/A po:noun is:masculine\nten\n")
        sup = self.write("s.tsv", "ten\tpronoun\tnow in the source\nnašom\tpronoun\tmissing\n")
        out = os.path.join(self.dir.name, "out.dict")
        res = subprocess.run([sys.executable, os.path.join(HERE, "dic2dict.py"), dic, "-o", out,
                              "--extra-entries", sup], capture_output=True, text=True)
        self.assertEqual(res.returncode, 0, res.stderr)
        with open(out, encoding="utf-8") as f:
            body = [l for l in f.read().split("\n")[1:] if l and not l.startswith("#")]
        self.assertEqual(body, ["pes/Aa", "ten", "našom/g"])
        self.assertIn("'ten' is now an entry of the source", res.stderr)

    def test_unknown_part_of_speech_fails(self):
        dic = self.write("sk.dic", "1\npes/A po:noun\n")
        sup = self.write("s.tsv", "ten\tpronon\n")
        res = subprocess.run([sys.executable, os.path.join(HERE, "dic2dict.py"), dic, "-o",
                              os.path.join(self.dir.name, "o"), "--extra-entries", sup],
                             capture_output=True, text=True)
        self.assertNotEqual(res.returncode, 0)


class PartOfSpeechFlags(unittest.TestCase):
    def test_both_scripts_use_the_same_flags(self):
        self.assertEqual(aff2annotations.POS_FLAG, dic2dict.POS_FLAG)

    def test_an_affix_with_a_part_of_speech_flag_fails(self):
        with tempfile.TemporaryDirectory() as d:
            for flag, ok in (("x", True), (aff2annotations.POS_FLAG["adverb"], False)):
                aff, out = os.path.join(d, "sk.aff"), os.path.join(d, f"{flag}.json")
                with open(aff, "w", encoding="utf-8") as f:
                    f.write(f"SET UTF-8\n\nPFX {flag} Y 1\nPFX {flag}   0   naj   .\n")
                res = subprocess.run([sys.executable, os.path.join(HERE, "aff2annotations.py"),
                                      aff, "-o", out], capture_output=True, text=True)
                self.assertEqual(res.returncode == 0, ok, res.stderr)
                self.assertEqual(os.path.exists(out), ok)


if __name__ == "__main__":
    unittest.main()
