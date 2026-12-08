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
"""check_data.py — guard the generated data against translation regressions.

Two checks, both using **hunspell itself** as the oracle, because it is the reference
implementation of the source dictionary:

  precision  Every form we generate must be a word hunspell accepts. Catches a translated
             affix rule that fires too widely and starts inventing words.
  coverage   Of the word forms hunspell accepts in a frequency list, how much running text do
             we fail to cover? Catches an affix class that silently stopped expanding.

Why not `unmunch` as the reference: it over-generates (hunspell rejects ~800k of its ~3.6M
forms) and under-generates at the same time (it ignores continuation flags, so it emits no
`naj-` superlatives at all). A test against it measures agreement with a third implementation's
quirks, not correctness. Frequency weighting matters for the same reason: losing `už` and
losing `Alma-atanásobný` are not the same event.

    check_data.py precision --dict data/dictionary.dict --annotations data/annotations.json \
                            --hunspell upstream/hunspell-sk/sk_SK
    check_data.py coverage  --dict ... --annotations ... --hunspell ... --freq sk_full.txt

A third check guards the trimmed build's memory rather than its translation:

  budget     How many words does Harper hold? Counted as Harper does (case folded, see
             HARPER_NORMALISE) and failed below the size at which Harper's word table doubles.

    check_data.py budget --dict data/trimmed/dictionary.dict --annotations data/annotations.json

And one guards the trimmed build against the weekly rebuild, which applies the committed plan
(`make retrim`) without re-planning:

  trimloss   Which forms did the trimmed build have before that it no longer has, although the
             full data still has them? An entry whose flags hunspell-sk changed may no longer
             match the plan, and then it drops out. Any loss means the trim needs `make trim`.

    check_data.py trimloss --old-dict old/trimmed.dict --old-annotations old/annotations.json \
                           --dict data/trimmed/dictionary.dict --annotations data/annotations.json \
                           --full-dict data/dictionary.dict

And one guards the trimmed build against words hunspell-sk loses by mistake, which the
coverage check cannot see because it asks hunspell which words exist:

  mustkeep   Is every word of data/must_keep.txt (the most common forms, frozen when the list
             was written by gen_must_keep.py) in the trimmed build?

    check_data.py mustkeep --dict data/trimmed/dictionary.dict --annotations data/annotations.json \
                           --words data/must_keep.txt

Exit code 1 when a threshold is exceeded, or when trimloss or mustkeep finds a loss.
"""
import argparse
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from expand import expand_word, load_affixes, parse_word_list  # noqa: E402

WORD_RE = re.compile(r"^[^\W\d_]+(?:[-'’][^\W\d_]+)*$", re.UNICODE)


def expand_all(dict_path, ann_path):
    affixes, _ = load_affixes(ann_path)
    forms = set()
    for word, flags in parse_word_list(dict_path):
        forms |= expand_word(word, flags, affixes)
    return forms


def hunspell_rejects(words, base):
    """Tokens hunspell does not accept, as a set.

    ⚠️ Not a line-for-line answer: hunspell splits at hyphens, so one input word can produce
    several output tokens (`mm-hmm` → `mm`, `hmm`). Callers therefore have to test membership
    of the whole form (`form in rejects`), not count output lines — counting them overstates
    the number of rejected words roughly threefold on this data.
    """
    payload = "\n".join(words)
    res = subprocess.run(["hunspell", "-d", base, "-l"], input=payload,
                         capture_output=True, text=True)
    if res.returncode not in (0, 1):
        sys.exit(f"hunspell failed: {res.stderr[:300]}")
    return {w for w in res.stdout.split("\n") if w}


def read_freq(path, top):
    rows = []
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            parts = line.split()
            if len(parts) < 2 or not WORD_RE.match(parts[0]):
                continue
            try:
                rows.append((parts[0], int(parts[-1])))
            except ValueError:
                continue
    rows.sort(key=lambda kv: -kv[1])
    return rows[:top]


def cmd_precision(a):
    forms = expand_all(a.dict, a.annotations)
    rejects = hunspell_rejects(forms, a.hunspell)
    invented = {f for f in forms if f in rejects}
    share = len(invented) / max(1, len(forms))
    print(f"generated forms: {len(forms):,}")
    print(f"hunspell rejects: {len(invented):,} ({share:.3%})")
    for w in sorted(invented)[:20]:
        print(f"   {w}")
    if share > a.max_invented:
        print(f"\nFAIL: {share:.3%} of generated forms are not words hunspell knows "
              f"(limit {a.max_invented:.3%})")
        return 1
    print(f"\nOK: within the {a.max_invented:.3%} limit")
    return 0


def cmd_coverage(a):
    rows = read_freq(a.freq, a.top)
    if not rows:
        sys.exit(f"no usable rows in {a.freq}")
    rejected = hunspell_rejects([w for w, _ in rows], a.hunspell)
    forms = expand_all(a.dict, a.annotations)

    known_mass = lost_mass = 0
    lost = []
    for w, n in rows:
        if w in rejected:
            continue
        known_mass += n
        if w not in forms and w.lower() not in forms and w.lower().capitalize() not in forms:
            lost.append((w, n))
            lost_mass += n

    share = lost_mass / max(1, known_mass)
    print(f"frequency list: {len(rows):,} forms, {known_mass:,} occurrences hunspell knows")
    print(f"we are missing: {len(lost):,} forms, {lost_mass:,} occurrences ({share:.2%})")
    for w, n in sorted(lost, key=lambda kv: -kv[1])[:20]:
        print(f"   {n:9,}x  {w}")
    if share > a.max_loss:
        print(f"\nFAIL: {share:.2%} of known running text is not covered "
              f"(limit {a.max_loss:.2%})")
        return 1
    print(f"\nOK: within the {a.max_loss:.2%} limit")
    return 0


# Harper's WordId (harper-core/src/spell/word_id.rs): the spelling with typographic quotes and
# dashes normalised, then lower-cased. Two forms with the same key are one word in Harper.
HARPER_NORMALISE = str.maketrans({"\u2018": "'", "\u2019": "'", "\u02BC": "'", "\uFF07": "'",
                                  "\u201C": '"', "\u201D": '"', "\uFF02": '"',
                                  "\u2013": "-", "\u2014": "-", "\u2212": "-", "\uFF0D": "-"})

# Harper keeps its words in a hashbrown HashMap (power-of-two buckets, 7/8 load), and holds
# the curated dictionary twice (Automattic/harper#4071). At 2^20 buckets the table takes
# 917 504 words; one word more doubles it, and Slovak's resident memory jumps from ~415 MB to
# ~785 MB (measured 2026-11-05: 914 267 words 414.9 MB, 919 260 words 785.2 MB).
HASHMAP_LIMIT = 917_504


def cmd_budget(a):
    forms = expand_all(a.dict, a.annotations)
    words = len({f.translate(HARPER_NORMALISE).lower() for f in forms})
    print(f"distinct forms: {len(forms):,} · words as Harper counts them: {words:,} · "
          f"limit {a.max_words:,} (table doubles above {HASHMAP_LIMIT:,})")
    if words > a.max_words:
        print(f"FAIL: {words - a.max_words:,} words over the limit — lower BUDGET in the Makefile "
              f"and re-plan (make trim)")
        return 1
    print(f"OK: {a.max_words - words:,} words of headroom")
    return 0


def cmd_trimloss(a):
    old = expand_all(a.old_dict, a.old_annotations)
    lost = (old - expand_all(a.dict, a.annotations)) & expand_all(a.full_dict, a.annotations)
    if not lost:
        print(f"trimmed build keeps all {len(old):,} forms it had that the full data still has")
        return 0
    print(f"LOSS: {len(lost):,} forms of the old trimmed build are missing from the new one, "
          f"although the full data has them — re-plan the trim (make trim)")
    for form in sorted(lost)[:a.show]:
        print(f"   {form}")
    if len(lost) > a.show:
        print(f"   … and {len(lost) - a.show:,} more")
    return 1


def read_words(path):
    with open(path, encoding="utf-8") as f:
        return [l.strip() for l in f if l.strip() and not l.startswith("#")]


def cmd_mustkeep(a):
    words = read_words(a.words)
    forms = expand_all(a.dict, a.annotations)
    missing = [w for w in words if w not in forms and w.capitalize() not in forms]
    if not missing:
        print(f"all {len(words):,} common words of {a.words} are in {a.dict}")
        return 0
    print(f"MISSING: {len(missing):,} of the {len(words):,} common words of {a.words} are not in "
          f"{a.dict}. If hunspell-sk lost them, add them to data/supplement.tsv and report them "
          f"there; if the trim dropped them, re-plan it (make trim).")
    for w in missing[:a.show]:
        print(f"   {w}")
    if len(missing) > a.show:
        print(f"   … and {len(missing) - a.show:,} more")
    return 1


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)

    p = sub.add_parser("budget")
    p.add_argument("--dict", required=True)
    p.add_argument("--annotations", required=True)
    p.add_argument("--max-words", type=int, default=910_000,
                   help="fail above this many words as Harper counts them "
                        f"(default 910 000, below the {HASHMAP_LIMIT:,} at which memory doubles)")

    p = sub.add_parser("trimloss")
    p.add_argument("--old-dict", required=True, help="the trimmed word list before the rebuild")
    p.add_argument("--old-annotations", required=True, help="the annotations it was built with")
    p.add_argument("--dict", required=True, help="the trimmed word list after the rebuild")
    p.add_argument("--annotations", required=True)
    p.add_argument("--full-dict", required=True, help="the full word list after the rebuild")
    p.add_argument("--show", type=int, default=40, help="list at most this many lost forms")

    p = sub.add_parser("mustkeep")
    p.add_argument("--dict", required=True, help="the trimmed word list")
    p.add_argument("--annotations", required=True)
    p.add_argument("--words", required=True, help="data/must_keep.txt")
    p.add_argument("--show", type=int, default=40, help="list at most this many missing words")

    for name in ("precision", "coverage"):
        p = sub.add_parser(name)
        p.add_argument("--dict", required=True)
        p.add_argument("--annotations", required=True)
        p.add_argument("--hunspell", required=True,
                       help="path to the hunspell dictionary without .aff/.dic")
        if name == "precision":
            p.add_argument("--max-invented", type=float, default=0.001,
                           help="fail above this share of generated forms hunspell rejects")
        else:
            p.add_argument("--freq", required=True)
            p.add_argument("--top", type=int, default=150000)
            p.add_argument("--max-loss", type=float, default=0.002,
                           help="fail above this share of known running text left uncovered")

    a = ap.parse_args()
    if a.cmd == "budget":
        return cmd_budget(a)
    if a.cmd == "trimloss":
        return cmd_trimloss(a)
    if a.cmd == "mustkeep":
        return cmd_mustkeep(a)
    return cmd_precision(a) if a.cmd == "precision" else cmd_coverage(a)


if __name__ == "__main__":
    sys.exit(main())
