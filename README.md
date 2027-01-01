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
| `data/dictionary.dict` | word list — 782 688 entries, expanding to 2 862 360 word forms |
| `data/annotations.json` | affix classes — 300 classes, 2 970 rules; suggestion hints (REP, MAP, KEY, TRY) |
| `scripts/dic2dict.py` | `sk_SK.dic` → `dictionary.dict` |
| `scripts/aff2annotations.py` | `sk_SK.aff` → `annotations.json` |
| `scripts/gen_superlatives.py` | the `naj-` forms Harper's format cannot express |
| `scripts/expand.py` | expand the data into word forms, without building Harper |
| `scripts/check_data.py` | precision and coverage checks against hunspell, common words that must not go missing |
| `Makefile` | fetch the source, rebuild |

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

hunspell-sk gives most forms one case, but many forms have several ("roku" is genitive,
dative and locative). `full` adds the others: for nouns from the class and the ending, rule
by rule; for adjectives the ending alone decides case, number and gender.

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
hunspell-sk side nothing. The plugin embeds the data, so what a rebuild adds or removes
reaches the module with its next release. The workflow can also be triggered by hand from the
Actions tab.

## What the releases contain

The releases of this repository come in three kinds, each with its own tag:

- `v…`: the Harper add-ons for Firefox, Thunderbird and Chrome, in two sets: `harper-modules` with English only, to which you add language modules, and `harper-sk`, a special build for Slovak users with the Slovak module inside.
- `tools-v…`: harper-ls and harper-cli for Linux (x86_64 and aarch64) and Windows (x86_64), built to load language plugins. There are no macOS builds. English is built in, every other language is a module that you install.
- `plugin-v…`: the Slovak module itself, `harper-sk.wasm`, for any Harper build with the plugin host.

For KDE applications that use Sonnet (KWrite, Kate and others) there is a separate Sonnet plugin, [braklo/harper-sonnet](https://github.com/braklo/harper-sonnet). It has no prebuilt downloads and is built from source as its README describes.

## Installing the browser and Thunderbird add-ons

The releases of this repository carry unofficial builds of Harper's browser extensions that check English and, with language modules, other languages. A module is a file `harper-<language>.wasm`; the [list of modules](https://github.com/sk-spell/harper-languages) says where to get them. Take `harper-modules` to add the languages you need yourself, or `harper-sk` if you want Slovak ready from the start. The two are separate add-ons with separate settings.

The Firefox add-on needs Firefox 146 or later, the Thunderbird add-on Thunderbird 140 or later. Text is checked on your computer and the add-ons send nothing anywhere.

Thunderbird: open Add-ons and Themes, choose Install Add-on From File from the gear menu and pick the .xpi. Open a new message and write something.

Firefox: open the signed .xpi from the release page in Firefox and confirm the installation. Harper only checks the sites it is enabled on, so allow the extension on the pages you want it for in the add-on permissions.

Chrome: unzip the .zip, open chrome://extensions, turn on developer mode, choose Load unpacked and select the folder. Chrome shows a developer-mode warning on every start.

To update the Thunderbird or Firefox add-on, install the new .xpi the same way. It replaces the old version and keeps its settings and your own words.

If you use both sets in Chrome, unzip each into its own folder.

To update the Chrome extension, unzip the new .zip over the same folder (or load the new folder and remove the old extension), then open chrome://extensions and click the reload button on the Harper card. Without the reload Chrome keeps running the old background page of the extension.

After an update, open the settings once, choose Slovak and click Reset to Defaults in the rules. Builds before v3.4.0-sk.1 saved a value for every Slovak rule, so a rule whose default has changed keeps the old value until you do that. Reset to Defaults also undoes rules you turned on or off yourself; your own words are kept.

**Automatic language detection.** Turn on "Detect the language automatically" in the settings and you do not have to switch languages: each sentence is checked in its own language. The label next to the text field shows a globe.

**Adding a language.** Click the Harper button in the toolbar, choose Settings and, under Add a language plugin, select the `.wasm` file.

`harper-modules` starts in English. `harper-sk` starts in Slovak on a new installation, and the badge next to the text field shows SK. An existing profile keeps the language it had saved. To choose a language yourself, pick it in the settings, then put the cursor in a text field and press Ctrl+Shift+Space, which moves between the chosen languages. The first switch can take several seconds while a dictionary loads.

Each add-on keeps the words you add in its own storage. To remove an add-on, remove it in the add-on manager of the browser or of Thunderbird.

## Editors and the command line

Unpack harper-ls and harper-cli from a `tools-v…` release, put them on your PATH and install the modules you need. For Slovak, take `harper-sk.wasm` from the latest `plugin-v…` release:

```sh
harper-cli plugin install harper-sk.wasm
harper-cli plugin list
```

`harper-cli lint --language sk file.txt` checks a file, and `harper-cli plugin remove sk` removes the module again. With the language setting `auto`, harper-ls checks each sentence in its own language; text too short to tell is checked in the language of its `fallbackLanguage` setting, which is English unless you set it to another one. Any editor that can run a language server works. In Kate, add harper-ls under Settings, Configure Kate, LSP Client, User Server Settings with `"settings": { "harper-ls": { "language": "auto", "fallbackLanguage": "sk" } }`. harper-ls, harper-cli and the Sonnet plugin share the words you add, in `~/.config/harper-ls/`.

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

Harper's own dictionary holds every word form separately, and Slovak has 2.9 M of them, so such a
build needs more than 1 GB of memory. The plugin stores the same list as one automaton; the
whole module is about 10 MB. Until December 2026 it embedded a list trimmed to 900 000 forms;
the trim and its scripts are in the history of this repository, last in `e04895d`.

## Frequency classes and words added by hand

The plugin orders spelling suggestions by how common a word is: among
suggestions of the same kind, "ľudia" comes before the rare "lúdia" for "ludia".
It uses four coarse frequency classes derived from the OpenSubtitles frequency list of
[hermitdave/FrequencyWords](https://github.com/hermitdave/FrequencyWords), in
[`data/frequency/classes.tsv`](data/frequency/README.md), under CC BY-SA 4.0.

A few words hunspell-sk lacks are added by hand in
[`data/supplement.tsv`](data/supplement.tsv), one form per line with its part of
speech: `ten`, which hunspell-sk deleted in 961b77c, and `našom`, `našou`,
`nášmu`, which it never had. A line whose word hunspell-sk gets back is skipped
with a note. Every line is reported to hunspell-sk as well.

## How faithful is the translation

Two checks run in CI on every change (`.github/workflows/data-quality.yml`),
both using hunspell itself as the oracle, since it is the reference
implementation of the source dictionary. A third one does not, on purpose (see
below the table):

| Check | Question | Current |
|---|---|---|
| precision | is every form we generate a word hunspell accepts? | 631 are not, 0.022 % |
| coverage | of the running text hunspell covers, how much do we lose? | 0.05 % |

Coverage is weighted by frequency on purpose: losing `už` and losing
`Alma-atanásobný` are not the same event.

Because coverage asks hunspell which words exist, it cannot see a word
hunspell-sk deletes by mistake, as happened to `ten`. `check_data.py mustkeep`
therefore holds the data to a committed list of the 4 605 most common forms
([`data/must_keep.txt`](data/must_keep.txt), written by
`scripts/gen_must_keep.py`); it runs in CI and in the weekly rebuild, whose pull
request then says "common words missing" in its title. Such words belong in
`data/supplement.tsv` and in a report to hunspell-sk.

`unmunch` is deliberately not used as the reference. It over-generates — hunspell
rejects some 800 k of the 3.6 M forms it emits — and under-generates at the same
time, because it ignores the continuation flags that license `naj-` superlatives.
Agreement with it measures a third implementation's quirks rather than
correctness.

One known gap is not ours: Harper folds case when building its dictionary, so
when the source holds both a lower-case word and a capitalised spelling of it —
`kde` and the acronym `KDE`, `urán` and the planet `Urán` — only one survives,
taking every inflected form of the other with it. Of the 2 862 360 forms this
data expands to, Harper therefore builds 2 854 571: the 7 789 it drops all have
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
