# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 Branislav Klocok
#
# Rebuild the Slovak Harper dictionary data from sk-spell/hunspell-sk.
#
#   make fetch    clone or update the hunspell-sk source
#   make build    regenerate data/dictionary.dict and data/annotations.json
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

# `make freq-classes` writes the frequency classes the plugin uses to order suggestions
# (data/frequency/classes.tsv, CC BY-SA 4.0 — see data/frequency/README.md). It needs the
# OpenSubtitles frequency list, hermitdave/FrequencyWords, sk_full.txt (content CC BY-SA 4.0,
# code MIT), which is not redistributed here: point FREQ_OS at your own copy. The result is
# committed.
FREQ_OS ?=

.PHONY: freq-classes
freq-classes: $(DATA)/dictionary.dict $(DATA)/annotations.json scripts/freq_classes.py
	@test -n "$(FREQ_OS)" || { echo "set FREQ_OS (the OpenSubtitles frequency list)"; exit 1; }
	@mkdir -p $(DATA)/frequency
	$(PYTHON) scripts/freq_classes.py --dict $(DATA)/dictionary.dict --annotations $(DATA)/annotations.json \
	  --os $(FREQ_OS) -o $(DATA)/frequency/classes.tsv

clean:
	rm -f $(DATA)/dictionary.dict $(DATA)/annotations.json $(DATA)/superlatives.tsv
