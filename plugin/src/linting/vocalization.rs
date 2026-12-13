//! A missing vocalized preposition: `s sestrou` for `so sestrou` (sk-spell/harper-sk#42).
//!
//! Slovak writes `so`, `zo`, `ku` and `vo` before a word that starts with the same or a similar
//! sound, and before the pronoun forms `mnou`, `mňa` and `mne`: `so sestrou`, `zo Žiliny`,
//! `ku garáži`, `vo vode`, `vo februári`, `so mnou`. The rule needs no grammatical case: the
//! preposition and the first letter of the next word decide it.
//!
//! What it leaves alone, because a one-letter `s`, `z`, `k` or `v` is often not a preposition or
//! the next word is not Slovak: a letter after a number (`5,62 s za víťazkou`, seconds), after an
//! apostrophe or hyphen (`Poor's`, `RM-S`), a word with a capital inside or followed by a hyphen
//! or digit (`SaS`, `F1`, `Su-27`), a capitalized word the dictionary does not know or one that
//! starts a name of several capitalized words or a number (`Strabag`, `Samsung Galaxy`), and a
//! capital letter in the middle of a sentence, which is a symbol (`písmenom Z za`).

use harper_core::linting::{Lint, LintKind, Linter, Suggestion};
use harper_core::spell::Dictionary;
use harper_core::{Document, Token, TokenKind, TokenStringExt};

use crate::messages::MessageLanguage;

pub struct SlovakVocalization<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> SlovakVocalization<T> {
    pub fn in_language(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    /// Does the dictionary know the capitalized word, as it is or in lower case?
    fn knows(&self, word: &[char]) -> bool {
        if self.dictionary.contains_word(word) {
            return true;
        }
        let lower: Vec<char> = word.iter().flat_map(|c| c.to_lowercase()).collect();
        self.dictionary.contains_word(&lower)
    }

    fn message(&self, vocalized: &str, next: &str) -> String {
        match self.language {
            MessageLanguage::Slovak => {
                format!("Pred „{next}“ sa píše „{vocalized}“.")
            }
            MessageLanguage::English => {
                format!("Slovak writes “{vocalized}” before “{next}”.")
            }
        }
    }
}

/// The vocalized form of the preposition `prep` before `next`, or `None` when it stays as it is.
fn vocalized(prep: char, next: &[char]) -> Option<&'static str> {
    let first = next.first()?.to_lowercase().next()?;
    let lower: String = next.iter().flat_map(|c| c.to_lowercase()).collect();
    match prep.to_lowercase().next()? {
        's' if matches!(first, 's' | 'z' | 'š' | 'ž') || lower == "mnou" => Some("so"),
        'z' if matches!(first, 's' | 'z' | 'š' | 'ž') || lower == "mňa" => Some("zo"),
        'k' if matches!(first, 'k' | 'g') => Some("ku"),
        'v' if matches!(first, 'v' | 'f') || lower == "mne" => Some("vo"),
        _ => None,
    }
}

/// Keeps the capital of `prep` on the vocalized form: `S` becomes `So`.
fn with_case_of(prep: char, vocalized: &str) -> String {
    if prep.is_uppercase() {
        let mut chars = vocalized.chars();
        let first = chars.next().map(|c| c.to_uppercase().collect::<String>());
        first.unwrap_or_default() + chars.as_str()
    } else {
        vocalized.to_owned()
    }
}

/// Is the character before `start` one a standalone preposition may follow: nothing, white
/// space after something other than a number, or an opening bracket or quote?
///
/// After a number the `s` or `z` may be a unit (`20 s zo štartu`, seconds) or part of a range
/// (`5 z 10`), so it is left alone. A word that only ends in a digit (`A4`, `COVID-19`,
/// `de79bf028`) is no number: `s sestrou` after it is a preposition.
fn stands_alone(source: &[char], start: usize) -> bool {
    let Some(&before) = start.checked_sub(1).and_then(|i| source.get(i)) else {
        return true;
    };
    if before.is_whitespace() {
        let end = source[..start]
            .iter()
            .rposition(|c| !c.is_whitespace())
            .map_or(0, |i| i + 1);
        let begin = source[..end]
            .iter()
            .rposition(|c| c.is_whitespace())
            .map_or(0, |i| i + 1);
        let previous = &source[begin..end];
        return !(previous.last().is_some_and(|c| c.is_ascii_digit())
            && !previous.iter().any(|c| c.is_alphabetic()));
    }
    matches!(before, '(' | '[' | '„' | '"' | '“' | '‚' | '‘' | '»' | '«')
}

fn is_word(token: &Token) -> bool {
    matches!(token.kind, TokenKind::Word(_))
}

impl<T: Dictionary> Linter for SlovakVocalization<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let mut lints = Vec::new();

        for paragraph in document.iter_paragraphs() {
            for sentence in paragraph.iter_sentences() {
                let mut seen_word = false;
                for (i, token) in sentence.iter().enumerate() {
                    if !is_word(token) {
                        continue;
                    }
                    let first_in_sentence = !seen_word;
                    seen_word = true;

                    let prep = document.get_span_content(&token.span);
                    let [prep] = prep else { continue };
                    if !matches!(prep.to_lowercase().next(), Some('s' | 'z' | 'k' | 'v')) {
                        continue;
                    }
                    // A capital letter that does not start the sentence is a symbol.
                    if prep.is_uppercase() && !first_in_sentence {
                        continue;
                    }
                    if !stands_alone(source, token.span.start) {
                        continue;
                    }

                    // The next token must be one space, then a word.
                    let (Some(space), Some(next)) = (sentence.get(i + 1), sentence.get(i + 2))
                    else {
                        continue;
                    };
                    if !matches!(space.kind, TokenKind::Space(1)) || !is_word(next) {
                        continue;
                    }
                    let next_chars = document.get_span_content(&next.span);
                    if next_chars.iter().skip(1).any(|c| c.is_uppercase()) {
                        continue;
                    }
                    if source
                        .get(next.span.end)
                        .is_some_and(|c| c.is_ascii_digit() || matches!(c, '-' | '–'))
                    {
                        continue;
                    }
                    let Some(form) = vocalized(*prep, next_chars) else {
                        continue;
                    };

                    if next_chars.first().is_some_and(|c| c.is_uppercase()) {
                        if !self.knows(next_chars) {
                            continue;
                        }
                        // The start of a name of several words or of a model number.
                        if let (Some(space), Some(after)) =
                            (sentence.get(i + 3), sentence.get(i + 4))
                            && matches!(space.kind, TokenKind::Space(1))
                        {
                            let after = document.get_span_content(&after.span);
                            if after
                                .first()
                                .is_some_and(|c| c.is_uppercase() || c.is_ascii_digit())
                            {
                                continue;
                            }
                        }
                    }

                    let replacement = with_case_of(*prep, form);
                    let next_str: String = next_chars.iter().collect();
                    lints.push(Lint {
                        span: token.span,
                        lint_kind: LintKind::Grammar,
                        message: self.message(&replacement, &next_str),
                        suggestions: vec![Suggestion::ReplaceWith(replacement.chars().collect())],
                        priority: 31,
                    });
                }
            }
        }

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Kontroluje, či predložky s, z, k a v majú tvar so, zo, ku a vo tam, kde ho slovenčina vyžaduje.",
            "Checks that the prepositions s, z, k and v take the vocalized form so, zo, ku and vo where Slovak requires it",
        )
    }
}

#[cfg(test)]
mod tests {
    use harper_core::Document;
    use harper_core::linting::{Linter, Suggestion};

    use super::SlovakVocalization;
    use crate::messages::MessageLanguage;
    use crate::parsers::PlainSlovak;
    use crate::spell::slovak_dictionary;

    /// The flagged preposition and its suggested form, for each lint in `text`.
    fn fixes(text: &str) -> Vec<(String, String)> {
        let dictionary = slovak_dictionary();
        let document = Document::new(text, &PlainSlovak, &*dictionary);
        let mut rule = SlovakVocalization::in_language(dictionary.clone(), MessageLanguage::Slovak);
        rule.lint(&document)
            .into_iter()
            .map(|lint| {
                let flagged: String = document.get_span_content(&lint.span).iter().collect();
                let Suggestion::ReplaceWith(fix) = &lint.suggestions[0] else {
                    panic!("not a replacement");
                };
                (flagged, fix.iter().collect())
            })
            .collect()
    }

    fn flags(text: &str, prep: &str, form: &str) {
        assert_eq!(
            fixes(text),
            vec![(prep.to_owned(), form.to_owned())],
            "{text}"
        );
    }

    fn allows(text: &str) {
        assert_eq!(fixes(text), vec![], "{text}");
    }

    #[test]
    fn s_and_z_before_a_sibilant() {
        flags("Prišiel s sestrou.", "s", "so");
        flags("Ide z školy domov.", "z", "zo");
        flags("Hovorila s ženou.", "s", "so");
        flags("Vrátil sa z Žiliny.", "z", "zo");
    }

    #[test]
    fn k_before_k_or_g_and_v_before_v_or_f() {
        flags("Šiel k kamarátovi.", "k", "ku");
        flags("Zaparkoval k garáži.", "k", "ku");
        flags("Ryby žijú v vode.", "v", "vo");
        flags("Stalo sa to v februári.", "v", "vo");
    }

    #[test]
    fn pronoun_forms() {
        flags("Pôjdeš s mnou?", "s", "so");
        flags("Nerob si z mňa žarty.", "z", "zo");
        flags("Niečo v mne zostalo.", "v", "vo");
    }

    #[test]
    fn a_capital_at_the_start_of_a_sentence_is_kept() {
        flags("S sestrou sme sa nevideli.", "S", "So");
        flags("Prišli domov. V vode bolo chladno.", "V", "Vo");
    }

    #[test]
    fn the_message_names_both_words() {
        let dictionary = slovak_dictionary();
        let text = "Prišiel s sestrou.";
        let document = Document::new(text, &PlainSlovak, &*dictionary);
        for (language, expected) in [
            (MessageLanguage::Slovak, "Pred „sestrou“ sa píše „so“."),
            (
                MessageLanguage::English,
                "Slovak writes “so” before “sestrou”.",
            ),
        ] {
            let mut rule = SlovakVocalization::in_language(dictionary.clone(), language);
            let messages: Vec<String> = rule
                .lint(&document)
                .into_iter()
                .map(|l| l.message)
                .collect();
            assert_eq!(messages, vec![expected.to_owned()]);
        }
    }

    #[test]
    fn correct_forms_and_other_words_are_left_alone() {
        allows("Prišiel so sestrou zo školy ku kamarátovi a sadol si vo vode.");
        allows("Prišiel s bratom z domu k mame a sedel v izbe.");
        allows("Šiel s ním a hovoril o ňom.");
    }

    #[test]
    fn numbers_units_and_symbols_are_left_alone() {
        allows("Skončila s odstupom 5,62 s za víťazkou.");
        allows("Bežal 20 s zo štartu.");
        allows("Auto má 6k km a stojí 5 s 5 eurami.");
        allows("Počítame s 5 kusmi a z 10 vyberieme.");
        allows("Označuje sa písmenom Z za časovým údajom.");
        allows("To sme v F1 videli už veľakrát.");
        allows("Prišiel o 18:28 s sestrou.");
    }

    /// A word that ends in a digit is no number (sk-spell/harper-sk#78).
    #[test]
    fn a_word_ending_in_a_digit_is_no_number() {
        flags("Commit de79bf028 s sestrou.", "s", "so");
        flags("Model A4 s sedadlami.", "s", "so");
        flags("Pacienti s COVID-19 s zápalom pľúc.", "s", "so");
    }

    #[test]
    fn abbreviations_and_foreign_names_are_left_alone() {
        allows("Odišiel z SaS a vrátil sa.");
        allows("Prišiel z USA a hovoril s CD v ruke.");
        allows("Vrátil sa k CD prehrávaču.");
        allows("Rating znížila agentúra Standard & Poor's zo začiatku.");
        allows("Agentúra Moody's zhoršila výhľad.");
        allows("Vyhral spolu s Samsung Galaxy telefónom.");
        allows("Podpísal zmluvu so firmou a s Strabag.");
        allows("V porovnaní s Su-27UB pribudol kokpit.");
        allows("Pridal sa k Guns N’ Roses v roku 1991.");
    }

    #[test]
    fn a_preposition_glued_to_another_character_is_left_alone() {
        allows("Klienti RM-S si ho vypýtajú.");
        allows("Pozri stranu s/z sekcie.");
    }
}
