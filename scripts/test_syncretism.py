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
"""Tests for the case syncretism of aff2annotations.py and the case properties of dic2dict.py.

    python3 -m unittest discover -s scripts -p 'test_*.py'
"""
import os
import sys
import tempfile
import unittest
from collections import OrderedDict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import aff2annotations as a2a  # noqa: E402
import dic2dict  # noqa: E402


def rule(add, *tags):
    return {"remove": "", "add": add, "condition": ".", "tags": [("is", t) for t in tags]}


def cases(morph, kind="noun"):
    c = morph[kind]["case"]
    return set(c if isinstance(c, list) else [c])


def split(flag, rules):
    affixes = OrderedDict([(flag, {"kind": "suffix", "cross_product": True, "rules": rules,
                                   "comment": None})])
    return a2a.split_for_morphology(affixes, "full")[0]


class Syncretism(unittest.TestCase):
    def test_masculine_inanimate_u_is_genitive_dative_locative(self):
        # "roku": hunspell-sk tags the -u rule with one case only.
        new = split("B", [rule("u", "dative")])
        sub = [v for k, v in new.items() if v.get("morphology")][0]
        self.assertEqual(cases(sub["morphology"]), {"Genitive", "Dative", "Locative"})
        # The description says what the sub-class carries.
        self.assertIn("case: Genitive/Dative/Locative,", sub["comment"])

    def test_each_rule_gets_only_the_cases_of_its_own_ending(self):
        # "hradu" is G, D and L, "hrade" only L: one tag, two sub-classes.
        new = split("B", [rule("u", "locative"), rule("e", "locative")])
        got = {v["rules"][0]["add"]: cases(v["morphology"])
               for v in new.values() if v.get("morphology")}
        self.assertEqual(got, {"u": {"Genitive", "Dative", "Locative"}, "e": {"Locative"}})

    def test_rules_that_make_the_same_form_are_merged(self):
        # hunspell-sk has one rule per case for "roku".
        subs = [v for v in split("B", [rule("u", "genitive"), rule("u", "dative"),
                                       rule("u", "locative")]).values() if v.get("morphology")]
        self.assertEqual([len(v["rules"]) for v in subs], [1])

    def test_slips_in_the_tags_of_nouns(self):
        # "politikmi" without is:plural, "pôrode" as a dative.
        sub = [v for v in split("C", [rule("mi", "instrumental")]).values()
               if v.get("morphology")][0]
        self.assertEqual(sub["morphology"]["noun"]["number"], "Plural")
        sub = [v for v in split("B", [rule("e", "dative")]).values() if v.get("morphology")][0]
        self.assertEqual(cases(sub["morphology"]), {"Locative"})

    def test_genitive_a_stays_genitive(self):
        sub = [v for v in split("B", [rule("a", "genitive")]).values() if v.get("morphology")][0]
        self.assertEqual(cases(sub["morphology"]), {"Genitive"})

    def test_dative_plural_om_is_also_instrumental_singular(self):
        # "rastom": the instrumental rules of B do not cover -st, the dative plural one does.
        sub = [v for v in split("B", [rule("om", "dative", "plural")]).values()
               if v.get("morphology")][0]
        noun = sub["morphology"]["noun"]
        self.assertEqual(cases(sub["morphology"]), {"Dative", "Instrumental"})
        self.assertEqual(noun["number"], ["Singular", "Plural"])

    def test_personal_masculine_accusative_is_genitive(self):
        sub = [v for v in split("C", [rule("a", "genitive")]).values() if v.get("morphology")][0]
        self.assertEqual(cases(sub["morphology"]), {"Genitive", "Accusative"})

    def test_feminine_ej_adjective_is_genitive_dative_locative(self):
        sub = [v for v in split("Y", [rule("ej", "genitive", "feminine")]).values()
               if v.get("morphology")][0]
        self.assertEqual(cases(sub["morphology"], "adjective"),
                         {"Genitive", "Dative", "Locative"})

    def test_the_ending_of_an_adjective_decides_not_the_tag(self):
        def adjective(add, *tags, **r):
            sub = [v for v in split("Y", [dict(rule(add, *tags), **r)]).values()
                   if v.get("morphology")][0]
            agr = sub["morphology"]["adjective"]
            return [set(x if isinstance(x, list) else [x])
                    for x in (agr["case"], agr["number"], agr["gender"])]
        both, every = {"Singular", "Plural"}, {"Masculine", "Feminine", "Neuter"}
        nom_acc = {"Nominative", "Accusative"}
        # "veľké": hunspell-sk has only the plural.
        self.assertEqual(adjective("é", "feminine", "nominative", "plural",
                                   remove="ý", condition="ý"), [nom_acc, both, every])
        # "otcovej" tagged as an accusative.
        self.assertEqual(adjective("ej", "feminine", "accusative", condition="ov"),
                         [{"Genitive", "Dative", "Locative"}, {"Singular"}, {"Feminine"}])
        # "otcove" is plural only; its neuter singular is "otcovo".
        self.assertEqual(adjective("e", "neuter", "nominative", "plural", condition="ov"),
                         [nom_acc, {"Plural"}, every])
        # "cudzích": the rule adds "ch" to the "í" it keeps.
        self.assertEqual(adjective("ch", "masculine", "genitive", "plural", condition="í"),
                         [{"Genitive", "Accusative", "Locative"}, {"Plural"}, every])
        # "dobrú"
        self.assertEqual(adjective("ú", "feminine", "accusative", remove="ý", condition="ý"),
                         [{"Accusative"}, {"Singular"}, {"Feminine"}])

    def test_adverbs_of_the_adjective_class_have_no_case(self):
        r = dict(rule("ejšie"), tags=[("po", "adverb")])
        self.assertEqual([v for v in split("Y", [r]).values() if v.get("morphology")], [])

    def test_feminine_genitive_singular_is_nominative_accusative_plural(self):
        # "ulice": genitive singular and nominative/accusative plural, but not the dative
        # ("ulici").
        sub = [v for v in split("U", [rule("e", "genitive")]).values() if v.get("morphology")][0]
        self.assertEqual(cases(sub["morphology"]), {"Nominative", "Genitive", "Accusative"})
        self.assertEqual(sub["morphology"]["noun"]["number"], ["Singular", "Plural"])

    def test_gazdina_ej_is_not_plural(self):
        sub = [v for v in split("K", [rule("ej", "genitive")]).values() if v.get("morphology")][0]
        self.assertEqual(sub["morphology"]["noun"]["number"], "Singular")

    def test_animals_accusative_is_genitive(self):
        # pes/L: "psa" is the genitive and the accusative.
        sub = [v for v in split("L", [rule("a", "genitive")]).values() if v.get("morphology")][0]
        self.assertEqual(cases(sub["morphology"]), {"Genitive", "Accusative"})

    def test_base_forms_that_equal_the_accusative(self):
        self.assertEqual(set(a2a.syncretic_base("B", a2a.base_morphology("B", "full"))
                             ["noun"]["case"]), {"Nominative", "Accusative"})
        self.assertEqual(a2a.syncretic_base("z", a2a.base_morphology("z", "full"))
                         ["noun"]["case"], "Nominative")       # žena ≠ ženu
        self.assertEqual(a2a.syncretic_base("C", a2a.base_morphology("C", "full"))
                         ["noun"]["case"], "Nominative")       # chlap ≠ chlapa


class CaseProperties(unittest.TestCase):
    def test_flag_less_lines_with_a_case_get_its_property_flag(self):
        with tempfile.TemporaryDirectory() as d:
            dic = os.path.join(d, "t.dic")
            with open(dic, "w", encoding="utf-8") as f:
                f.write("3\njeho\t po:pronoun is:3rd_person is:genitive\n"
                        "jeho\t po:pronoun is:3rd_person is:accusative\ntom\n")
            rows = list(dic2dict.parse_dic(dic, with_cases=True))
        self.assertEqual([r[3] for r in rows], [["genitive"], ["accusative"], []])
        self.assertEqual(a2a.CASE_PROPERTY_FLAG["Genitive"], chr(0xE801))
        ann = a2a.build_annotations(OrderedDict(), case_properties=True)
        meta = ann["properties"][a2a.CASE_PROPERTY_FLAG["Accusative"]]["metadata"]
        self.assertEqual(meta["morphology"]["noun"]["case"], "Accusative")


if __name__ == "__main__":
    unittest.main()
