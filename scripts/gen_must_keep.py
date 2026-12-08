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
# NOTE: the list this script writes is derived from the OpenSubtitles frequency list and is
# licensed under CC BY-SA 4.0 — see data/frequency/README.md and NOTICE.
"""gen_must_keep.py — write data/must_keep.txt, the common words the data must never lose.

`check_data.py coverage` asks hunspell which words exist, so a word hunspell-sk deletes by
mistake leaves the data without a trace: `ten` went missing that way in 961b77c. The list this
script writes is frozen when it is committed, and `check_data.py mustkeep` then holds the
trimmed build to it whatever hunspell-sk does later.

The words are the N most frequent forms of the OpenSubtitles list that hunspell-sk accepts,
which leaves out names, English, text without diacritics and most slang, plus the forms of
data/supplement.tsv. Regenerate only on purpose and review the diff: a word that drops out
because hunspell-sk lost it is exactly what the list is there to catch.

    gen_must_keep.py --os sk_full.txt --hunspell upstream/hunspell-sk/sk_SK \
                     --supplement data/supplement.tsv --top 5000 -o data/must_keep.txt
"""
import argparse
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from check_data import hunspell_rejects, read_freq  # noqa: E402
from dic2dict import read_extra_entries  # noqa: E402

HEADER = """\
# The most common Slovak word forms, which the trimmed data must always have
# (scripts/check_data.py mustkeep). Written by scripts/gen_must_keep.py: the {top} most frequent
# forms of the OpenSubtitles list that hunspell-sk {rev} accepts, plus data/supplement.tsv.
# {count} forms, in order of frequency.
#
# Derived from the Slovak OpenSubtitles frequency list of hermitdave/FrequencyWords
# (https://github.com/hermitdave/FrequencyWords), content CC BY-SA 4.0.
# SPDX-License-Identifier: CC-BY-SA-4.0
"""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--os", required=True, help="OpenSubtitles frequency list (sk_full.txt)")
    ap.add_argument("--hunspell", required=True, help="hunspell-sk dictionary without .aff/.dic")
    ap.add_argument("--supplement", required=True)
    ap.add_argument("--top", type=int, default=5000)
    ap.add_argument("-o", "--out", required=True)
    a = ap.parse_args()

    rows = read_freq(a.os, a.top)
    rejected = hunspell_rejects([w for w, _ in rows], a.hunspell)
    # hunspell checks the parts of a hyphenated form one by one (mm-hmm → mm, hmm), so it
    # cannot vouch for one; leave them out.
    words = [w for w, _ in rows if w not in rejected and "-" not in w]
    for form, _ in read_extra_entries(a.supplement):
        if form not in words:
            words.append(form)
    rev = subprocess.run(["git", "-C", os.path.dirname(a.hunspell) or ".", "log", "-1",
                          "--format=%h"], capture_output=True, text=True).stdout.strip() or "?"
    with open(a.out, "w", encoding="utf-8") as f:
        f.write(HEADER.format(top=a.top, rev=rev, count=len(words)))
        f.write("\n".join(words) + "\n")
    print(f"{len(words):,} forms → {a.out} ({len(rejected & {w for w, _ in rows}):,} of the top "
          f"{a.top:,} left out: hunspell-sk rejects them)", file=sys.stderr)


if __name__ == "__main__":
    main()
