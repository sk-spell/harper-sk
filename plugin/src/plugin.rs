//! Slovak as a Harper language plugin: the [`LanguagePlugin`] implementation and its WebAssembly
//! exports.

use std::collections::BTreeMap;
use std::sync::Arc;

use harper_core::linting::{FlatConfig, Lint, LintGroup};
use harper_core::parsers::{Markdown, MarkdownOptions, OrgMode, Parser};
use harper_core::spell::{Dictionary, MergedDictionary, MutableDictionary};
use harper_core::{DictWordMetadata, Document, remove_overlaps_map};
use harper_plugin_api::{
    ABI_VERSION, DialectInfo, LanguagePlugin, LintRequest, PluginConfig, PluginInfo, PluginLint,
    Region, RuleGroup, UnknownWord, UnknownWords, export_plugin, lint_to_plugin,
};

use crate::language_detection::{slovak_confidence, slovak_confidence_given_english};
use crate::linting::slovak_spell_check::{base_letter, for_each_word};
use crate::linting::{DEFAULT_OFF, RULE_GROUPS, RULE_LABELS, new_curated_slovak};
use crate::messages::MessageLanguage;
use crate::parsers::PlainSlovak;
use crate::spell::slovak_dictionary;

/// The `harper-core` this plugin is built against. A test checks it against `Cargo.lock`, so it
/// cannot fall behind the pinned core again (it said 3.3.0 on 3.4.0).
const HARPER_CORE_VERSION: &str = "3.5.0";

pub struct Slovak {
    base: Arc<dyn Dictionary>,
    /// The dictionary the linters were built with: `base`, plus the user's words.
    dictionary: Arc<MergedDictionary>,
    /// The user's words in `dictionary`, to tell whether a request brings other ones.
    user_words: Vec<String>,
    /// The language the linters in `group` write their messages in.
    messages: MessageLanguage,
    group: LintGroup,
}

impl Slovak {
    fn parser(format: &str) -> Box<dyn Parser> {
        match format {
            "markdown" => Box::new(
                Markdown::with_inline_parser(MarkdownOptions::default(), |source| {
                    PlainSlovak.parse(source)
                })
                .non_english(),
            ),
            "org" => Box::new(
                OrgMode::with_inline_parser(|source| PlainSlovak.parse(source)).non_english(),
            ),
            _ => Box::new(PlainSlovak),
        }
    }

    /// Lint `chars` as `format` and report spans relative to `offset`.
    fn lint_chars(&mut self, chars: &[char], format: &str, offset: usize) -> Vec<PluginLint> {
        let parser = Self::parser(format);
        let document = Document::new_from_chars(chars.to_vec().into(), &parser, &*self.dictionary);

        let mut lints: BTreeMap<String, Vec<Lint>> = self.group.organized_lints(&document);
        remove_overlaps_map(&mut lints);

        lints
            .iter()
            .flat_map(|(rule, lints)| {
                lints.iter().map(move |lint| {
                    let mut lint = lint_to_plugin(lint, rule);
                    lint.span = (lint.span.0 + offset, lint.span.1 + offset);
                    lint
                })
            })
            .collect()
    }

    fn apply_config(&mut self, config: &PluginConfig) {
        for (rule, enabled) in config {
            if let Some(enabled) = enabled
                && self.group.contains_key(rule)
            {
                self.group.config.set_rule_enabled(rule, *enabled);
            }
        }
    }

    /// Rebuild the dictionary and the linters with `words` as the user's words.
    fn use_user_words(&mut self, words: Vec<String>) {
        if words == self.user_words {
            return;
        }
        let mut user = MutableDictionary::new();
        user.extend_words(words.iter().map(|w| {
            (
                w.chars().collect::<Vec<char>>(),
                DictWordMetadata::default(),
            )
        }));

        let mut merged = MergedDictionary::new();
        merged.add_dictionary(self.base.clone());
        merged.add_dictionary(Arc::new(user));
        // The linters hold on to the dictionary, so they are rebuilt with the new one.
        self.dictionary = Arc::new(merged);
        self.user_words = words;
        self.rebuild_linters();
    }

    /// Write the messages for an interface in the language `tag` (BCP 47, such as `en-GB`):
    /// Slovak for a Slovak interface, English for any other. `None`, or a tag that is not one,
    /// goes back to the language of the text.
    ///
    /// Called with [`LintRequest::message_language`] on every request.
    pub fn set_message_language(&mut self, tag: Option<&str>) {
        let language = tag
            .and_then(MessageLanguage::for_interface)
            .unwrap_or_default();
        if language != self.messages {
            self.messages = language;
            self.rebuild_linters();
        }
    }

    /// Build the linters again for the current dictionary and message language, keeping the
    /// rules the user switched off.
    fn rebuild_linters(&mut self) {
        let config: FlatConfig = self.group.config.clone();
        self.group =
            new_curated_slovak(self.dictionary.clone(), self.messages).with_lint_config(config);
    }
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

impl LanguagePlugin for Slovak {
    fn info() -> PluginInfo {
        PluginInfo {
            id: "sk".into(),
            name: "Slovenčina".into(),
            plugin_version: env!("CARGO_PKG_VERSION").into(),
            abi: ABI_VERSION,
            harper_core_version: HARPER_CORE_VERSION.into(),
            dialects: vec![DialectInfo {
                id: "Standard".into(),
                name: "Slovensko".into(),
                aliases: names(&["Slovakia", "SK", "sk-SK", "sk_SK"]),
            }],
            default_dialect: Some("Standard".into()),
            // What the multilingual build of Harper accepted for Slovak, so its settings keep
            // working.
            aliases: names(&["Slovak", "Slovencina"]),
        }
    }

    fn new() -> Self {
        let base: Arc<dyn Dictionary> = slovak_dictionary();
        let mut merged = MergedDictionary::new();
        merged.add_dictionary(base.clone());
        let dictionary = Arc::new(merged);
        let messages = MessageLanguage::default();
        Self {
            group: new_curated_slovak(dictionary.clone(), messages),
            base,
            dictionary,
            user_words: Vec::new(),
            messages,
        }
    }

    fn lint(&mut self, req: LintRequest) -> Vec<PluginLint> {
        self.set_message_language(req.message_language.as_deref());
        if let Some(words) = req.user_words.clone() {
            self.use_user_words(words);
        }
        if let Some(config) = &req.config {
            self.apply_config(config);
        }

        let chars: Vec<char> = req.text.chars().collect();

        match &req.regions {
            None => self.lint_chars(&chars, &req.format, 0),
            Some(regions) => regions
                .iter()
                .filter(|Region { start, end, .. }| start < end && *end <= chars.len())
                .flat_map(|region| {
                    self.lint_chars(
                        &chars[region.start..region.end],
                        &region.format,
                        region.start,
                    )
                })
                .collect(),
        }
    }

    fn lint_descriptions(&self) -> BTreeMap<String, String> {
        self.group
            .all_descriptions()
            .into_iter()
            .map(|(rule, description)| (rule.to_owned(), description.to_owned()))
            .collect()
    }

    fn default_config(&self) -> PluginConfig {
        self.group
            .iter_keys()
            .map(|rule| (rule.to_owned(), Some(!DEFAULT_OFF.contains(&rule))))
            .collect()
    }

    fn rule_groups() -> Vec<RuleGroup> {
        RULE_GROUPS
            .iter()
            .map(|(label, description, rules)| RuleGroup {
                label: (*label).into(),
                description: (*description).into(),
                rules: names(rules),
            })
            .collect()
    }

    fn rule_labels() -> BTreeMap<String, String> {
        RULE_LABELS
            .iter()
            .map(|(rule, label)| ((*rule).into(), (*label).into()))
            .collect()
    }

    /// The forms in the Slovak dictionary, for `harper-cli words --language sk`. The user's
    /// words are not part of it.
    fn words(&mut self, offset: usize, limit: usize) -> Option<Vec<String>> {
        Some(slovak_dictionary().spellings(offset..offset.saturating_add(limit)))
    }

    /// The words the spell check would underline, without the cost of its suggestions and of
    /// the other rules.
    fn unknown_words(&mut self, text: &str, user_words: Option<&[String]>) -> Option<UnknownWords> {
        if let Some(words) = user_words {
            self.use_user_words(words.to_vec());
        }
        let chars: Vec<char> = text.chars().collect();
        let document = Document::new_from_chars(chars.into(), &PlainSlovak, &*self.dictionary);
        let slovak = slovak_dictionary();
        let mut answer = UnknownWords::default();
        for_each_word(&document, &*self.dictionary, |span, _, known| {
            answer.words += 1;
            if !known {
                let word = document.get_span_content(&span);
                answer.unknown.push(UnknownWord {
                    start: span.start,
                    end: span.end,
                    only_diacritics_missing: slovak.has_word_but_for_diacritics(word, base_letter),
                });
            }
        });
        Some(answer)
    }

    fn detect(text: &str, english_ratio: Option<f32>) -> Option<f32> {
        match english_ratio {
            Some(ratio) => slovak_confidence_given_english(text, ratio),
            None => slovak_confidence(text),
        }
    }
}

export_plugin!(Slovak);

#[cfg(test)]
mod tests {
    use harper_plugin_api::UnknownWords;

    fn unknown(plugin: &mut Slovak, text: &str) -> (usize, Vec<(String, bool)>) {
        let UnknownWords { words, unknown } = plugin.unknown_words(text, None).unwrap();
        let chars: Vec<char> = text.chars().collect();
        let listed = unknown
            .iter()
            .map(|w| {
                (
                    chars[w.start..w.end].iter().collect(),
                    w.only_diacritics_missing,
                )
            })
            .collect();
        (words, listed)
    }

    #[test]
    fn unknown_words_are_the_words_the_spell_check_underlines() {
        let mut plugin = Slovak::new();
        let text = "Dakujem za správu, zajtra ti xyzq pošlem. This is not Slovak at all.";
        let (words, listed) = unknown(&mut plugin, text);
        assert_eq!(words, 13);

        let mut spelling: Vec<(usize, usize)> = plugin
            .lint(LintRequest::plain(text))
            .iter()
            .filter(|lint| lint.kind == "Spelling")
            .map(|lint| lint.span)
            .collect();
        spelling.sort_unstable();
        let answer = plugin.unknown_words(text, None).unwrap();
        let spans: Vec<(usize, usize)> = answer.unknown.iter().map(|w| (w.start, w.end)).collect();
        assert_eq!(spans, spelling);
        assert!(listed.contains(&("xyzq".to_owned(), false)), "{listed:?}");
        assert!(listed.contains(&("This".to_owned(), false)), "{listed:?}");
    }

    #[test]
    fn unknown_words_tell_missing_diacritics_from_other_words() {
        let mut plugin = Slovak::new();
        let (words, listed) = unknown(&mut plugin, "Dakujem, uz to mam, zltucky kon nice.");
        assert_eq!(words, 7);
        for word in ["Dakujem", "uz", "zltucky"] {
            assert!(
                listed.contains(&(word.to_owned(), true)),
                "{word}: {listed:?}"
            );
        }
        assert!(listed.contains(&("nice".to_owned(), false)), "{listed:?}");
        // Correct Slovak has no unknown word.
        assert_eq!(unknown(&mut plugin, "Ďakujem, už to mám.").1, []);
    }

    #[test]
    fn unknown_words_know_the_words_of_the_user() {
        let mut plugin = Slovak::new();
        assert_eq!(unknown(&mut plugin, "Volá sa Xyzq.").1.len(), 1);
        let words = ["Xyzq".to_owned()];
        let answer = plugin.unknown_words("Volá sa Xyzq.", Some(&words)).unwrap();
        assert!(answer.unknown.is_empty());
    }

    /// `HARPER_CORE_VERSION` is the `harper-core` version locked in `Cargo.lock`.
    #[test]
    fn core_version_matches_the_lock_file() {
        let lock = include_str!("../Cargo.lock");
        let locked = lock
            .split("[[package]]")
            .find(|p| p.contains("name = \"harper-core\""))
            .and_then(|p| p.lines().find_map(|l| l.strip_prefix("version = ")))
            .map(|v| v.trim_matches('"'));
        assert_eq!(locked, Some(super::HARPER_CORE_VERSION));
    }

    use harper_plugin_api::{LanguagePlugin, LintRequest};

    use super::Slovak;

    /// Hosts find the plugin by these names, e.g. a harper-ls setting `"dialect": "Slovak"`.
    /// The descriptions in the settings follow the message language, like the messages
    /// (ADR-0019 in the project notes): Slovak by default, English for another interface.
    #[test]
    fn descriptions_follow_the_message_language() {
        let mut plugin = Slovak::new();
        let slovak = plugin.lint_descriptions();
        // Every rule in the settings has one.
        assert_eq!(slovak.len(), plugin.default_config().len());
        for (rule, description) in &slovak {
            assert!(
                !description.is_empty() && !description.starts_with("Checks"),
                "{rule}: {description}"
            );
        }
        assert!(slovak["SlovakSpacing"].starts_with("Hľadá dve medzery"));
        assert!(slovak["VDnes"].starts_with("Opravuje"));

        plugin.set_message_language(Some("en-GB"));
        let english = plugin.lint_descriptions();
        assert_eq!(english.len(), slovak.len());
        assert!(english["SlovakSpacing"].starts_with("Checks for two spaces"));
        assert!(english["VDnes"].starts_with("Corrects"));
    }

    #[test]
    fn straight_quotes_are_off_by_default() {
        let config = Slovak::new().default_config();
        assert_eq!(config.get("SlovakStraightQuotes"), Some(&Some(false)));
        assert_eq!(config.get("SlovakDateSpace"), Some(&Some(false)));
        assert_eq!(config.get("SlovakTimePoint"), Some(&Some(false)));
        assert_eq!(config.get("SlovakSentenceStart"), Some(&Some(true)));
        assert_eq!(config.get("SlovakSpacing"), Some(&Some(true)));
        let mut plugin = Slovak::new();
        let lints = plugin.lint(LintRequest::plain("Povedal \"áno\" a odišiel."));
        assert!(
            lints.iter().all(|l| l.rule != "SlovakStraightQuotes"),
            "{lints:?}"
        );
        let lints = plugin.lint(LintRequest::plain("Prišiel domov. potom odišiel."));
        assert!(
            lints.iter().any(|l| l.rule == "SlovakSentenceStart"),
            "{lints:?}"
        );
    }

    #[test]
    fn every_rule_is_in_exactly_one_group() {
        let rules: Vec<String> = Slovak::new().default_config().into_keys().collect();
        let grouped: Vec<String> = Slovak::rule_groups()
            .into_iter()
            .flat_map(|group| group.rules)
            .collect();
        for rule in &rules {
            assert_eq!(
                grouped.iter().filter(|g| *g == rule).count(),
                1,
                "{rule} must be in exactly one group"
            );
        }
        for rule in &grouped {
            assert!(
                rules.contains(rule),
                "group names {rule}, which is not a rule"
            );
        }
    }

    #[test]
    fn every_rule_has_exactly_one_label() {
        let mut rules: Vec<String> = Slovak::new().default_config().into_keys().collect();
        let mut labelled: Vec<String> = crate::linting::RULE_LABELS
            .iter()
            .map(|(rule, _)| rule.to_string())
            .collect();
        rules.sort();
        labelled.sort();
        assert_eq!(labelled, rules);
        assert_eq!(
            Slovak::rule_labels()["SlovakSpacing"],
            "Medzery medzi slovami a pri interpunkcii"
        );
    }

    #[test]
    fn answers_to_its_names_and_dialect() {
        let info = Slovak::info();
        for name in ["sk", "Slovenčina", "slovak", "Slovensko", "sk-SK", "SK"] {
            assert!(info.answers_to(name), "{name}");
        }
        assert!(!info.answers_to("German"));
    }

    /// `harper-cli words --language sk` asks page by page; the pages fit together and end with
    /// the dictionary.
    #[test]
    fn lists_its_words_page_by_page() {
        let mut plugin = Slovak::new();
        let count = crate::spell::slovak_dictionary().len();
        let first = plugin.words(0, 3).unwrap();
        assert_eq!(first.len(), 3);
        assert_eq!(plugin.words(1, 1).unwrap(), first[1..2]);
        assert_eq!(plugin.words(count - 2, 10).unwrap().len(), 2);
        assert!(plugin.words(count, 10).unwrap().is_empty());
        assert!(plugin.words(usize::MAX, 10).unwrap().is_empty());
    }

    #[test]
    fn user_words_in_the_request_are_not_flagged() {
        let mut plugin = Slovak::new();
        let text = "Dohodli sa s firmou Qwyrtex.";
        let flagged = |plugin: &mut Slovak, req: LintRequest| {
            plugin
                .lint(req)
                .into_iter()
                .any(|l| l.rule == "SlovakSpellCheck")
        };
        assert!(flagged(&mut plugin, LintRequest::plain(text)));
        let mut req = LintRequest::plain(text);
        req.user_words = Some(vec!["Qwyrtex".into()]);
        assert!(!flagged(&mut plugin, req));
    }

    /// Words hunspell-sk lacks, which `data/supplement.tsv` adds: `ten` was deleted from it in
    /// 961b77c, the three forms of `náš` were never there.
    #[test]
    fn supplement_words_are_not_flagged() {
        let mut plugin = Slovak::new();
        let text = "Ten pes je ten istý ako včera. V našom dome bývame s našou mamou. \
                    Nášmu susedovi sme to povedali.";
        let flagged: Vec<_> = plugin
            .lint(LintRequest::plain(text))
            .into_iter()
            .filter(|l| l.rule == "SlovakSpellCheck")
            .map(|l| {
                text.chars()
                    .skip(l.span.0)
                    .take(l.span.1 - l.span.0)
                    .collect::<String>()
            })
            .collect();
        assert!(flagged.is_empty(), "flagged {flagged:?}");
    }

    #[test]
    fn messages_follow_the_interface_language() {
        let mut plugin = Slovak::new();
        let text = "Sme stastni. v dnes je pekný deň.";
        let messages = |plugin: &mut Slovak, language: Option<&str>| -> Vec<String> {
            let mut req = LintRequest::plain(text);
            req.message_language = language.map(str::to_owned);
            let mut lints = plugin.lint(req);
            lints.sort_by_key(|l| l.span);
            lints.into_iter().map(|l| l.message).collect()
        };

        let slovak = messages(&mut plugin, None);
        assert_eq!(slovak.len(), 2, "{slovak:?}");
        assert!(slovak[0].starts_with("Slovo „stastni“"), "{slovak:?}");
        assert!(slovak[1].starts_with("Správne je"), "{slovak:?}");

        let english = messages(&mut plugin, Some("en-GB"));
        assert!(english[0].starts_with("The word “stastni”"), "{english:?}");
        assert!(
            english[1].starts_with("The correct phrase is"),
            "{english:?}"
        );

        assert_eq!(messages(&mut plugin, Some("sk")), slovak);
        assert_eq!(messages(&mut plugin, None), slovak);
    }

    #[test]
    fn switching_the_message_language_keeps_rules_switched_off() {
        let mut plugin = Slovak::new();
        let mut req = LintRequest::plain("v dnes je pekný deň.");
        req.config = Some([("VDnes".to_string(), Some(false))].into_iter().collect());
        assert!(plugin.lint(req).iter().all(|l| l.rule != "VDnes"));
        let mut req = LintRequest::plain("v dnes je pekný deň.");
        req.message_language = Some("en".into());
        assert!(plugin.lint(req).iter().all(|l| l.rule != "VDnes"));
    }
}
