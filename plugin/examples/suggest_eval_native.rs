//! The suggestions the plugin gives for a list of typos, run natively (no wasm build needed).
//!
//! stdin: `kind \t correct \t typo` per line (the 633 typos of the Slovak measurements);
//! stdout: the same line + `\t` the first five suggestions, comma-separated.

use std::io::BufRead;

use harper_plugin_api::{LanguagePlugin, LintRequest, PluginSuggestion};

fn main() {
    let mut plugin = harper_sk::plugin::Slovak::new();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let typo = line.split('\t').nth(2).unwrap();
        let top: Vec<String> = plugin
            .lint(LintRequest::plain(typo.to_string()))
            .iter()
            .find(|l| l.rule == "SlovakSpellCheck")
            .map(|l| {
                l.suggestions
                    .iter()
                    .filter_map(|s| match s {
                        PluginSuggestion::ReplaceWith(w) => Some(w.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        println!("{line}\t{}", top.join(","));
    }
}
