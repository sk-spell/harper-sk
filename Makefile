# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 Branislav Klocok
#
# Rebuild the Slovak Harper dictionary data from sk-spell/hunspell-sk.
#
#   make fetch    clone or update the hunspell-sk source
#   make build    regenerate data/dictionary.dict and data/annotations.json
#   make retrim   regenerate data/trimmed/dictionary.dict from the committed trim plan
#   make          fetch + build
#
# To build against an existing checkout instead of cloning:
#   make build UPSTREAM=../hunspell-sk

HUNSPELL_SK_URL ?= https://github.com/sk-spell/hunspell-sk.git
UPSTREAM        ?= upstream/hunspell-sk
DATA            ?= data
PYTHON          ?= python3
# Carry case/number/gender/person from the affix rules into Harper (see
# scripts/aff2annotations.py): none | verbs | full. `full` needs Harper support
# for the extra cases, animacy and adjectives (Dronakurl/harper#11).
MORPHOLOGY      ?= full
MORPH_ARGS       = --morphology $(MORPHOLOGY) --aff $(UPSTREAM)/sk_SK.aff

REV = $(shell git -C $(UPSTREAM) log -1 --format='%h (%ad)' --date=short 2>/dev/null || echo unknown)

.PHONY: all fetch build clean

all: fetch build

fetch:
	@if [ -d "$(UPSTREAM)/.git" ]; then \
	  echo "updating $(UPSTREAM)"; git -C "$(UPSTREAM)" pull --ff-only; \
	else \
	  echo "cloning into $(UPSTREAM)"; git clone "$(HUNSPELL_SK_URL)" "$(UPSTREAM)"; \
	fi

build: $(DATA)/dictionary.dict $(DATA)/annotations.json
	@echo "built from hunspell-sk $(REV)"

# Superlatives have to be materialised: `naj-` is licensed through hunspell continuation
# flags, which Harper's annotation format cannot express. See scripts/gen_superlatives.py.
$(DATA)/superlatives.tsv: $(UPSTREAM)/sk_SK.aff $(UPSTREAM)/sk_SK.dic scripts/gen_superlatives.py
	$(PYTHON) scripts/gen_superlatives.py $(UPSTREAM)/sk_SK.aff $(UPSTREAM)/sk_SK.dic -o $@

# data/supplement.tsv is kept by hand: words hunspell-sk lacks that the data must have.
$(DATA)/dictionary.dict: $(UPSTREAM)/sk_SK.dic scripts/dic2dict.py $(DATA)/superlatives.tsv $(DATA)/supplement.tsv
	$(PYTHON) scripts/dic2dict.py $(UPSTREAM)/sk_SK.dic -o $@ --source-rev "$(REV)" \
	  --extra-entries $(DATA)/superlatives.tsv --extra-entries $(DATA)/supplement.tsv $(MORPH_ARGS)

$(DATA)/annotations.json: $(UPSTREAM)/sk_SK.aff scripts/aff2annotations.py
	$(PYTHON) scripts/aff2annotations.py $(UPSTREAM)/sk_SK.aff -o $@ --source-rev "$(REV)" \
	  --morphology $(MORPHOLOGY)

# --- trimmed build ------------------------------------------------------------------
#
# Memory scales with distinct word forms, and a full Slovak dictionary expands to ~2.9 M of
# them — too much for an editor plugin. `make trim` keeps the most useful *paradigm cells*
# under a budget of forms: an entry may keep only some of its cases and numbers, which
# `--morphology full` makes expressible as plain data (see scripts/plan_partial.py).
#
# BUDGET is in distinct word forms. Harper keeps its words in a hash table that doubles above
# 917 504 words, so the budget sits below that with headroom; `check_data.py budget` fails
# the build before it gets there. 900 000 forms are ~898 000 words in Harper, ~415 MB.
#
# The frequency lists are a SELECTION CRITERION ONLY. Not one word from them enters the
# data — every word still comes from hunspell-sk. They are not redistributed here, so
# point the variables at your own copies:
#
#   FREQ_SNK  lemma frequency list of prim-11.0-public-all, Slovak National Corpus
#             https://korpus.juls.savba.sk/files/prim-11.0/
#   FREQ_OS   OpenSubtitles frequency list, hermitdave/FrequencyWords, sk_full.txt
#             (content CC BY-SA 4.0, code MIT)
#   FREQ_NEWS the word lists (*-words.txt) of three Leipzig Corpora Collection samples,
#             CC BY 4.0, https://wortschatz.uni-leipzig.de/en/download/Slovak :
#             slk_news_2020_100K, slk_newscrawl_2016_100K, slk_wikipedia_2021_100K
#             (https://downloads.wortschatz-leipzig.de/corpora/<name>.tar.gz)
#
#   make trim FREQ_SNK=../snk_lemma.txt.bz2 FREQ_OS=../sk_full.txt \
#             FREQ_NEWS="../slk_news_2020_100K-words.txt ../slk_newscrawl_2016_100K-words.txt \
#                        ../slk_wikipedia_2021_100K-words.txt" BUDGET=900000

BUDGET   ?= 900000
TRIM     ?= data/trimmed
FREQ_SNK ?=
FREQ_OS  ?=
FREQ_NEWS ?=

.PHONY: trim retrim

trim: $(TRIM)/dictionary.dict
	@echo "trimmed to a budget of $(BUDGET) word forms"
	$(PYTHON) scripts/check_data.py budget --dict $(TRIM)/dictionary.dict --annotations $(DATA)/annotations.json

$(TRIM)/stem_freq.tsv: $(UPSTREAM)/sk_SK.dic $(DATA)/superlatives.tsv scripts/freq_join.py
	@test -n "$(FREQ_SNK)" || { echo "set FREQ_SNK (see the Makefile header)"; exit 1; }
	@mkdir -p $(TRIM)
	$(PYTHON) scripts/freq_join.py --dic $(UPSTREAM)/sk_SK.dic --snk $(FREQ_SNK) \
	  $(if $(FREQ_OS),--os $(FREQ_OS),) --extra $(DATA)/superlatives.tsv -o $@

$(TRIM)/keep_entries.tsv: $(TRIM)/stem_freq.tsv $(DATA)/dictionary.dict $(DATA)/annotations.json scripts/plan_partial.py
	@test -n "$(FREQ_OS)" || { echo "set FREQ_OS — the cells are valued by form frequency"; exit 1; }
	@test -n "$(FREQ_NEWS)" || { echo "set FREQ_NEWS — the Leipzig word lists (see above)"; exit 1; }
	$(PYTHON) scripts/plan_partial.py --dict $(DATA)/dictionary.dict --annotations $(DATA)/annotations.json \
	  --freq $(TRIM)/stem_freq.tsv --os $(FREQ_OS) $(foreach f,$(FREQ_NEWS),--news $(f)) \
	  --budget $(BUDGET) -o $@ --report $(TRIM)/report.txt

$(TRIM)/dictionary.dict: $(TRIM)/keep_entries.tsv $(DATA)/dictionary.dict $(DATA)/annotations.json scripts/apply_plan.py
	$(PYTHON) scripts/apply_plan.py $(DATA)/dictionary.dict $(DATA)/annotations.json $(TRIM)/keep_entries.tsv -o $@ \
	  --always $(DATA)/supplement.tsv

# `make retrim` applies the committed plan (keep_entries.tsv) to the current full data and
# needs no frequency lists, so the weekly rebuild can keep the trimmed build in step with
# hunspell-sk. It does not re-plan: entries that hunspell-sk adds later stay out until
# someone runs `make trim` with the lists again, and removed ones simply drop.
#
# The result is repaired by forms (see scripts/apply_plan.py): the common words of
# data/must_keep.txt always, and with OLD_TRIM=<dict> OLD_ANN=<annotations> every form of the
# trimmed build before the rebuild that the full data still has. REPAIRS=<file> says what the
# repair put back.
OLD_TRIM ?=
OLD_ANN  ?=
REPAIRS  ?=

retrim: $(DATA)/dictionary.dict $(DATA)/annotations.json
	@test -f $(TRIM)/keep_entries.tsv || { echo "no $(TRIM)/keep_entries.tsv — run make trim first"; exit 1; }
	$(PYTHON) scripts/apply_plan.py $(DATA)/dictionary.dict $(DATA)/annotations.json $(TRIM)/keep_entries.tsv \
	  -o $(TRIM)/dictionary.dict --always $(DATA)/supplement.tsv --keep-words $(DATA)/must_keep.txt \
	  $(if $(OLD_TRIM),--keep-forms-of $(OLD_TRIM) $(OLD_ANN),) $(if $(REPAIRS),--repairs $(REPAIRS),)
	$(PYTHON) scripts/check_data.py budget --dict $(TRIM)/dictionary.dict --annotations $(DATA)/annotations.json

# `make freq-classes` writes the frequency classes the plugin uses to order suggestions
# (data/frequency/classes.tsv, CC BY-SA 4.0 — see data/frequency/README.md). Like `make trim`
# it needs the OpenSubtitles list (FREQ_OS); the result is committed.
.PHONY: freq-classes
freq-classes: $(DATA)/dictionary.dict $(DATA)/annotations.json scripts/freq_classes.py
	@test -n "$(FREQ_OS)" || { echo "set FREQ_OS (the OpenSubtitles frequency list)"; exit 1; }
	@mkdir -p $(DATA)/frequency
	$(PYTHON) scripts/freq_classes.py --dict $(DATA)/dictionary.dict --annotations $(DATA)/annotations.json \
	  --os $(FREQ_OS) -o $(DATA)/frequency/classes.tsv

# `clean` removes everything generated, but not the trim plan: keep_entries.tsv and report.txt
# are committed and cannot be rebuilt without the frequency lists. `clean-plan` removes them too.
.PHONY: clean-plan
clean:
	rm -f $(DATA)/dictionary.dict $(DATA)/annotations.json $(DATA)/superlatives.tsv
	rm -f $(TRIM)/dictionary.dict $(TRIM)/stem_freq.tsv

clean-plan: clean
	rm -rf $(TRIM)
