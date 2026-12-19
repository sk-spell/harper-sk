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
dic2dict.py — translate hunspell sk_SK.dic into a Harper dictionary.dict
(stems plus flags).

    hunspell input line:   stem[/AFFIXFLAGS][\t| ]po:noun is:feminine
    Harper output line:    stem/<AFFIXFLAGS><POSFLAG>

The part-of-speech flags must match the `properties` block in annotations.json
(see aff2annotations.POS_FLAG). The first output line is the entry count, which
is a hunspell convention Harper also expects.

Optional coverage trimming: --keep-stems <file with lemmas> or --limit N.

Usage: dic2dict.py <sk_SK.dic> [-o dictionary.dict] [--keep-stems f] [--limit N]
                   [--morphology none|verbs|full --aff sk_SK.aff]

With --morphology, each affix flag is replaced by the flags of its sub-classes
(see aff2annotations.split_for_morphology); use the same value for both scripts.
"""
import argparse, re, sys
from collections import Counter

import aff2annotations

# Must stay in sync with aff2annotations.POS_FLAG.
POS_FLAG = {
    'noun': 'a', 'verb': 'e', 'adjective': 'd', 'adverb': 'f',
    'pronoun': 'g', 'preposition': 'h', 'conjunction': 'i',
    'interjection': 'j', 'particle': 'k', 'number': 'l',
    'acronym': 'm', 'participle': 'o',
    'adjectiv': 'd',   # typo in the source sk_SK.dic (occurs once)
}
POS_RE = re.compile(r'\bpo:([a-z_]+)')
CASE_RE = re.compile(r'\bis:(nominative|genitive|dative|accusative|locative|instrumental|vocative)\b')

# Licence header for the generated data. Harper's `parse_word_list` skips lines
# starting with '#', but the FIRST line must be the entry count, so the header
# goes below it. (verified: harper-core/src/spell/rune/word_list.rs:24-28)
DATA_HEADER = """\
Slovak dictionary data for Harper — word list.
Derived from sk-spell/hunspell-sk <https://github.com/sk-spell/hunspell-sk>
by Zdenko Podobný and contributors.

SPDX-License-Identifier: MPL-2.0
This Source Code Form is subject to the terms of the Mozilla Public License,
v. 2.0. If a copy of the MPL was not distributed with this file, You can
obtain one at <https://mozilla.org/MPL/2.0/>.

GENERATED FILE — do not edit by hand. Rebuild with scripts/dic2dict.py.
Source revision: {rev}"""


def parse_dic(path, with_cases=False):
    """Yield (stem, affix_flags, pos) for every entry; with_cases adds the case tags."""
    with open(path, encoding='utf-8') as f:
        lines = f.read().splitlines()
    # The first line is the entry count (when it is a number).
    if lines and lines[0].strip().isdigit():
        lines = lines[1:]
    for ln in lines:
        if not ln.strip() or ln.lstrip().startswith('#'):
            continue
        # Split off the morphological part (after a tab, or after a space
        # followed by po:/is: fields).
        head = re.split(r'[\t ]', ln, maxsplit=1)
        word_part = head[0]
        morph = head[1] if len(head) > 1 else ''
        if '/' in word_part:
            stem, flags = word_part.split('/', 1)
        else:
            stem, flags = word_part, ''
        m = POS_RE.search(morph)
        entry = (stem.strip(), flags.strip(), (m.group(1) if m else None))
        yield entry + (CASE_RE.findall(morph),) if with_cases else entry


def read_extra_entries(path):
    """(form, pos) pairs of an extra-entries file: <form>TAB<pos>[TAB<note>], '#' comments."""
    with open(path, encoding='utf-8') as f:
        for raw in f:
            line = raw.rstrip('\n')
            if not line.strip() or line.startswith('#'):
                continue
            form, pos = (line.split('\t') + [''])[:2]
            if form:
                yield form, pos


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('dic')
    ap.add_argument('-o', '--out', default='dictionary.dict')
    ap.add_argument('--keep-stems', help='file listing the lemmas to keep (trimmed build)')
    ap.add_argument('--extra-entries', action='append', default=[],
                    help='extra flag-less entries as <form>TAB<pos>[TAB<note>], may be given '
                         'more than once: superlatives from gen_superlatives.py (Harper cannot '
                         'express hunspell continuation flags, so those forms have to be '
                         'materialised) and data/supplement.tsv (words hunspell-sk lacks). '
                         'A form the source already has as an entry is skipped.')
    ap.add_argument('--limit', type=int, help='keep only the first N entries (testing)')
    ap.add_argument('--no-pos', action='store_true',
                    help='omit part-of-speech flags (plain spell-check test)')
    ap.add_argument('--source-rev', default='unknown',
                    help='revision of the hunspell-sk source (recorded in the header)')
    ap.add_argument('--morphology', choices=('none', 'verbs', 'full'), default='none',
                    help='must match the value given to aff2annotations.py')
    ap.add_argument('--aff', help='sk_SK.aff, required with --morphology')
    a = ap.parse_args()

    split_map = {}
    if a.morphology != 'none':
        if not a.aff:
            ap.error('--morphology needs --aff')
        affixes, _ = aff2annotations.parse_aff(a.aff)
        _, split_map = aff2annotations.split_for_morphology(affixes, a.morphology)

    keep = None
    if a.keep_stems:
        with open(a.keep_stems, encoding='utf-8') as f:
            keep = {l.strip() for l in f if l.strip()}

    stats = Counter()
    out = []
    stems = set()
    for i, (stem, flags, pos, cases) in enumerate(parse_dic(a.dic, with_cases=True)):
        if a.limit and i >= a.limit:
            break
        if keep is not None and stem not in keep:
            stats['skipped_by_keep'] += 1
            continue
        if not stem:
            continue
        stems.add(stem)
        pos_flag = '' if a.no_pos else POS_FLAG.get(pos or '', '')
        if pos and pos not in POS_FLAG:
            stats[f'unknown_pos:{pos}'] += 1
        # A flag-less form with a case tag (a pronoun form) carries that case.
        case_flags = ''.join(aff2annotations.CASE_PROPERTY_FLAG[aff2annotations.CASE[c]]
                             for c in cases) if a.morphology == 'full' and not flags else ''
        if case_flags:
            stats['flagless_with_case'] += 1
        flags = ''.join(''.join(split_map.get(f, f)) for f in flags)
        all_flags = flags + pos_flag + case_flags
        out.append(f"{stem}/{all_flags}" if all_flags else stem)
        stats['written'] += 1

    for path in a.extra_entries:
        for form, pos in read_extra_entries(path):
            if form in stems:
                stats['extra_already_in_source'] += 1
                print(f"note: {path}: '{form}' is now an entry of the source — "
                      f"the line can go", file=sys.stderr)
                continue
            if keep is not None and form not in keep:
                stats['extra_skipped_by_keep'] += 1
                continue
            pos_flag = '' if a.no_pos else POS_FLAG.get(pos, '')
            if pos and pos not in POS_FLAG:
                sys.exit(f"{path}: unknown part of speech '{pos}' for '{form}'")
            out.append(f"{form}/{pos_flag}" if pos_flag else form)
            stats['extra_written'] += 1

    with open(a.out, 'w', encoding='utf-8') as f:
        f.write(f"{len(out)}\n")          # the count MUST be the first line
        for line in DATA_HEADER.format(rev=a.source_rev).split('\n'):
            f.write(f"# {line}\n" if line else "#\n")
        f.write("\n".join(out) + "\n")

    print(f"entries written: {stats['written']}", file=sys.stderr)
    for k, v in stats.items():
        if k != 'written':
            print(f"  {k}: {v}", file=sys.stderr)
    print(f"→ {a.out}", file=sys.stderr)


if __name__ == '__main__':
    main()
