//! Runs the spell check over a corpus of one text per line (`\n` in a line is a line break) and
//! prints every flagged word as `word<TAB>suggestions`, comma-separated.
//! `cargo run --release --example spell_corpus -- <file>`
use std::io::{BufRead, BufReader};

use harper_plugin_api::{LanguagePlugin, LintRequest, PluginSuggestion};

fn main() {
    let mut plugin = harper_sk::plugin::Slovak::new();
    for path in std::env::args().skip(1) {
        let file = std::fs::File::open(&path).unwrap();
        for line in BufReader::new(file).lines() {
            let text = line.unwrap().replace("\\n", "\n");
            let chars: Vec<char> = text.chars().collect();
            for lint in plugin.lint(LintRequest::plain(text.clone())) {
                if lint.rule != "SlovakSpellCheck" {
                    continue;
                }
                let word: String = chars[lint.span.0..lint.span.1].iter().collect();
                let suggestions: Vec<String> = lint
                    .suggestions
                    .iter()
                    .filter_map(|s| match s {
                        PluginSuggestion::ReplaceWith(w) => Some(w.clone()),
                        _ => None,
                    })
                    .collect();
                println!("{word}\t{}", suggestions.join(","));
            }
        }
    }
}
