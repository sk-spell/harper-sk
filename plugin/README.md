# harper-sk.wasm: Slovak for Harper as a language plugin

Slovak spell checking for [Harper](https://github.com/Automattic/harper), built as one WebAssembly
file that Harper's language plugin host loads (`harper-ls`, `harper-cli`, the browser extension,
Obsidian). The plugin system is Dronakurl's (Dronakurl/harper#14, branch
`feature/language-plugins`); this crate follows the German plugin,
[harper-german](https://github.com/Dronakurl/harper-german). How plugins are installed and
loaded is described on the
[language plugins page](https://github.com/Dronakurl/harper/blob/feature/language-plugins/packages/web/src/routes/docs/integrations/language-plugins/%2Bpage.md).

With a `harper-cli` that has the plugin host (for example from the `tools-v*` releases of this
repository), `harper-cli plugin install harper-sk.wasm` checks that the module loads and copies
it into the plugin directory, and `harper-cli words --language sk` lists its words.

The words come from [hunspell-sk](https://github.com/sk-spell/hunspell-sk) through the generator
in this repository (`../scripts/`, `../data/`, MPL-2.0); the plugin code is Apache-2.0.

## What it does

- `SlovakSpellCheck`: flags words that are not in the dictionary and suggests corrections, ranked
  with the hunspell-sk suggestion hints (REP, MAP, KEY, TRY) in `../data/annotations.json`.
- Grammar and typography rules in `src/linting/` (vocalization of s, z, k, v, commas before
  subordinate clauses, at the end of a relative clause and after a name that addresses someone,
  numerals such as "20-tich",
  spacing, units and percent, dashes, quotation marks, a capital letter at the start of a
  sentence) and Weir rules in `src/linting/weir_rules/`. Each rule has a Slovak name for the
  settings (`RULE_LABELS` in `src/linting/mod.rs`) and can be turned off on its own.
- Every message exists in Slovak and English (`src/messages.rs`; a Weir rule carries
  `messageSk` next to `message`). They are Slovak, the language of the text, until the host
  passes the language of its interface, which the plugin API cannot do yet; then a Slovak
  interface gets Slovak messages and any other interface English ones.
- Language detection (`detect_with`): Slovak letters (ľ, ĺ, ŕ, ô, and ä next to another Slovak
  letter) answer 0.97, letters shared with Czech 0.9, common Slovak words 0.85 or 0.6. Czech and
  Polish letters rule Slovak out.

## Building

```bash
just test          # native tests
just bake-pack     # expand the word list into pack/slovak.pack (baked into the module)
just test-plugin   # build the module and load it through harper-plugin-host
just release-files 0.3.0
```

`build.rs` reads `../data/trimmed/dictionary.dict` (the `full` feature: `../data/dictionary.dict`)
and `../data/annotations.json`, or the directory in `SK_DATA_DIR`. A pack is used only if it was
baked from exactly these data and this code; otherwise the dictionary is expanded at first use.

The pack holds the dictionary's tables ready to use, and the module reads them where they are
(`CompactDictionary::from_static_pack`): nothing is built or copied when the dictionary is first
needed. In a host that maps the compiled module from a file (`harper-ls`, `harper-cli`, the
Sonnet plugin, all through wasmtime with its cache on disk) those pages belong to the file and
are shared by every process that loads the module.

Measured on 19 December 2026 (trimmed list, 900,014 word forms, `harper-plugin-host` with a warm
cache): the module is 56.9 MB (25.0 MB compressed); the first load compiles it in about 2.5 s
(then cached), loading it from the cache takes about 20 ms and the first check after that about
22 ms. The dictionary then takes 2 MB of the process's own memory, plus the spellings that were
asked for as characters (about 2 MB after 5,000 sentences); before the pack was read in place it
took 92 MB and the first check 0.23 s.

## Known differences from the built-in module

- The dictionary is `CompactDictionary` from harper-german, which keeps the Slovak word forms in
  about a third of the memory of `FstDictionary`, extended to read its pack in place.
- The morphology in the data (case, number, gender, animacy, person, imperative) is carried
  into Harper's `LanguageBits` by the plugin (`src/morphology.rs`), because the core of the
  plugin branch drops the Slavic cases.
- Words that differ only in case ("se" and "Se") are suggested once.
- The English lexer splits "usídli" into "us" and "ídli" (Automattic/harper#774); the Slovak
  lexer reads such words whole.
