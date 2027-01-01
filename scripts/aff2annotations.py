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
#
# NOTE: this script only *generates* data. The generated dictionary data is
# derived from sk-spell/hunspell-sk and stays under MPL-2.0 — see NOTICE.
"""
aff2annotations.py — translate hunspell sk_SK.aff into Harper annotations.json.

Mapping (hunspell → Harper):
    SFX/PFX <flag> Y|N <count>          → affixes[<flag>].kind = suffix|prefix,
                                          cross_product = (Y == true)
    SFX <flag> <remove> <add> <cond> …  → replacements[] {remove, add, condition}
    "0"                                  → "" (hunspell's zero means empty string)
    <add>/<cont>                         → the continuation flag is stripped (Harper has
                                          no concept of it) and counted in the stats
    po:<pos> on a rule                   → target[].metadata (part of speech of the result)

Morphology (--morphology verbs|full, off by default):
    Harper attaches `target` metadata to a whole affix class, never to a single rule,
    while hunspell-sk tags each rule with its own case, number, gender or person
    (`is:genitive is:plural`). To carry those tags across, every class is split into
    sub-classes, one per distinct tag signature, each under a new flag taken from the
    Unicode Private Use Area (U+E000…). dic2dict.py replaces the original flag on each
    entry with the flags of its sub-classes, so the set of word forms does not change.
    `verbs` emits only what Harper already understands (person, number, imperative mood,
    gender of the past tense). `full` adds noun and adjective case, number, gender and
    animacy, which need the Locative/Instrumental/Vocative cases, the animacy axis and
    the adjective slot proposed in Dronakurl/harper#11.
    No affix rule produces the dictionary entry itself, so with `full` the base form gets
    its morphology from the class through `base_metadata`: nominative singular for nouns
    (nominative plural for the plurale tantum classes Q and q), nominative singular
    masculine for adjectives. Harper merges `base_metadata` into the entry only, never
    into the forms built from it.

A note on CIRCUMFIX: sk_SK.aff declares `CIRCUMFIX s`, and flag `s` appears as a
continuation on PFX F (naj-/najne-). Harper does not support circumfixes, so those
rules are flagged here and handled by the equivalence test, not by this script.

Usage: aff2annotations.py <sk_SK.aff> [-o annotations.json] [--stats]
                          [--morphology none|verbs|full]
"""
import argparse, json, re, sys
from collections import OrderedDict, Counter

# hunspell po: → Harper `DictWordMetadata` (authoritative: harper-core/src/dict_word_metadata.rs).
# ⚠️ Mind the types: noun/pronoun/verb/adjective/adverb/conjunction/determiner are
# Option<...Data> (i.e. a MAP), but `preposition` is a plain `bool`. Harper has NO fields
# for interjection/particle/numeral/acronym — those go through the generic
# `pos_tag: Option<UPOS>` (variants in harper-pos-utils/src/upos.rs: ADJ ADP ADV AUX CCONJ
#  DET INTJ NOUN NUM PART PRON PROPN PUNCT SCONJ SYM VERB X).
POS_MAP = {
    'noun':         {'noun': {}},
    'verb':         {'verb': {}},
    'adjective':    {'adjective': {}},
    'adverb':       {'adverb': {}},
    'pronoun':      {'pronoun': {}},
    'conjunction':  {'conjunction': {}},
    'preposition':  {'preposition': True},              # a bool, NOT a map
    'interjection': {'pos_tag': 'INTJ'},
    'particle':     {'pos_tag': 'PART'},
    'number':       {'pos_tag': 'NUM'},
    'acronym':      {'noun': {'is_proper': True}, 'pos_tag': 'PROPN'},
    'participle':   {'verb': {}},
    'adjectiv':     {'adjective': {}},                  # typo in the source sk_SK.dic (once)
}

# Licence header for the generated data. JSON has no comments, but Harper deserializes
# `HumanReadableAttributeList` without `deny_unknown_fields`, so an unknown top-level
# key "#" is silently ignored by serde.
# (verified: harper-core/src/spell/rune/attribute_list.rs:275-279)
DATA_HEADER = [
    "Slovak dictionary data for Harper — affix annotations.",
    "Derived from sk-spell/hunspell-sk <https://github.com/sk-spell/hunspell-sk>",
    "by Zdenko Podobný and contributors.",
    "SPDX-License-Identifier: MPL-2.0",
    "This Source Code Form is subject to the terms of the Mozilla Public License,",
    "v. 2.0. If a copy of the MPL was not distributed with this file, You can",
    "obtain one at <https://mozilla.org/MPL/2.0/>.",
    "GENERATED FILE — do not edit by hand. Rebuild with scripts/aff2annotations.py.",
]

def _aff_encoding(raw):
    """The encoding named by the SET directive (hunspell default: ISO-8859-1)."""
    for line in raw.decode('latin-1').splitlines():
        parts = line.split()
        if len(parts) >= 2 and parts[0] == 'SET':
            name = parts[1].upper().replace('UTF8', 'UTF-8')
            return {'ISO8859-1': 'iso-8859-1', 'ISO8859-2': 'iso-8859-2',
                    'ISO8859-15': 'iso-8859-15', 'MICROSOFT-CP1251': 'cp1251',
                    'KOI8-R': 'koi8-r', 'KOI8-U': 'koi8-u'}.get(name, name.lower())
    return 'iso-8859-1'


def _map_group(spec):
    """One MAP entry: single characters, or several characters in parentheses.

    'aáä' -> ['a', 'á', 'ä'];  '(hc)(ch)' -> ['hc', 'ch'];  'ß(ss)' -> ['ß', 'ss']
    """
    group, i = [], 0
    while i < len(spec):
        if spec[i] == '(':
            j = spec.index(')', i)
            group.append(spec[i + 1:j])
            i = j + 1
        else:
            group.append(spec[i])
            i += 1
    return group


def parse_suggestion_hints(path):
    """Import hunspell's suggestion directives from any .aff file.

    Returns the `suggestions` section for annotations.json, with only the
    directives the file has:
      rep  -- REP pairs [from, to]; '^'/'$' anchor to the word start/end and
              '_' stands for a space, exactly as in hunspell
      map  -- MAP groups of related characters or character sequences
      key  -- KEY keyboard rows (hunspell's '|' separator)
      try  -- TRY characters, most frequent first
    The language does not matter: the file's own SET encoding is honoured.
    """
    with open(path, 'rb') as f:
        raw = f.read()
    text = raw.decode(_aff_encoding(raw))
    hints = OrderedDict()
    rep, maps = [], []
    for line in text.splitlines():
        parts = line.split('#', 1)[0].split() if not line.lstrip().startswith('#') else []
        if not parts:
            continue
        # The first REP/MAP line holds the entry count only.
        if parts[0] == 'REP' and len(parts) >= 3:
            rep.append([parts[1], parts[2]])
        elif parts[0] == 'MAP' and len(parts) >= 2 and not parts[1].isdigit():
            maps.append(_map_group(parts[1]))
        elif parts[0] == 'KEY' and len(parts) >= 2:
            hints['key'] = parts[1].split('|')
        elif parts[0] == 'TRY' and len(parts) >= 2:
            hints['try'] = parts[1]
    if rep:
        hints['rep'] = rep
    if maps:
        hints['map'] = maps
    order = ['rep', 'map', 'key', 'try']
    return OrderedDict((k, hints[k]) for k in order if k in hints)


HEADER_RE = re.compile(r'^(SFX|PFX)\s+(\S+)\s+([YN])\s+(\d+)')
TAG_RE = re.compile(r'\b(po|is|ts|tp):([a-z_0-9]+)')


def parse_aff(path):
    """Return (affixes_raw, stats). affixes_raw: flag → dict(kind, cross, rules[])."""
    affixes = OrderedDict()
    stats = Counter()
    current = None
    with open(path, encoding='utf-8') as f:
        for raw in f:
            line = raw.rstrip('\n')
            if not line or line.lstrip().startswith('#'):
                continue
            m = HEADER_RE.match(line)
            if m:
                kind_tok, flag, cross, _cnt = m.groups()
                current = flag
                affixes[flag] = {
                    'kind': 'suffix' if kind_tok == 'SFX' else 'prefix',
                    'cross_product': cross == 'Y',
                    'rules': [],
                    'comment': line.split('#', 1)[1].strip() if '#' in line else '',
                }
                continue
            # a rule line
            parts = line.split('#', 1)[0].split()
            if len(parts) < 4 or parts[0] not in ('SFX', 'PFX'):
                continue
            flag = parts[1]
            if flag not in affixes:
                stats['rule_without_header'] += 1
                continue
            remove, add, cond = parts[2], parts[3], parts[4] if len(parts) > 4 else '.'
            tags = TAG_RE.findall(' '.join(parts[4:]))
            # continuation flag inside add:  "naj/s" → add="naj", cont="s"
            cont = ''
            if '/' in add:
                add, cont = add.split('/', 1)
                stats['continuation_flags'] += 1
            affixes[flag]['rules'].append({
                'remove': '' if remove == '0' else remove,
                'add': '' if add == '0' else add,
                'condition': cond,
                'tags': tags,
                'cont': cont,
            })
            stats['rules'] += 1
    return affixes, stats


def target_from_tags(rules):
    """If every rule in the class agrees on a part of speech, put it in target."""
    poss = {t[1] for r in rules for t in r['tags'] if t[0] == 'po'}
    if len(poss) == 1:
        pos = poss.pop()
        if pos in POS_MAP:
            return [{'metadata': dict(POS_MAP[pos])}]
    return []


# --- morphology ---------------------------------------------------------------------
#
# The class → word class / gender / animacy tables follow doc/Flagy.Hints.md of
# hunspell-sk, checked against the class headers and rule tags of sk_SK.aff
# (Flagy.Hints.md reuses some letters, e.g. `b` and `P`; the .aff is authoritative).
# Harper's variant names are kept in one place so they can follow Dronakurl/harper#11.

NOUN_CLASSES = {
    # flag: (gender, animacy)  — None = not determined by the class
    'c': ('Masculine', 'Personal'),    # vz. chlap, N pl. -ia
    'C': ('Masculine', 'Personal'),    # vz. chlap, N pl. -i
    'H': ('Masculine', 'Personal'),    # vz. hrdina
    'B': ('Masculine', 'Inanimate'),   # vz. dub
    'b': ('Masculine', 'Inanimate'),   # vz. dub, G -u, L -e
    'O': ('Masculine', 'Inanimate'),   # vz. dub, -ok, -el, -ol…
    'J': ('Masculine', 'Inanimate'),   # vz. stroj
    'L': ('Masculine', None),          # chlap and dub/stroj alike, some animals
    'z': ('Feminine', None),           # vz. žena, singular
    'Z': ('Feminine', None),           # vz. žena, plural
    'U': ('Feminine', None),           # vz. ulica
    'D': ('Feminine', None),           # vz. dlaň, idea
    'K': ('Feminine', None),           # vz. gazdiná, kosť
    'M': ('Neuter', None),             # vz. mesto
    'S': ('Neuter', None),             # vz. srdce
    'V': ('Neuter', None),             # vz. vysvedčenie
    'A': ('Neuter', None),             # vz. dievča
    'Q': (None, None),                 # plurale tantum (gender on the rule)
    'q': (None, None),                 # plurale tantum (gender on the rule)
}
PLURALE_TANTUM = {'Q', 'q'}
ADJECTIVE_CLASSES = {'Y', 'I', 'P'}
VERB_CLASSES = {'E', 'R', 'W', 'T', 'X'}

CASE = {'nominative': 'Nominative', 'genitive': 'Genitive', 'dative': 'Dative',
        'accusative': 'Accusative', 'locative': 'Locative',
        'instrumental': 'Instrumental', 'vocative': 'Vocative'}
GENDER = {'masculine': 'Masculine', 'feminine': 'Feminine', 'neuter': 'Neuter'}
PERSON = {'1st_person': 'First', '2nd_person': 'Second', '3rd_person': 'Third'}

# First flag handed out to a sub-class. Private Use Area: never a letter, never '/'
# or '#', which Harper's word list treats specially.
SPLIT_FLAG_BASE = 0xE000

# Property flags for the case of a flag-less form. hunspell-sk writes many pronoun forms
# as their own lines with a case tag, one line per case ("jeho po:pronoun … is:genitive",
# "jeho … is:accusative"); dic2dict.py gives such a line the flag of its case, and the
# readings of all lines of a form merge. Far above the sub-class flags (SPLIT_FLAG_BASE).
CASE_PROPERTY_FLAG = {case: chr(0xE800 + i) for i, case in enumerate(CASE.values())}


def rule_morphology(flag, is_tags, scope):
    """Harper `morphology` for one rule of class `flag`, or None if it says nothing."""
    is_ = set(is_tags)
    number = 'Plural' if 'plural' in is_ else 'Singular'
    if flag in VERB_CLASSES:
        persons = [PERSON[t] for t in PERSON if t in is_]
        if 'participle' in is_ or not (persons or 'past' in is_):
            return None
        agr = OrderedDict()
        # A Slovak l-participle ("robil", "robila") does not mark person by itself;
        # the auxiliary does ("robila som"). hunspell-sk tags first and second person
        # only on the masculine -l form, so the past tense leaves person unknown.
        if persons and 'past' not in is_:
            agr['person'] = persons[0] if len(persons) == 1 else persons
        agr['number'] = number
        genders = [GENDER[t] for t in GENDER if t in is_]
        if genders:
            agr['gender'] = genders[0]
        out = OrderedDict([('verb', agr)])
        if 'imperative' in is_:
            out['mood'] = 'Imperative'
        return out
    if scope != 'full':
        return None
    cases = [CASE[t] for t in CASE if t in is_]
    if not cases:
        return None
    agr = OrderedDict([('case', cases[0] if len(cases) == 1 else cases), ('number', number)])
    genders = [GENDER[t] for t in GENDER if t in is_]
    if flag in NOUN_CLASSES:
        gender, animacy = NOUN_CLASSES[flag]
        gender = genders[0] if genders else gender
        if gender:
            agr['gender'] = gender
        if animacy:
            agr['animacy'] = animacy
        return OrderedDict([('noun', agr)])
    return None


# What the ending of an adjective says: (ending, cases, numbers, genders), the first match
# counts. The ending settles all three, so the tags of hunspell-sk are not needed here; they
# have gaps (no neuter singular for "veľké") and slips ("otcovej" as an accusative).
_ALL_GENDERS = ('Masculine', 'Feminine', 'Neuter')
_MASC_NEUT = ('Masculine', 'Neuter')
_BOTH = ('Singular', 'Plural')
_NOM_ACC = ('Nominative', 'Accusative')
ADJECTIVE_ENDINGS = [
    ('ých|ych|ích|ich', ('Genitive', 'Accusative', 'Locative'), ('Plural',), _ALL_GENDERS),
    ('ými|ymi|ími|imi', ('Instrumental',), ('Plural',), _ALL_GENDERS),
    ('ým|ym|ím|im', ('Dative', 'Instrumental'), _BOTH, _ALL_GENDERS),
    ('ho', ('Genitive', 'Accusative'), ('Singular',), _MASC_NEUT),
    ('mu', ('Dative',), ('Singular',), _MASC_NEUT),
    ('ej', ('Genitive', 'Dative', 'Locative'), ('Singular',), ('Feminine',)),
    ('om', ('Locative',), ('Singular',), _MASC_NEUT),
    ('ou', ('Instrumental',), ('Singular',), ('Feminine',)),
    ('ú|u', ('Accusative',), ('Singular',), ('Feminine',)),
    ('á|a', ('Nominative',), ('Singular',), ('Feminine',)),
    # possessives: "otcovo" (one), "otcove" (more)
    ('o', _NOM_ACC, ('Singular',), ('Neuter',)),
    ('(?:ov|in)e', _NOM_ACC, ('Plural',), _ALL_GENDERS),
    ('é|e', _NOM_ACC, _BOTH, _ALL_GENDERS),
    # comparatives: "krajší dom", "krajší muži"
    ('ší', _NOM_ACC, _BOTH, ('Masculine',)),
    ('í|i', ('Nominative',), ('Plural',), ('Masculine',)),
    ('ý|y', _NOM_ACC, ('Singular',), ('Masculine',)),
]
ADJECTIVE_ENDINGS = [(re.compile(f'(?:{e})$'), *rest) for e, *rest in ADJECTIVE_ENDINGS]

# Nouns that decline like adjectives and have their rules in an adjective class: "gazdiná"
# and "vreckové". Here the accusative plural is the nominative.
ADJECTIVAL_NOUN_ENDINGS = [
    ('ých', ('Genitive', 'Locative'), ('Plural',)),
    ('ien|ín', ('Genitive',), ('Plural',)),
    ('ách', ('Locative',), ('Plural',)),
    ('ými|ami', ('Instrumental',), ('Plural',)),
    ('ám', ('Dative',), ('Plural',)),
    ('ho', ('Genitive',), ('Singular',)),
    ('mu', ('Dative',), ('Singular',)),
    ('ej', ('Genitive', 'Dative', 'Locative'), ('Singular',)),
    ('om', ('Locative',), ('Singular',)),
    ('ou', ('Instrumental',), ('Singular',)),
    ('ú', ('Accusative',), ('Singular',)),
    ('é', _NOM_ACC, ('Plural',)),
]
ADJECTIVAL_NOUN_ENDINGS = [(re.compile(f'(?:{e})$'), *rest)
                           for e, *rest in ADJECTIVAL_NOUN_ENDINGS]


def form_ending(rule):
    """The end of the forms `rule` makes: what stays of its condition, and what it adds."""
    kept = re.sub(r'.*\]', '', rule['condition'])
    kept = '' if kept == '.' else kept
    return kept[:len(kept) - len(rule['remove'])] + rule['add'] if rule['remove'] else \
        kept + rule['add']


def _one_or_list(values):
    return values[0] if len(values) == 1 else list(values)


def adjective_morphology(rule):
    """Harper `morphology` of the forms a rule of an adjective class makes, or None."""
    pos = {v for k, v in rule['tags'] if k == 'po'}
    if 'adverb' in pos:
        return None
    ending = form_ending(rule)
    if 'noun' in pos:
        gender = 'Neuter' if rule['condition'].endswith('é') else 'Feminine'
        for pattern, cases, numbers in ADJECTIVAL_NOUN_ENDINGS:
            if pattern.search(ending):
                return OrderedDict([('noun', OrderedDict([
                    ('case', _one_or_list(cases)), ('number', _one_or_list(numbers)),
                    ('gender', gender)]))])
        if gender == 'Neuter' and ending.endswith('ým'):
            return OrderedDict([('noun', OrderedDict([
                ('case', ['Dative', 'Instrumental']), ('number', list(_BOTH)),
                ('gender', gender)]))])
        if ending.endswith('ým'):
            return OrderedDict([('noun', OrderedDict([
                ('case', 'Dative'), ('number', 'Plural'), ('gender', gender)]))])
        return None
    for pattern, cases, numbers, genders in ADJECTIVE_ENDINGS:
        if pattern.search(ending):
            return OrderedDict([('adjective', OrderedDict([
                ('case', _one_or_list(cases)), ('number', _one_or_list(numbers)),
                ('gender', _one_or_list(genders))]))])
    return None


def base_morphology(flag, scope):
    """Harper `morphology` of the dictionary entry itself for class `flag`, or None.

    The entry is the lemma of its paradigm: nominative singular for a noun (plural for
    plurale tantum), nominative singular masculine for an adjective.
    """
    if scope != 'full':
        return None
    if flag in NOUN_CLASSES:
        gender, animacy = NOUN_CLASSES[flag]
        agr = OrderedDict([('case', 'Nominative'),
                           ('number', 'Plural' if flag in PLURALE_TANTUM else 'Singular')])
        if gender:
            agr['gender'] = gender
        if animacy:
            agr['animacy'] = animacy
        return OrderedDict([('noun', agr)])
    if flag in ADJECTIVE_CLASSES:
        return OrderedDict([('adjective', OrderedDict([
            ('case', 'Nominative'),
            # "ďalší dom", "ďalší muži"
            ('number', list(_BOTH) if flag in ('I', 'P') else 'Singular'),
            ('gender', 'Masculine')]))])
    return None


# --- syncretism ---------------------------------------------------------------------
#
# hunspell-sk makes each form with one rule, tagged with one case, so a form that several
# cases share in its declension pattern ("roku": G, D and L singular; "utorok": N and A)
# carries only one of them. The tables below add the others from the declension patterns of
# Slovak: they depend on the class (gender, animacy), the number and the ending of the form,
# never on single words. Each rule is completed by itself, and the sub-classes are made from
# the result, so "hrade" (L) does not get the cases of "hradu" (G, D, L). Adjectives do not
# need this: see ADJECTIVE_ENDINGS.

def _syncretic_noun(flag, gender, animacy, number, cases, ending):
    out = set(cases)
    non_personal = animacy != 'Personal' and gender is not None
    if flag == 'L' and out & {'Genitive', 'Accusative'}:
        # Animals and the like (pes, had, vôl): the accusative is the genitive.
        out |= {'Genitive', 'Accusative'}
    if number == 'Plural':
        if non_personal and animacy is not None or gender in ('Feminine', 'Neuter'):
            if out & {'Nominative', 'Accusative'}:
                out |= {'Nominative', 'Accusative'}
        if animacy == 'Personal' and out & {'Genitive', 'Accusative'}:
            out |= {'Genitive', 'Accusative'}
        return out
    if gender == 'Neuter' or (gender == 'Masculine' and animacy == 'Inanimate'):
        if out & {'Nominative', 'Accusative'}:
            out |= {'Nominative', 'Accusative'}
    if gender == 'Masculine' and animacy == 'Inanimate' and ending.endswith('u') \
            and out & {'Genitive', 'Dative', 'Locative'}:
        out |= {'Genitive', 'Dative', 'Locative'}
    if gender == 'Neuter' and ending.endswith('u') and out & {'Dative', 'Locative'}:
        out |= {'Dative', 'Locative'}
    if animacy == 'Personal':
        if out & {'Genitive', 'Accusative'} and not ending.endswith('u'):
            out |= {'Genitive', 'Accusative'}
        if ending.endswith('ovi') and out & {'Dative', 'Locative'}:
            out |= {'Dative', 'Locative'}
    if gender == 'Feminine':
        if flag in ('D', 'K') and ending.endswith(('i', 'ej')) \
                and out & {'Genitive', 'Dative', 'Locative'}:
            out |= {'Genitive', 'Dative', 'Locative'}
        elif ending.endswith(('e', 'i')) and out & {'Dative', 'Locative'}:
            out |= {'Dative', 'Locative'}
    return out


def _case_value(cases):
    ordered = [CASE[t] for t in CASE if CASE[t] in cases]
    return ordered[0] if len(ordered) == 1 else ordered


def syncretic_morphology(flag, morph, rule):
    """`morph` of a noun `rule` with the other cases its forms share in their pattern."""
    agr = morph.get('noun')
    if not agr or 'case' not in agr:
        return morph
    ending = form_ending(rule)
    cases = set(agr['case'] if isinstance(agr['case'], list) else [agr['case']])
    # Slips of hunspell-sk: "politikmi" tagged as singular, "pôrode" and "vplyve" not as a
    # locative.
    if ending.endswith('mi') and cases == {'Instrumental'}:
        agr = OrderedDict(agr, number='Plural')
    if agr.get('animacy') == 'Inanimate' and agr['number'] == 'Singular' \
            and ending.endswith('e') and cases <= {'Genitive', 'Dative'}:
        cases = {'Locative'}
    numbers = {agr['number']}
    extra = _syncretic_noun(flag, agr.get('gender'), agr.get('animacy'), agr['number'], cases,
                            ending)
    # Feminine nouns: the genitive singular is the nominative and accusative plural
    # ("obce", "ženy", "ulice", "kosti"), but not the adjectival -ej of gazdiná.
    if agr.get('gender') == 'Feminine' and agr['number'] == 'Singular' \
            and 'Genitive' in cases and ending.endswith(('y', 'e', 'i')):
        extra |= {'Nominative', 'Accusative'}
        numbers.add('Plural')
    # -om is the instrumental singular and the dative plural of masculine and neuter nouns
    # ("rastom"); hunspell-sk often has only one of the two rules for a word.
    if agr.get('gender') in ('Masculine', 'Neuter') and ending.endswith('om'):
        if agr['number'] == 'Plural' and 'Dative' in cases:
            extra.add('Instrumental')
            numbers.add('Singular')
        if agr['number'] == 'Singular' and 'Instrumental' in cases:
            extra.add('Dative')
            numbers.add('Plural')
    agr = OrderedDict(agr)
    agr['case'] = _case_value(extra)
    if len(numbers) > 1:
        agr['number'] = list(_BOTH)
    return OrderedDict(morph, noun=agr)


def syncretic_base(flag, base):
    """The lemma's morphology with the accusative where it equals the nominative."""
    if not base:
        return base
    for kind in ('noun', 'adjective'):
        agr = base.get(kind)
        if not agr:
            continue
        same = (kind == 'adjective' or flag in PLURALE_TANTUM
                or agr.get('gender') == 'Neuter' or agr.get('animacy') == 'Inanimate')
        if same:
            agr = OrderedDict(agr)
            agr['case'] = ['Nominative', 'Accusative']
            base = OrderedDict(base)
            base[kind] = agr
    return base


def split_for_morphology(affixes, scope):
    """Split each class into one sub-class per morphology signature.

    Returns (new_affixes, split_map), where split_map[flag] lists the flags that replace
    `flag` on a dictionary entry. Rules that carry no morphology stay under the original
    flag, so a class without any tags is left exactly as it was. Flags are handed out in
    class order and first-occurrence order, so the output is deterministic. The morphology
    of the base form (see base_morphology) goes on the first flag that replaces `flag`, so
    every entry carrying the class gets it once.
    """
    new = OrderedDict()
    split_map = OrderedDict()
    next_flag = SPLIT_FLAG_BASE
    for flag, a in affixes.items():
        groups = OrderedDict()            # signature (json) → (morphology, rules)
        plain = []
        for r in a['rules']:
            if flag in ADJECTIVE_CLASSES and scope == 'full':
                morph = adjective_morphology(r)
            else:
                is_tags = [v for k, v in r['tags'] if k == 'is']
                morph = rule_morphology(flag, is_tags, scope)
                if morph is not None:
                    morph = syncretic_morphology(flag, morph, r)
            if morph is None:
                plain.append(r)
                continue
            key = json.dumps(morph, sort_keys=True)
            rules = groups.setdefault(key, (morph, []))[1]
            # hunspell-sk has one rule per case; those of one group make the same form.
            if not any(all(r[k] == q[k] for k in ('remove', 'add', 'condition'))
                       for q in rules):
                rules.append(r)
        base = syncretic_base(flag, base_morphology(flag, scope))
        if not groups:
            new[flag] = dict(a, base_morphology=base) if base else a
            continue
        flags = []
        if plain:
            new[flag] = dict(a, rules=plain)
            flags.append(flag)
        for morph, rules in groups.values():
            sub = chr(next_flag)
            next_flag += 1
            label = ', '.join(f"{k}: {v}" for k, v in _flatten(morph))
            new[sub] = dict(a, rules=rules,
                            comment=f"sk affix class {flag} — {label}", morphology=morph)
            flags.append(sub)
        if base:
            new[flags[0]] = dict(new[flags[0]], base_morphology=base)
        split_map[flag] = flags
    return new, split_map


def _flatten(morph):
    for k, v in morph.items():
        if isinstance(v, dict):
            yield from _flatten(v)
        else:
            yield k, '/'.join(v) if isinstance(v, list) else v


def build_annotations(affixes, source_rev='unknown', suggestions=None, case_properties=False):
    out_aff = OrderedDict()
    for flag, a in affixes.items():
        target = target_from_tags(a['rules'])
        if a.get('morphology'):
            if target:
                target[0]['metadata']['morphology'] = a['morphology']
            else:
                target = [{'metadata': {'morphology': a['morphology']}}]
        out_aff[flag] = OrderedDict([
            ('#', a['comment'] or f"sk affix class {flag}"),
            ('kind', a['kind']),
            ('cross_product', a['cross_product']),
            ('replacements', [
                OrderedDict([('remove', r['remove']),
                             ('add', r['add']),
                             ('condition', r['condition'])])
                for r in a['rules']
            ]),
            ('target', target),
            ('base_metadata', {'morphology': a['base_morphology']}
                              if a.get('base_morphology') else {}),
            ('rename_ok', True),
        ])
    # properties: part-of-speech flags used in dictionary.dict (see dic2dict.py)
    props = OrderedDict()
    for pos, meta in POS_MAP.items():
        flag = POS_FLAG.get(pos)
        if flag and flag not in props:
            props[flag] = OrderedDict([
                ('#', f'{pos} property (Slovak)'),
                ('metadata', dict(meta)),
            ])
    if case_properties:
        for case, flag in CASE_PROPERTY_FLAG.items():
            props[flag] = OrderedDict([
                ('#', f'case property {case} (flag-less forms, Slovak)'),
                ('metadata', {'morphology': {'noun': {'case': case}}}),
            ])
    out = OrderedDict([
        ('#', DATA_HEADER + [f'Source revision: {source_rev}']),
        ('affixes', out_aff),
        ('properties', props),
    ])
    # Suggestion hints (REP/MAP/KEY/TRY), read by Harper's suggestion ranking.
    # Optional: a reader that does not know the key ignores it, like "#".
    if suggestions:
        out['suggestions'] = suggestions
    return out


# Part-of-speech flags used in dictionary.dict.
# ⚠️ These MUST NOT collide with the affix flags of sk_SK.aff, which are:
#     upper case: N F Z U D K M S V A C H B J L O Q Y I P X E W T R
#     lower case: z c q b n
#     plus 's', reserved for CIRCUMFIX
# Free, and used here: a d e f g h i j k l m o
POS_FLAG = {
    'noun': 'a', 'verb': 'e', 'adjective': 'd', 'adverb': 'f',
    'pronoun': 'g', 'preposition': 'h', 'conjunction': 'i',
    'interjection': 'j', 'particle': 'k', 'number': 'l',
    'acronym': 'm', 'participle': 'o',
    'adjectiv': 'd',   # typo in the source → same flag as adjective
}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('aff')
    ap.add_argument('-o', '--out', default='annotations.json')
    ap.add_argument('--stats', action='store_true')
    ap.add_argument('--source-rev', default='unknown',
                    help='revision of the hunspell-sk source (recorded in the header)')
    ap.add_argument('--morphology', choices=('none', 'verbs', 'full'), default='none',
                    help='split classes to carry case/number/gender/person (see above); '
                         'dic2dict.py must be run with the same value')
    ap.add_argument('--no-suggestions', action='store_true',
                    help='leave out the suggestions section (REP/MAP/KEY/TRY)')
    ap.add_argument('--suggestions-only', action='store_true',
                    help='write only the suggestions section of the given .aff '
                         '(works for any hunspell dictionary)')
    a = ap.parse_args()

    if a.suggestions_only:
        with open(a.out, 'w', encoding='utf-8') as f:
            json.dump({'suggestions': parse_suggestion_hints(a.aff)}, f,
                      ensure_ascii=False, indent=2)
            f.write('\n')
        return

    affixes, stats = parse_aff(a.aff)
    if a.morphology != 'none':
        affixes, split_map = split_for_morphology(affixes, a.morphology)
        print(f"morphology ({a.morphology}): {len(split_map)} classes split into "
              f"{sum(len(v) for v in split_map.values())}", file=sys.stderr)
    # do the affix flags and the POS flags collide?
    clash = set(affixes) & set(POS_FLAG.values())
    if clash:
        # Every word of that part of speech would get the affix as well, so write nothing.
        sys.exit(f"{a.aff}: affix flags {sorted(clash)} are part-of-speech flags here — "
                 f"change them in POS_FLAG, here and in dic2dict.py")

    suggestions = None if a.no_suggestions else parse_suggestion_hints(a.aff)
    ann = build_annotations(affixes, a.source_rev, suggestions,
                            case_properties=a.morphology == 'full')
    with open(a.out, 'w', encoding='utf-8') as f:
        json.dump(ann, f, ensure_ascii=False, indent=2)
        f.write('\n')

    print(f"affix classes: {len(ann['affixes'])}  properties: {len(ann['properties'])}", file=sys.stderr)
    if 'suggestions' in ann:
        sg = ann['suggestions']
        print(f"suggestions: REP {len(sg.get('rep', []))}  MAP {len(sg.get('map', []))}  "
              f"KEY {len(sg.get('key', []))} rows  TRY {len(sg.get('try', ''))} chars", file=sys.stderr)
    print(f"rules: {stats['rules']}  continuation flags: {stats['continuation_flags']}", file=sys.stderr)
    if a.stats:
        for flag, x in affixes.items():
            print(f"  {flag} {x['kind'][:3]} cross={'Y' if x['cross_product'] else 'N'} "
                  f"rules={len(x['rules'])} {x['comment'][:40]}", file=sys.stderr)
    print(f"→ {a.out}", file=sys.stderr)


if __name__ == '__main__':
    main()
