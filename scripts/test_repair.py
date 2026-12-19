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
"""Tests for apply_plan.repair: putting back forms the trimmed build has to keep.

The cases are small copies of what hunspell-sk 08ff352 did to the trim (#90). Each test first
checks that the plan alone loses the form, so that a repair that does nothing cannot pass.

    python3 -m unittest discover -s scripts -p 'test_*.py'
"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from apply_plan import apply_entries, entry_id, entry_lines, repair  # noqa: E402
from expand import expand_word  # noqa: E402

# Suffix classes: A = -a, B = -u, C = -om (on words ending in a consonant), N = prefix ne-.
# 'P' is a property flag.
AFFIXES = {
    "A": {"kind": "suffix", "cross": True, "rules": [("", "a", None)]},
    "B": {"kind": "suffix", "cross": True, "rules": [("", "u", None)]},
    "C": {"kind": "suffix", "cross": True, "rules": [("", "om", None)]},
    "E": {"kind": "suffix", "cross": True, "rules": [("a", "e", None)]},
    "N": {"kind": "prefix", "cross": True, "rules": [("", "ne", None)]},
}
CODES = {flag: flag.lower() * 6 for flag in AFFIXES}


def eid(flags):
    return entry_id(flags, CODES)


def forms(entries, kept):
    out = set()
    for (word, _), flags in zip(entries, kept):
        if flags is not None:
            out |= expand_word(word, flags, AFFIXES)
    return out


def cut(lines, plan, always=frozenset()):
    entries = [line.partition("/")[::2] for line in lines]
    kept, _, _ = apply_entries(entries, plan, CODES, always)
    return entries, kept


class Repair(unittest.TestCase):
    def test_merged_homographs_get_their_cells_back(self):
        # chripieť/RN and chripieť/XN became chripieť/RXN: two planned entries, one in the
        # source, so pairing by word gives up and the whole verb drops out.
        plan = {("let", eid("A")): ("+", {"aaaaaa"}), ("let", eid("B")): ("+", {"bbbbbb"})}
        old = {"let", "leta", "letu"}
        entries, kept = cut(["let/ABC"], plan)
        self.assertFalse(old & forms(entries, kept))          # the loss is real
        repaired, absent = repair(entries, kept, AFFIXES, forms=old)
        self.assertEqual(kept, ["AB"])
        self.assertTrue(old <= forms(entries, kept))
        self.assertNotIn("letom", forms(entries, kept))       # no cell it did not need
        self.assertEqual(([f for f, _, _ in repaired], absent), (["let", "leta", "letu"], []))

    def test_flag_less_form_replaced_by_a_paradigm(self):
        # spektrometrie used to be a flag-less entry; now spektrometria/U produces it.
        plan = {("dome", eid("")): None}
        entries, kept = cut(["doma/ABEP"], plan)
        self.assertNotIn("dome", forms(entries, kept))
        repaired, _ = repair(entries, kept, AFFIXES, forms={"dome"})
        self.assertEqual(kept, ["EP"])                       # the property flag stays
        self.assertEqual(repaired, [("dome", "doma", 2)])     # dome and the base doma

    def test_supplement_word_that_became_an_entry(self):
        # JavaScript was a flag-less supplement line; hunspell-sk added JavaScript/B, so the
        # line is skipped and --always (flag-less entries only) no longer holds it.
        entries, kept = cut(["Web/ABP"], {}, always={"Web"})
        self.assertEqual(kept, [None])
        repaired, _ = repair(entries, kept, AFFIXES, forms={"Web"})
        self.assertEqual(kept, ["P"])
        self.assertEqual(repaired, [("Web", "Web", 1)])

    def test_cheapest_cell_wins(self):
        # strom is produced by both entries; the flag-less one costs nothing extra.
        entries, kept = cut(["stro/ABC", "strom"], {})
        repaired, _ = repair(entries, kept, AFFIXES, forms={"strom"})
        self.assertEqual(kept, [None, ""])
        self.assertEqual(entry_lines(entries, kept), ["strom"])
        self.assertEqual(repaired, [("strom", "strom", 1)])

    def test_prefix_and_suffix_pair(self):
        entries, kept = cut(["hrad/ABN"], {("hrad", eid("ABN")): ("+", {"aaaaaa"})})
        self.assertNotIn("nehradu", forms(entries, kept))
        repair(entries, kept, AFFIXES, forms={"nehradu"})
        self.assertIn("nehradu", forms(entries, kept))
        self.assertEqual(sorted(kept[0]), ["A", "B", "N"])

    def test_must_keep_words_and_words_the_source_lacks(self):
        # každého is gone from the source itself: nothing to repair, it must be reported.
        entries, kept = cut(["Oravu/P", "dom/ABC"], {("dom", eid("ABC")): ("+", {"aaaaaa"})})
        repaired, absent = repair(entries, kept, AFFIXES, words=["domu", "oravu", "každého"])
        self.assertIn("domu", forms(entries, kept))
        self.assertIn("Oravu", forms(entries, kept))          # capitalised, as mustkeep counts
        self.assertEqual(absent, ["každého"])
        self.assertEqual(sorted(f for f, _, _ in repaired), ["Oravu", "domu"])

    def test_forms_the_source_removed_are_not_reported(self):
        entries, kept = cut(["dom/A"], {("dom", eid("A")): None})
        self.assertEqual(repair(entries, kept, AFFIXES, forms={"domček"}), ([], []))

    def test_nothing_missing_changes_nothing(self):
        plan = {("dom", eid("ABC")): ("+", {"aaaaaa"})}
        entries, kept = cut(["dom/ABC"], plan)
        before = list(kept)
        self.assertEqual(repair(entries, kept, AFFIXES, forms={"dom", "doma"}, words=["dom"]),
                         ([], []))
        self.assertEqual(kept, before)


if __name__ == "__main__":
    unittest.main()
