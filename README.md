# harper-sk

Slovak dictionary data for [Harper](https://github.com/Automattic/harper), the
offline grammar and spell checker, generated from
[sk-spell/hunspell-sk](https://github.com/sk-spell/hunspell-sk).

**The dictionary itself is the work of the sk-spell project — Zdenko Podobný and
contributors.** This repository does not add lexical data. It only translates
the hunspell files into the two files Harper reads, and keeps that translation
re-runnable so every new hunspell-sk release can be picked up by re-running one
command.

A guide in Slovak on installing and using Harper with Slovak is in
[docs/navod.sk.md](docs/navod.sk.md).

## What is in here

| Path | What it is |
|---|---|
| `data/dictionary.dict` | word list — 802 516 entries, expanding to 2 894 157 word forms |
| `data/annotations.json` | affix classes — 30 classes, 3 458 rules; suggestion hints (REP, MAP, KEY, TRY) |
| `data/trimmed/dictionary.dict` | the same, trimmed to a budget of word forms (see below); the plugin does not use it |
| `scripts/dic2dict.py` | `sk_SK.dic` → `dictionary.dict` |
| `scripts/aff2annotations.py` | `sk_SK.aff` → `annotations.json` |
| `scripts/gen_superlatives.py` | the `naj-` forms Harper's format cannot express |
| `scripts/expand.py` | expand the data into word forms, without building Harper |
| `scripts/check_data.py` | precision and coverage checks against hunspell, memory budget of the trim, losses of the trim |
| `scripts/freq_join.py`, `plan_partial.py`, `apply_plan.py` | the trim |
| `Makefile` | fetch the source, rebuild, trim |

Both data files are generated. Do not edit them by hand — fix the generator, or
report the issue against hunspell-sk if the source data is wrong.

## Rebuilding

```sh
make            # clone or update hunspell-sk, then regenerate both files
make build      # regenerate only
make build UPSTREAM=../hunspell-sk   # build against an existing checkout
```

Requires Python 3 and git; no third-party packages. The generated files record
the exact hunspell-sk revision they came from in their header, so it is always
possible to tell which upstream release a given build corresponds to.

### Morphology (opt-in)

hunspell-sk tags its affix rules with case, number, gender and person. Harper can
carry these as word metadata, but only per affix class, so passing them on means
splitting each class into one sub-class per tag signature:

```sh
make build MORPHOLOGY=verbs   # person, number, mood and past-tense gender of verbs
make build MORPHOLOGY=full    # plus case, number, gender and animacy of nouns and adjectives
```

The word forms stay exactly the same; only the flags on each entry change. `verbs`
works with Harper today. `full` needs the Locative, Instrumental and Vocative cases,
an animacy axis and an adjective slot in Harper's morphology, proposed in
[Dronakurl/harper#11](https://github.com/Dronakurl/harper/issues/11). The default is
`none`.

## Suggestion hints

`annotations.json` also carries a `suggestions` section with the directives hunspell uses
to rank its suggestions: the 53 `REP` pairs, the 17 `MAP` groups of related letters
(`a á ä`, `t ť`, …), the `KEY` keyboard rows and the `TRY` letter order from `sk_SK.aff`.
A reader that does not know the section ignores it. The importer works for any hunspell
dictionary and honours its `SET` encoding:

```sh
python3 scripts/aff2annotations.py path/to/xx_XX.aff --suggestions-only -o hints.json
```

Pass `--no-suggestions` to leave the section out.

## Staying in sync with hunspell-sk

A scheduled workflow (`.github/workflows/sync-upstream.yml`) rebuilds the data
every Monday against the current hunspell-sk and opens a pull request if the
result differs. Picking up a new release of the dictionary is therefore a review
of a generated diff, not a task anyone has to remember — and it costs the
hunspell-sk side nothing. The workflow can also be triggered by hand from the
Actions tab.

## What the releases contain

The releases of this repository come in three kinds, each with its own tag:

- `v…`: the Harper add-ons for Firefox, Thunderbird and Chrome, with the Slovak module bundled.
- `tools-v…`: harper-ls and harper-cli for Linux (x86_64 and aarch64) and Windows (x86_64), built to load language plugins. There are no macOS builds. They come without a language, so install the Slovak module from the plugin release.
- `plugin-v…`: the Slovak module itself, `harper-sk.wasm`, for any Harper build with the plugin host.

For KDE applications that use Sonnet (KWrite, Kate and others) there is a separate Sonnet plugin, [braklo/harper-sonnet](https://github.com/braklo/harper-sonnet). It has no prebuilt downloads and is built from source as its README describes.

## Trying Slovak in the browser and in Thunderbird

The releases of this repository carry unofficial builds of Harper's browser extensions with Slovak support. They are for trying the Slovak data out until Slovak is part of an official Harper release.

The Firefox add-on needs Firefox 146 or later, the Thunderbird add-on Thunderbird 128 or later. Text is checked on your computer and the add-ons send nothing anywhere.

Thunderbird: open Add-ons and Themes, choose Install Add-on From File from the gear menu and pick the .xpi. Open a new message and write some Slovak.

Firefox: open the signed .xpi from the release page in Firefox and confirm the installation. Harper only checks the sites it is enabled on, so allow the extension on the pages you want it for in the add-on permissions.

Chrome: unzip the .zip, open chrome://extensions, turn on developer mode, choose Load unpacked and select the folder. Chrome shows a developer-mode warning on every start.

To update the Thunderbird or Firefox add-on, install the new .xpi the same way. It replaces the old version and keeps its settings and your own words.

To update the Chrome extension, unzip the new .zip over the same folder (or load the new folder and remove the old extension), then open chrome://extensions and click the reload button on the Harper card. Without the reload Chrome keeps running the old background page of the extension.

After an update, open the settings once, choose Slovak and click Reset to Defaults in the rules. Builds before v3.4.0-sk.1 saved a value for every Slovak rule, so a rule whose default has changed keeps the old value until you do that. Reset to Defaults also undoes rules you turned on or off yourself; your own words are kept.

The Slovak module is bundled with the extensions, so a new installation starts in Slovak and the badge next to the text field shows SK. An existing profile keeps the language it had saved. To change the language, click the Harper button in the toolbar, choose Settings and, under Languages, add or pick a language, then put the cursor in a text field and press Ctrl+Shift+Space, which moves between the chosen languages. The first switch can take several seconds while a dictionary loads.

Each add-on keeps the words you add in its own storage. To remove an add-on, remove it in the add-on manager of the browser or of Thunderbird.

## Using Slovak in editors and on the command line

Unpack harper-ls and harper-cli from a `tools-v…` release, put them on your PATH and install the module from the latest `plugin-v…` release:

```sh
harper-cli plugin install harper-sk.wasm
harper-cli plugin list
```

`harper-cli lint --language sk file.txt` checks a file, and `harper-cli plugin remove sk` removes the module again. harper-ls detects the language of a document with at least ten words; shorter documents are checked in the language of its `fallbackLanguage` setting, which is English unless you set it to "sk". Any editor that can run a language server works. In Kate, add harper-ls under Settings, Configure Kate, LSP Client, User Server Settings with `"settings": { "harper-ls": { "language": "auto", "fallbackLanguage": "sk" } }`. harper-ls, harper-cli and the Sonnet plugin share the words you add, in `~/.config/harper-ls/`.

## Harper language plugin

[`plugin/`](plugin/) builds `harper-sk.wasm`, Slovak as a language plugin for
Harper's plugin host (Dronakurl's
[language plugin system](https://github.com/Dronakurl/harper/blob/feature/language-plugins/packages/web/src/routes/docs/integrations/language-plugins/%2Bpage.md)).
It embeds the data from this repository; numbered releases carry `harper-sk.wasm`
and give its sha256 in the release notes. See [`plugin/README.md`](plugin/README.md).

## Using the data in Harper

Harper embeds its dictionary at compile time
(`harper-core/src/spell/mutable_dictionary.rs`), so the Slovak build is made by
replacing the two English files and rebuilding:

```sh
cp data/dictionary.dict data/annotations.json path/to/harper/harper-core/
cargo build --release
```

## Trimming it down

The plugin embeds the full word list. It stores the dictionary as an automaton, in which the
full list takes about 0.4 MB more than the trimmed one. The trim described here is for Harper's
own dictionary, which holds every form separately.

Harper keeps its dictionary in memory, and memory scales with *expanded word
forms*. Slovak inflects heavily — 2.9 M forms out of 800 k entries, roughly 1.5 GB
resident — which is more than an editor plugin can ask for. `make trim` therefore
produces a smaller build under a budget of forms:

```sh
make trim FREQ_SNK=../snk_lemma.txt.bz2 FREQ_OS=../sk_full.txt \
  FREQ_NEWS="../slk_news_2020_100K-words.txt ../slk_newscrawl_2016_100K-words.txt \
             ../slk_wikipedia_2021_100K-words.txt" BUDGET=900000
```

The trim keeps paradigm cells, not whole entries. With `--morphology full` every
inflection class is split into sub-classes, one per case, number and gender, each
with its own flag, so an entry can keep the cells running text uses and drop the
rest: plain data, nothing Harper has to support. A whole adjective costs about 50
forms and text uses a handful of them, so the same memory holds far more words.
Each cell is valued by how often its forms occur in subtitles, news and Wikipedia,
and where none of them saw a form, by the lemma's frequency times the share such a
cell usually carries. The subtitles alone hardly know place names: until 2026-12-08
the trim dropped `Pezinku`, `Piešťanoch` and `Tatier`. Adding the news and
Wikipedia lists, and no longer lowering the value of capitalised entries, cut the
forms lost to the trim by 40 % on a news corpus the selection did not see, at the
same budget and without losing a form the subtitles know. The
flags that hold the base form's own morphology always stay with it, and so does every
class whose forms are in the build anyway, so a kept form keeps all its readings
(`pekného` stays both accusative and genitive). Closed classes (pronouns,
prepositions, conjunctions, particles, numerals) are kept whole.
Valuing forms rather than lemmas also keeps frequent words that hunspell-sk only has
as a form of a rare entry: `tomu` is the genitive of `tomus` there, `späť` an
imperative of `spätiť`, and a cut by lemma frequency dropped both.

Measured on text that played no part in the selection (office documents and
Slovak news), cells instead of entries halved the words the trim wrongly flags at
the same memory. The cost is a new kind of miss: an entry is in, one of its rarer
forms is not, and the first suggestion is then often another form of the same
word. A larger budget reduces both, which is why it is set close to Harper's limit.

`BUDGET` counts distinct word forms, which is what Harper's memory scales with.
Harper keeps its words in a hash table that doubles above 917 504 words; resident
memory for Slovak then jumps from about 415 MB to about 785 MB. 900 000 forms are
about 898 000 words in Harper. `check_data.py budget` counts the words the way
Harper does (case folded) and fails above 910 000, in `make trim`, `make retrim`
and in CI, so a re-plan or a growing source cannot cross the line unnoticed.
`data/trimmed/report.txt` shows how many entries are kept whole and how many in part.

`data/trimmed/keep_entries.tsv` records the plan entry by entry: which entries stay,
and of a partial one, which affix classes. Classes are named by a short hash of
their description in `annotations.json`, so the plan survives a renumbering of the
sub-class flags. A trim can therefore be reproduced without the frequency lists:
`make retrim` applies the plan to the current data, and the weekly rebuild does
exactly that. It does not re-plan, so entries hunspell-sk adds later stay out of
the trimmed build until someone runs `make trim` with the lists again.

When hunspell-sk changes an entry's flags, its classes no longer match the plan.
`apply_plan.py` then matches the entry by its word, as long as the word has one
such entry in the source and one in the plan. Homographs that were merged or split
cannot be matched that way and drop out, and so do flag-less forms that hunspell-sk
replaces with an entry and a paradigm. The weekly rebuild therefore repairs the
result by forms (`make retrim OLD_TRIM=… OLD_ANN=…`): every form of the old trimmed
build that the full data still has, and every word of `data/must_keep.txt`, gets
back the entry and the affix class that produce it at the smallest cost in new
forms, and the pull request lists what was put back. The plan itself does not
change. The rebuild then compares the new trimmed build with the old one
(`check_data.py trimloss`); if it still lost forms the full data has, the pull
request says so in its title and asks for a re-plan.

**For the trim, the frequency lists are a selection criterion only.** Not one word from them
enters the data: every word still comes from hunspell-sk (or from
`data/supplement.tsv`, see below), and the lists merely decide which of those
entries to keep. Entry selection was filtered using the
lemma frequency list of the prim-11.0-public-all corpus, Slovak National Corpus,
Ľ. Štúr Institute of Linguistics, Slovak Academy of Sciences, v. v. i.,
<https://korpus.sk>, with the OpenSubtitles frequency list
([hermitdave/FrequencyWords](https://github.com/hermitdave/FrequencyWords);
content CC BY-SA 4.0, code MIT) and the word lists of three Slovak samples of the
[Leipzig Corpora Collection](https://wortschatz.uni-leipzig.de/en/download/Slovak)
(news 2020, news crawl 2016, Wikipedia 2021; CC BY 4.0) valuing individual word forms.

The plugin also orders spelling suggestions by how common a word is: among
suggestions of the same kind, "ľudia" comes before the rare "lúdia" for "ludia".
It uses four coarse frequency classes derived from the same OpenSubtitles list,
in [`data/frequency/classes.tsv`](data/frequency/README.md), under CC BY-SA 4.0.

A few words hunspell-sk lacks are added by hand in
[`data/supplement.tsv`](data/supplement.tsv), one form per line with its part of
speech: `ten`, which hunspell-sk deleted in 961b77c, and `našom`, `našou`,
`nášmu`, which it never had. They always stay in the trimmed build, and a line
whose word hunspell-sk gets back is skipped with a note. Every line is reported
to hunspell-sk as well.

## How faithful is the translation

Two checks run in CI on every change (`.github/workflows/data-quality.yml`),
both using hunspell itself as the oracle, since it is the reference
implementation of the source dictionary. A third one does not, on purpose (see
below the table):

| Check | Question | Current |
|---|---|---|
| precision | is every form we generate a word hunspell accepts? | 809 are not, 0.028 % |
| coverage | of the running text hunspell covers, how much do we lose? | 0.05 % |

Coverage is weighted by frequency on purpose: losing `už` and losing
`Alma-atanásobný` are not the same event.

Because coverage asks hunspell which words exist, it cannot see a word
hunspell-sk deletes by mistake, as happened to `ten`. `check_data.py mustkeep`
therefore holds the trimmed build to a committed list of the 4 606 most common
forms ([`data/must_keep.txt`](data/must_keep.txt), written by
`scripts/gen_must_keep.py`); it runs in CI and in the weekly rebuild, whose pull
request then says "common words missing" in its title. A common word the trim
merely dropped is put back by the repair above, so what is left are words the full
data does not have at all: they belong in `data/supplement.tsv` and in a report to
hunspell-sk.

`unmunch` is deliberately not used as the reference. It over-generates — hunspell
rejects some 800 k of the 3.6 M forms it emits — and under-generates at the same
time, because it ignores the continuation flags that license `naj-` superlatives.
Agreement with it measures a third implementation's quirks rather than
correctness.

One known gap is not ours: Harper folds case when building its dictionary, so
when the source holds both a lower-case word and a capitalised spelling of it —
`kde` and the acronym `KDE`, `urán` and the planet `Urán` — only one survives,
taking every inflected form of the other with it. Of the 2 877 771 forms this
data expands to, Harper therefore builds 2 870 065: the 7 706 it drops all have
a case twin in the build, and they include words as common as `už` and `kde`.
It is tracked upstream in
[Automattic/harper#2411](https://github.com/Automattic/harper/issues/2411).

## Licensing

This repository is deliberately mixed, file by file:

- **`data/` — MPL-2.0**, inherited from hunspell-sk. Not relicensed.
- **`data/frequency/classes.tsv` — CC BY-SA 4.0**, derived from the OpenSubtitles
  frequency list. The classes are compiled into `harper-sk.wasm`, so the module and any
  package that carries it contain them; the licence text is in
  [`LICENSE-CC-BY-SA-4.0`](LICENSE-CC-BY-SA-4.0).
- **`data/must_keep.txt` — CC BY-SA 4.0**, the most common forms of the same
  OpenSubtitles list (only used by a check, not part of the module).
- **`scripts/`, `Makefile` — Apache-2.0**, so the tooling can be contributed to
  Harper itself if that turns out to be useful.
- **`plugin/` — Apache-2.0**, like Harper; two files come from
  [harper-german](https://github.com/Dronakurl/harper-german).

MPL-2.0 is a file-level copyleft licence and is compatible with Apache-2.0 in
this arrangement: the data files stay under MPL-2.0 wherever they travel,
including inside an Apache-2.0 project. See [`NOTICE`](NOTICE) for the full
statement.

## Maintenance

Slovak data for Harper is maintained by Branislav Klocok. Issues about the
*words themselves* — a missing word, a wrong inflection — belong to
[hunspell-sk](https://github.com/sk-spell/hunspell-sk), because that is where
the dictionary lives. Issues about the *translation* into Harper's format
belong here.
