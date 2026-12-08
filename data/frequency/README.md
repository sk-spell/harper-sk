# Frequency classes

`classes.tsv` tells the plugin how common a word form is, in four coarse classes, so that
among suggestions of the same kind the common word comes first: for "ludia", "ľudia"
(people) before the rare "lúdia" (sk-spell/harper-sk#28).

| Class | The form ranks among the most frequent forms of the list |
|---|---|
| 3 | 2,000 |
| 2 | 20,000 |
| 1 | 200,000 |
| 0 | lower, or not in the list (not written to the file) |

Only forms of the full data (`data/dictionary.dict` expanded through
`data/annotations.json`) are listed, lowercased, so every form comes from hunspell-sk. The
class is the only thing taken from the frequency list.

## Source and licence

The classes are derived from the Slovak OpenSubtitles frequency list of
[hermitdave/FrequencyWords](https://github.com/hermitdave/FrequencyWords)
(`content/2018/sk/sk_full.txt`), whose content is licensed under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) (the repository's code is
MIT). `classes.tsv` is therefore licensed under CC BY-SA 4.0 as well. It changes the list by
reducing the counts to the four rank classes above and keeping only forms that hunspell-sk
contains. See [`NOTICE`](../../NOTICE).

## Regenerating

```sh
make freq-classes FREQ_OS=path/to/sk_full.txt
```

`scripts/freq_classes.py` does the work. The plugin's `build.rs` turns the file into an FST
map at build time.

The weekly rebuild from hunspell-sk does not touch this file: forms that hunspell-sk adds
later have class 0 until someone regenerates it, which only means they are not moved ahead
of other suggestions.
