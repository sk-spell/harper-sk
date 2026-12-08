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
"""Tests for apply_plan.apply: matching planned entries to the source.

    python3 -m unittest discover -s scripts -p 'test_*.py'
"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from apply_plan import apply, entry_id  # noqa: E402

# Flag character -> class code, as class_codes() builds it from annotations.json.
# 'P' is a property flag: it has no class code and always stays.
CODES = {"A": "aaaaaa", "B": "bbbbbb", "C": "cccccc", "D": "dddddd"}


def eid(flags):
    return entry_id(flags, CODES)


class ApplyPlan(unittest.TestCase):
    def test_exact_match_whole_and_partial(self):
        plan = {("pes", eid("AB")): None,
                ("mačka", eid("ABC")): ("+", {"aaaaaa", "cccccc"}),
                ("dom", eid("AB")): ("-", {"bbbbbb"})}
        out, by_word, lost = apply(["pes/AB", "mačka/ABCP", "dom/AB", "strom/A"], plan, CODES)
        self.assertEqual(out, ["pes/AB", "mačka/ACP", "dom/A"])
        self.assertEqual((by_word, lost), (0, []))

    def test_changed_flags_match_by_word(self):
        # hunspell-sk added class D to the entry: its id changed, the plan still applies.
        plan = {("jazyk", eid("AB")): ("+", {"aaaaaa"}),
                ("skôr", eid("A")): ("-", {"bbbbbb"})}
        out, by_word, lost = apply(["jazyk/ABD", "skôr/ABD"], plan, CODES)
        # A new class stays out of a '+' entry and in a '-' entry.
        self.assertEqual(out, ["jazyk/A", "skôr/AD"])
        self.assertEqual((by_word, lost), (2, []))

    def test_always_keeps_flag_less_supplement_entries(self):
        # data/supplement.tsv: a flag-less entry no plan names stays; one with affix classes
        # does not, and an unlisted flag-less entry does not either.
        plan = {("pes", eid("AB")): None}
        out, by_word, lost = apply(["pes/AB", "ten/P", "našom", "dom/A", "mačka"], plan, CODES,
                                   always={"ten", "našom", "dom"})
        self.assertEqual(out, ["pes/AB", "ten/P", "našom"])
        self.assertEqual((by_word, lost), (0, []))

    def test_whole_entry_matched_by_word_stays_whole(self):
        plan = {("prv", eid("A")): None}
        out, by_word, lost = apply(["prv/AB"], plan, CODES)
        self.assertEqual((out, by_word, lost), (["prv/AB"], 1, []))

    def test_ambiguous_homographs_are_reported_lost(self):
        # Two planned homographs, both changed: pairing by word would be a guess.
        plan = {("viac", eid("A")): None, ("viac", eid("B")): None}
        out, by_word, lost = apply(["viac/AC", "viac/BC"], plan, CODES)
        self.assertEqual((out, by_word), ([], 0))
        self.assertEqual(lost, sorted([("viac", eid("A")), ("viac", eid("B"))]))

    def test_one_homograph_matches_exactly_the_other_by_word(self):
        plan = {("ten", eid("A")): None, ("ten", eid("B")): ("+", {"bbbbbb"})}
        out, by_word, lost = apply(["ten/A", "ten/BC"], plan, CODES)
        self.assertEqual(out, ["ten/A", "ten/B"])
        self.assertEqual((by_word, lost), (1, []))

    def test_unplanned_entry_of_a_planned_word_is_not_taken(self):
        # A new homograph next to one that still matches: the plan does not cover it.
        plan = {("tomu", eid("A")): None}
        out, by_word, lost = apply(["tomu/A", "tomu/C"], plan, CODES)
        self.assertEqual((out, by_word, lost), (["tomu/A"], 0, []))

    def test_word_removed_from_source_is_not_reported(self):
        plan = {("tomus", eid("A")): None}
        out, by_word, lost = apply(["iný/A"], plan, CODES)
        self.assertEqual((out, by_word, lost), ([], 0, []))


if __name__ == "__main__":
    unittest.main()
