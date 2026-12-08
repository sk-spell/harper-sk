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
"""apply_plan.py — cut the full word list down to a trim plan.

The trim plan (`data/trimmed/keep_entries.tsv`, written by `plan_partial.py`) says, entry by
entry, which affix classes stay. Applying it needs no frequency lists, so the weekly rebuild
can keep the trimmed build in step with hunspell-sk (`make retrim`).

Plan format, one kept entry per line:

    <word> TAB <entry id> TAB * | + | - TAB <class codes, comma separated>

  `*`  the whole entry stays,
  `+`  only the listed classes stay (a partial paradigm),
  `-`  all classes but the listed ones stay (the same, written the shorter way round);
  property flags always stay.

Affix classes are named by a *class code*, a short hash of the class description in
annotations.json, not by their flag character. With `--morphology full` the converter numbers
the sub-classes into the private-use area, and that numbering may shift when the affix file
changes; the description (`sk affix class z — case: Genitive, …`) does not. The entry id is
the hash of the codes of all the entry's affix classes, which tells homographs apart.

When hunspell-sk changes an entry's flags, its id changes too. An entry that no longer matches
its id is then matched by its word alone, as long as that is unambiguous: the word has exactly
one entry left unmatched in the source and exactly one left unmatched in the plan. Its kept
classes are those the plan lists that the entry still has; a class new to the entry stays out of
a `+` entry and in a `-` entry. Anything else, such as homographs that were merged or split,
cannot be matched and drops out of the trimmed build. `--lost FILE` lists those planned entries
whose word the source still has, so the weekly rebuild can say that the trim needs `make trim`
again instead of losing words silently. Entries whose word the source no longer has are not
listed: hunspell-sk removed them.

`--always FILE` (data/supplement.tsv) names words whose flag-less entries stay whatever the
plan says: forms the data adds because hunspell-sk lacks them, which no plan made before they
were added can name.

Usage: apply_plan.py data/dictionary.dict data/annotations.json data/trimmed/keep_entries.tsv \
           -o data/trimmed/dictionary.dict [--lost lost.txt] [--always data/supplement.tsv]
"""
import argparse
import collections
import hashlib
import json
import sys


def class_codes(annotations_path):
    """flag character -> class code, for every affix class; exits on a code collision."""
    with open(annotations_path, encoding="utf-8") as f:
        affixes = json.load(f)["affixes"]
    codes = {}
    for flag, a in affixes.items():
        label = a.get("#") or f"{a['kind']}:{flag}"
        codes[flag] = hashlib.sha1(label.encode("utf-8")).hexdigest()[:6]
    if len(set(codes.values())) != len(codes):
        sys.exit("class codes collide — lengthen the hash in apply_plan.class_codes")
    return codes


def entry_id(flags, codes):
    return hashlib.sha1(",".join(sorted(codes[c] for c in flags if c in codes))
                        .encode("utf-8")).hexdigest()[:8]


def read_lines(path):
    with open(path, encoding="utf-8") as f:
        lines = f.read().split("\n")
    header = [l for l in lines[1:] if l.startswith("#")]
    body = [l for l in lines[1:] if l and not l.startswith("#")]
    return header, body


def read_plan(path):
    """(word, entry id) -> None for a whole entry, else (mode, set of class codes)."""
    plan = {}
    with open(path, encoding="utf-8") as f:
        for line in f:
            if not line.strip() or line.startswith("#"):
                continue
            word, eid, mode, keep = (line.rstrip("\n").split("\t") + [""])[:4]
            listed = set(filter(None, keep.split(",")))
            plan[(word, eid)] = None if mode == "*" else (mode, listed)
    return plan


def apply(body, plan, codes, always=frozenset()):
    """Cut the source lines down to the plan; returns (kept lines, by-word matches, lost).

    `lost` lists the planned (word, entry id) pairs that matched no entry although the
    source still has the word. A flag-less entry whose word is in `always` stays in any case."""
    entries = [line.partition("/")[::2] for line in body]
    ids = [entry_id(flags, codes) for _, flags in entries]
    matched = {(word, eid) for (word, _), eid in zip(entries, ids) if (word, eid) in plan}

    # Entries whose classes changed: match them by word when the pairing is unambiguous.
    planned_by_word = collections.defaultdict(list)
    for word, eid in plan:
        if (word, eid) not in matched:
            planned_by_word[word].append(eid)
    unmatched_by_word = collections.defaultdict(list)
    for i, ((word, _), eid) in enumerate(zip(entries, ids)):
        if (word, eid) not in plan and word in planned_by_word:
            unmatched_by_word[word].append(i)
    by_word = {}
    for word, idx in unmatched_by_word.items():
        if len(idx) == 1 and len(planned_by_word[word]) == 1:
            by_word[idx[0]] = (word, planned_by_word[word][0])
    matched |= set(by_word.values())

    out = []
    for i, ((word, flags), eid) in enumerate(zip(entries, ids)):
        key = by_word.get(i, (word, eid))
        if key not in plan:
            if word in always and not any(c in codes for c in flags):
                out.append(f"{word}/{flags}" if flags else word)
            continue
        keep = plan[key]
        if keep is not None:
            mode, listed = keep
            flags = "".join(c for c in flags if c not in codes
                            or (codes[c] in listed) == (mode == "+"))
        out.append(f"{word}/{flags}" if flags else word)

    words = {word for word, _ in entries}
    lost = sorted(k for k in plan if k not in matched and k[0] in words)
    return out, len(by_word), lost


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("dictionary")
    ap.add_argument("annotations")
    ap.add_argument("plan")
    ap.add_argument("-o", "--out", required=True)
    ap.add_argument("--lost", help="write the planned entries that could not be matched here")
    ap.add_argument("--always", help="extra-entries file (data/supplement.tsv) whose words stay")
    a = ap.parse_args()

    codes = class_codes(a.annotations)
    plan = read_plan(a.plan)
    header, body = read_lines(a.dictionary)
    header = [("# GENERATED FILE — do not edit by hand. Trimmed from data/dictionary.dict by "
               "scripts/apply_plan.py (make trim / make retrim).") if l.startswith("# GENERATED FILE")
              else l for l in header]
    always = set()
    if a.always:
        from dic2dict import read_extra_entries
        always = {form for form, _ in read_extra_entries(a.always)}
    out, by_word, lost = apply(body, plan, codes, always)

    with open(a.out, "w", encoding="utf-8") as f:
        f.write(f"{len(out)}\n")
        f.write("\n".join(header) + "\n")
        f.write("\n".join(out) + "\n")
    if a.lost:
        with open(a.lost, "w", encoding="utf-8") as f:
            f.writelines(f"{word}\t{eid}\n" for word, eid in lost)
    print(f"{len(out):,} entries kept from {len(plan):,} planned → {a.out}; "
          f"{by_word:,} matched by word, {len(lost):,} lost although the source has the word",
          file=sys.stderr)


if __name__ == "__main__":
    main()
