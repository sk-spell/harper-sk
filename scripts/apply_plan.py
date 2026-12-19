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

Pairing by id or word cannot follow every change: homographs that hunspell-sk merges, flag-less
forms it replaces with an entry and a paradigm, an entry that takes over a supplement line. The
weekly rebuild therefore repairs the result by forms (`--keep-forms-of`, `--keep-words`): every
form of the trimmed build before the rebuild that the source still produces, and every word of
data/must_keep.txt, gets back the entry and the affix class that produce it at the smallest cost
in new forms. The plan itself does not change; the repair only says, in `--repairs`, what it put
back, and `make trim` remains the way to re-plan. Words no source entry produces cannot be
repaired: they belong in data/supplement.tsv and in a report to hunspell-sk.

Usage: apply_plan.py data/dictionary.dict data/annotations.json data/trimmed/keep_entries.tsv \
           -o data/trimmed/dictionary.dict [--lost lost.txt] [--always data/supplement.tsv]
           [--keep-words data/must_keep.txt] [--keep-forms-of OLD.dict OLD.json]
           [--repairs repairs.txt]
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
    kept, by_word, lost = apply_entries(entries, plan, codes, always)
    return entry_lines(entries, kept), by_word, lost


def entry_lines(entries, kept):
    """The trimmed word-list lines: each kept entry with the flags it keeps."""
    return [f"{word}/{flags}" if flags else word
            for (word, _), flags in zip(entries, kept) if flags is not None]


def apply_entries(entries, plan, codes, always=frozenset()):
    """apply() on (word, flags) pairs; returns (kept, by-word matches, lost), where kept[i] is
    the flags entry i keeps, or None when the entry is cut."""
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

    kept = []
    for i, ((word, flags), eid) in enumerate(zip(entries, ids)):
        key = by_word.get(i, (word, eid))
        if key not in plan:
            kept.append(flags if word in always and not any(c in codes for c in flags) else None)
            continue
        keep = plan[key]
        if keep is not None:
            mode, listed = keep
            flags = "".join(c for c in flags if c not in codes
                            or (codes[c] in listed) == (mode == "+"))
        kept.append(flags)

    words = {word for word, _ in entries}
    lost = sorted(k for k in plan if k not in matched and k[0] in words)
    return kept, len(by_word), lost


def repair(entries, kept, affixes, forms=frozenset(), words=()):
    """Put back the paradigm cells that produce forms the trimmed build has to keep.

    `forms` stay when some source entry still produces them (the forms of the trimmed build
    before a rebuild); `words` stay in any case, a word also counting in its capitalised form
    as in check_data.py mustkeep (data/must_keep.txt). A missing form goes back through the
    entry and the class, or prefix x suffix pair of classes, that produce it with the fewest
    new forms. `kept` (flags per entry, None for a cut entry) is changed in place.

    Returns ([(form, entry word, forms added)], [words of `words` no source entry produces])."""
    from expand import expand_word

    have = set()
    for (word, _), flags in zip(entries, kept):
        if flags is not None:
            have |= expand_word(word, flags, affixes)
    missing_words = [w for w in words if w not in have and w.capitalize() not in have]
    wanted = {f for f in forms if f not in have}
    for w in missing_words:
        wanted |= {w, w.capitalize()}
    if not wanted:
        return [], []

    producers = collections.defaultdict(list)
    for i, (word, flags) in enumerate(entries):
        for form in expand_word(word, flags, affixes) & wanted:
            producers[form].append(i)

    todo = {f for f in forms if f not in have and f in producers}
    absent = []
    for w in missing_words:
        if w in producers:
            todo.add(w)
        elif w.capitalize() in producers:
            todo.add(w.capitalize())
        else:
            absent.append(w)

    repaired = []
    for form in sorted(todo):
        if form in have:
            continue
        best = None
        for i in producers[form]:
            word, flags = entries[i]
            if kept[i] is None:
                base, gained = "".join(c for c in flags if c not in affixes), set()
            else:
                base, gained = kept[i], expand_word(word, kept[i], affixes)
            classes = [c for c in flags if c in affixes and c not in base]
            options = [()] + [(c,) for c in classes] + [
                (p, q) for p in classes for q in classes
                if affixes[p]["kind"] == "prefix" and affixes[q]["kind"] == "suffix"]
            for option in options:
                new = expand_word(word, base + "".join(option), affixes)
                if form in new:
                    cost = len(new - gained - have)
                    if best is None or cost < best[0]:
                        best = (cost, i, set(base) | set(option), new)
        cost, i, keep, new = best
        kept[i] = "".join(c for c in entries[i][1] if c in keep)
        have |= new
        repaired.append((form, entries[i][0], cost))
    return repaired, sorted(set(absent))


def read_forms_of(dict_path, ann_path):
    """Every form of a word list, expanded with its own annotations."""
    from expand import expand_word, load_affixes, parse_word_list

    affixes, _ = load_affixes(ann_path)
    forms = set()
    for word, flags in parse_word_list(dict_path):
        forms |= expand_word(word, flags, affixes)
    return forms


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("dictionary")
    ap.add_argument("annotations")
    ap.add_argument("plan")
    ap.add_argument("-o", "--out", required=True)
    ap.add_argument("--lost", help="write the planned entries that could not be matched here")
    ap.add_argument("--always", help="extra-entries file (data/supplement.tsv) whose words stay")
    ap.add_argument("--keep-words", action="append", default=[], metavar="FILE",
                    help="repair: words that must stay (data/must_keep.txt); repeatable")
    ap.add_argument("--keep-forms-of", nargs=2, action="append", default=[],
                    metavar=("DICT", "ANNOTATIONS"),
                    help="repair: the forms of this word list stay where the source still has "
                         "them (the trimmed build before a rebuild); repeatable")
    ap.add_argument("--repairs", help="write what the repair put back to this file")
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
    entries = [line.partition("/")[::2] for line in body]
    kept, by_word, lost = apply_entries(entries, plan, codes, always)
    repaired, absent = [], []
    if a.keep_words or a.keep_forms_of:
        from expand import load_affixes
        affixes, _ = load_affixes(a.annotations)
        forms = set()
        for dict_path, ann_path in a.keep_forms_of:
            forms |= read_forms_of(dict_path, ann_path)
        words = []
        for path in a.keep_words:
            with open(path, encoding="utf-8") as f:
                words += [l.strip() for l in f if l.strip() and not l.startswith("#")]
        repaired, absent = repair(entries, kept, affixes, forms, words)
    out = entry_lines(entries, kept)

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
    if a.keep_words or a.keep_forms_of:
        report = [f"repair: {len(repaired)} forms put back, "
                  f"{sum(c for _, _, c in repaired):,} forms added in all"]
        report += [f"   {form} ({word}, +{cost})" for form, word, cost in repaired]
        if absent:
            report.append(f"no source entry has {len(absent)} of the words that must stay: "
                          f"add them to data/supplement.tsv and report them to hunspell-sk")
            report += [f"   {w}" for w in absent]
        print("\n".join(report), file=sys.stderr)
        if a.repairs:
            with open(a.repairs, "w", encoding="utf-8") as f:
                f.write("\n".join(report) + "\n")


if __name__ == "__main__":
    main()
