//! `s` and `z` mixed up: `s` (with) takes the instrumental, `z` (from, out of) the genitive. Spoken
//! Slovak often says both the same way, so the written form gets swapped: `s mesta` for `z
//! mesta`, `z ním` for `s ním`.
//!
//! The case comes from the morphology of the next word (sk-spell/harper-sk#31). The rule flags
//! only a form that can be in the wrong case alone: `s` before a form that can be genitive but
//! neither instrumental nor accusative (`s hodinu` means "about an hour"), `z` before a form that
//! can be instrumental but not genitive. A form that ends with `-ho` or `-ch` (`toho`, `cenného`,
//! `tých`, also `tohto`) is accusative only for a living being, which gives no amount, so there
//! the genitive decides.

use harper_core::linting::{Lint, LintKind, Linter, Suggestion};
use harper_core::spell::Dictionary;
use harper_core::{Document, Token, TokenKind, TokenStringExt};

use crate::messages::MessageLanguage;
use crate::morphology::GENITIVE;

const ACCUSATIVE: usize = 3;
const INSTRUMENTAL: usize = 6;

/// Personal pronouns in the instrumental only, which the dictionary has without morphology.
const INSTRUMENTAL_PRONOUNS: &[&str] = &[
    "ním", "ňou", "nimi", "mnou", "tebou", "sebou", "nami", "vami",
];

/// Personal pronouns in the genitive (and accusative, which `s` does not take with them).
const GENITIVE_PRONOUNS: &[&str] = &["neho", "nej", "nich", "mňa", "teba", "seba", "nás", "vás"];

/// Possessives that do not decline (`s jeho deťmi`), so their form says nothing about the case.
const FIXED_POSSESSIVES: &[&str] = &["jeho", "jej", "ich"];

/// Numerals that make an amount with the word before them: `s dobrých päť hodín`.
const NUMERALS: &[&str] = &[
    "pol",
    "pár",
    "niekoľko",
    "dva",
    "dve",
    "tri",
    "štyri",
    "päť",
    "šesť",
    "sedem",
    "osem",
    "deväť",
    "desať",
    "jedenásť",
    "dvanásť",
    "trinásť",
    "štrnásť",
    "pätnásť",
    "dvadsať",
    "tridsať",
    "štyridsať",
    "päťdesiat",
    "sto",
    "dvesto",
    "tristo",
    "tisíc",
];

/// Does `word` end like the genitive of a pronoun or an adjective that is also the accusative of
/// a living being?
fn has_living_ending(word: &[char]) -> bool {
    matches!(
        word,
        [.., 'h', 'o'] | [.., 'c', 'h'] | [.., 'h', 't', 'o'] | [.., 'h', 'o', 't', 'o']
    )
}

pub struct SlovakPrepositionCase<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> SlovakPrepositionCase<T> {
    pub fn in_language(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    /// Can `word` be only genitive (`Some(true)`) or only instrumental (`Some(false)`), as far
    /// as the two prepositions go? `None` when it can be both, neither, or is a verb.
    fn only_genitive(&self, word: &[char]) -> Option<bool> {
        let lower: String = word.iter().flat_map(|c| c.to_lowercase()).collect();
        if INSTRUMENTAL_PRONOUNS.contains(&lower.as_str()) {
            return Some(false);
        }
        if GENITIVE_PRONOUNS.contains(&lower.as_str()) {
            return Some(true);
        }
        if FIXED_POSSESSIVES.contains(&lower.as_str()) {
            return None;
        }
        let metadata = self.dictionary.get_word_metadata(word)?;
        let m = crate::morphology::of(&metadata);
        if !m.verb.is_empty() {
            return None;
        }
        let cases = if m.adjective.is_empty() {
            m.noun
        } else {
            m.adjective
        };
        if cases.is_empty() {
            return None;
        }
        let genitive = cases.has_case(GENITIVE);
        let instrumental = cases.has_case(INSTRUMENTAL);
        let amount = cases.has_case(ACCUSATIVE) && !has_living_ending(word);
        if genitive && !instrumental && !amount {
            Some(true)
        } else if instrumental && !genitive {
            Some(false)
        } else {
            None
        }
    }
}

impl<T: Dictionary> SlovakPrepositionCase<T> {
    /// Can `word` be in the instrumental (`bratom` is also dative plural)?
    fn can_be_instrumental(&self, word: &[char]) -> bool {
        self.dictionary.get_word_metadata(word).is_some_and(|m| {
            let m = crate::morphology::of(&m);
            m.noun.has_case(INSTRUMENTAL) || m.adjective.has_case(INSTRUMENTAL)
        })
    }
}

/// The other preposition, in the same vocalized form and case: `s` → `z`, `So` → `Zo`.
fn swapped(preposition: &str) -> String {
    preposition
        .chars()
        .map(|c| match c {
            's' => 'z',
            'S' => 'Z',
            'z' => 's',
            'Z' => 'S',
            other => other,
        })
        .collect()
}

impl<T: Dictionary> Linter for SlovakPrepositionCase<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let mut lints = Vec::new();
        for sentence in document.iter_sentences() {
            let words: Vec<&Token> = sentence
                .iter()
                .filter(|t| {
                    !t.kind.is_whitespace()
                        && !document
                            .get_span_content(&t.span)
                            .iter()
                            .all(|c| c.is_whitespace())
                })
                .collect();
            for (i, pair) in words.windows(2).enumerate() {
                if !matches!(pair[1].kind, TokenKind::Word(_)) {
                    continue;
                }
                let preposition: String = document.get_span_content(&pair[0].span).iter().collect();
                let with = match preposition.to_lowercase().as_str() {
                    "s" | "so" => true,
                    "z" | "zo" => false,
                    _ => continue,
                };
                let next = document.get_span_content(&pair[1].span);
                let Some(only_genitive) = self.only_genitive(next) else {
                    continue;
                };
                if only_genitive != with {
                    continue;
                }
                // An abbreviation does not decline (`s DNA`, `s U. S. Steelom`).
                if next.iter().all(|c| !c.is_lowercase()) {
                    continue;
                }
                let after = words.get(i + 2);
                // An amount with a numeral: `s dobrých päť hodín`, `s celých 10 km`.
                if with
                    && has_living_ending(next)
                    && after.is_some_and(|t| {
                        matches!(t.kind, TokenKind::Number(_)) || {
                            let word: String = document
                                .get_span_content(&t.span)
                                .iter()
                                .flat_map(|c| c.to_lowercase())
                                .collect();
                            NUMERALS.contains(&word.as_str())
                        }
                    })
                {
                    continue;
                }
                // A genitive that belongs to the next noun: `s ktorých zachovaním`, `s jej
                // bratom`. The noun after it then carries the case of `s`.
                if with
                    && after.is_some_and(|t| {
                        matches!(t.kind, TokenKind::Word(_))
                            && self.can_be_instrumental(document.get_span_content(&t.span))
                    })
                {
                    continue;
                }
                let fixed = swapped(&preposition);
                let next: String = next.iter().collect();
                let message = match (self.language, with) {
                    (MessageLanguage::Slovak, true) => format!(
                        "„{next}“ je v 2. páde, ten sa viaže s predložkou „{fixed}“ (odkiaľ?), nie „{preposition}“ (s kým, s čím?)."
                    ),
                    (MessageLanguage::Slovak, false) => format!(
                        "„{next}“ je v 7. páde, ten sa viaže s predložkou „{fixed}“ (s kým, s čím?), nie „{preposition}“ (odkiaľ?)."
                    ),
                    (MessageLanguage::English, true) => format!(
                        "“{next}” is genitive, which goes with “{fixed}” (from), not “{preposition}” (with)."
                    ),
                    (MessageLanguage::English, false) => format!(
                        "“{next}” is instrumental, which goes with “{fixed}” (with), not “{preposition}” (from)."
                    ),
                };
                lints.push(Lint {
                    span: pair[0].span,
                    lint_kind: LintKind::Grammar,
                    suggestions: vec![Suggestion::ReplaceWith(fixed.chars().collect())],
                    message,
                    priority: 31,
                });
            }
        }
        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá zámenu predložiek s a z podľa pádu, napríklad z mesta, s ním.",
            "Checks for s and z mixed up, by the case of the next word",
        )
    }
}

#[cfg(test)]
mod tests {
    use harper_core::Document;
    use harper_core::linting::{Linter, Suggestion};

    use super::SlovakPrepositionCase;
    use crate::messages::MessageLanguage;
    use crate::parsers::PlainSlovak;
    use crate::spell::slovak_dictionary;

    fn fixes(text: &str) -> Vec<String> {
        let dictionary = slovak_dictionary();
        let document = Document::new(text, &PlainSlovak, &*dictionary);
        let mut rule =
            SlovakPrepositionCase::in_language(dictionary.clone(), MessageLanguage::Slovak);
        rule.lint(&document)
            .into_iter()
            .map(|lint| match &lint.suggestions[..] {
                [Suggestion::ReplaceWith(w)] => w.iter().collect(),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn a_swapped_preposition_is_flagged() {
        assert_eq!(fixes("Prišiel s mesta."), ["z"]);
        assert_eq!(fixes("Išiel som z ním."), ["s"]);
        assert_eq!(fixes("Bojujú z mafiou."), ["s"]);
        assert_eq!(fixes("Vrátil sa so Slovenska."), ["zo"]);
        assert_eq!(fixes("Zober to zo sebou."), ["so"]);
        assert_eq!(fixes("Človek, z ktorým hovorím."), ["s"]);
        assert_eq!(fixes("Nič dobré s toho nebude."), ["z"]);
        assert_eq!(fixes("Jeden s tých domov je starý."), ["z"]);
        assert_eq!(fixes("Odišiel s tohto štátu."), ["z"]);
        assert_eq!(fixes("Príde aspoň jeden s nás."), ["z"]);
        assert_eq!(fixes("Vrátili sa s futbalového ihriska."), ["z"]);
    }

    #[test]
    fn the_right_preposition_is_left_alone() {
        for text in [
            "Prišiel z mesta.",
            "Išiel som s ním.",
            "Zober to so sebou.",
            "Vrátil sa zo Slovenska.",
            "Čakal s hodinu.",
            "Je to z dreva.",
            "Hovoril s Petrom.",
            "Jeden z nich prišiel.",
            "Podniky, s ktorých zachovaním sa ráta.",
            "Väzba s DNA je silná.",
            "Anna, ktorá aj s jej bratom poberá dôchodok.",
            "Podpísali memorandum s U. S. Steelom.",
            "Prišla s jeho tromi deťmi.",
            "Nesúhlasím s ich návrhom.",
            "Skončilo sa to s jej súhlasom.",
            "Uvidíme, kto s koho.",
            "Čakal s dobrú hodinu.",
            "Čakal s dobrých päť hodín.",
            "Prešli s celých 10 kilometrov.",
        ] {
            assert_eq!(fixes(text), Vec::<String>::new(), "{text}");
        }
    }
}
