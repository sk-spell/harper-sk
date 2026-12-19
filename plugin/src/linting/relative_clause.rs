//! A missing comma at the end of a relative clause set into the main clause: `Ľudia, ktorí
//! prišli neskoro sa nezmestili` for `Ľudia, ktorí prišli neskoro, sa nezmestili` (Pravidlá
//! slovenského pravopisu, VIII.2.4.1, item 10a: a subordinate clause set into the main clause
//! is set off by commas before the clause word and at its end).
//!
//! Where the clause ends cannot be told without parsing, but a sign that it has ended can: after
//! the clause word (`ktorý`, `čo`, `kto` right after a comma), a second verb group follows its
//! own verb with no punctuation and no conjunction between them. The rule flags that second
//! verb and leaves the place of the comma to the writer (it goes before the verb or before its
//! subject: `čo sám zanedbal, Danko je …`), so it gives no suggestion.

use harper_core::linting::{Lint, LintKind, Linter};
use harper_core::spell::Dictionary;
use harper_core::{Document, Token, TokenKind, TokenStringExt};

use crate::messages::MessageLanguage;

/// Words that join two verbs inside the clause (`ktorý prišiel a odišiel`), or join a second
/// clause, so the verbs after them prove nothing.
const JOINING: &[&str] = &[
    "a",
    "i",
    "alebo",
    "ani",
    "ale",
    "no",
    "aj",
    "či",
    "ba",
    "než",
    "ako",
    "respektíve",
    "resp",
    "prípadne",
];

/// Words that open another clause inside the relative clause (`ktoré mu pripomínajú, kde je`);
/// the rule stops there, the comma before them is another rule's.
const CLAUSE_WORDS: &[&str] = &[
    "kde", "kam", "kade", "odkiaľ", "ako", "keď", "že", "aby", "čo", "kto", "pretože", "lebo",
    "ak", "kým", "hoci", "keby", "ktorý", "ktorá", "ktoré", "ktorí", "ktorého", "ktorej",
    "ktorému", "ktorom", "ktorým", "ktorú", "ktorých", "ktorými", "ktorou", "či", "kedy", "prečo",
];

/// Short words that stand inside a verb group without ending it: `ktorý sa nám už páčil`.
/// The auxiliaries `som`, `si`, `sme`, `ste`, `by` do not start a verb group on their own; they
/// go with a past form (`ktorý sme kúpili`).
const IN_VERB_GROUP: &[&str] = &[
    "sa", "si", "by", "som", "sme", "ste", "je", "sú", "ho", "mu", "ju", "ich", "im", "mi", "ti",
    "ma", "ťa", "nás", "vás", "nám", "vám", "jej", "to", "nie", "už", "ešte", "aj", "len",
];

/// Auxiliaries that never start a verb group by themselves.
const AUXILIARIES: &[&str] = &["som", "si", "sme", "ste", "by"];

/// Words the dictionary also has as a rare verb form: `tri` (`trieť`), `nič` (`ničiť`).
const NOT_VERBS: &[&str] = &["tri", "nič", "naraz", "top"];

pub struct SlovakCommaAfterRelativeClause<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> SlovakCommaAfterRelativeClause<T> {
    pub fn in_language(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    /// A word that can only be a verb form with a person or a past form: not an infinitive, an
    /// auxiliary, a capitalized word, or a word that can also be another part of speech.
    fn is_finite_verb(&self, word: &[char]) -> bool {
        let lower: String = word.iter().flat_map(|c| c.to_lowercase()).collect();
        if lower.ends_with('ť')
            || lower.chars().count() < 2
            || AUXILIARIES.contains(&lower.as_str())
            || NOT_VERBS.contains(&lower.as_str())
            || word.first().is_some_and(|c| c.is_uppercase())
        {
            return false;
        }
        let Some(metadata) = self.dictionary.get_word_metadata(word) else {
            return false;
        };
        let m = crate::morphology::of(&metadata);
        let verb = metadata.verb.is_some() || !m.verb.is_empty();
        let other = metadata.noun.is_some()
            || metadata.adjective.is_some()
            || metadata.adverb.is_some()
            || metadata.pronoun.is_some()
            || metadata.determiner.is_some()
            || metadata.conjunction.is_some()
            || metadata.preposition
            || !m.noun.is_empty()
            || !m.adjective.is_empty();
        verb && !other
    }

    /// Does the word look like the start of a new sentence whose full stop is missing: a
    /// capitalized word that the dictionary has in lowercase, or a word with a capital inside
    /// (`dieťaIránske`, two sentences run together)? A name (`Danko`) is not.
    fn starts_another_sentence(&self, word: &[char]) -> bool {
        let lower: Vec<char> = word.iter().flat_map(|c| c.to_lowercase()).collect();
        let capital_inside =
            word.iter().skip(1).any(|c| c.is_uppercase()) && word.iter().any(|c| c.is_lowercase());
        capital_inside
            || (word.first().is_some_and(|c| c.is_uppercase())
                && self.dictionary.contains_exact_word(&lower))
    }

    /// The first word of a second verb group in the clause that starts after `words[0]`.
    fn second_verb_group<'a>(&self, document: &Document, rest: &[&'a Token]) -> Option<&'a Token> {
        let mut groups = 0;
        let mut in_group = false;
        for token in rest {
            if !matches!(token.kind, TokenKind::Word(_)) {
                return None;
            }
            let word = document.get_span_content(&token.span);
            let lower: String = word.iter().flat_map(|c| c.to_lowercase()).collect();
            if CLAUSE_WORDS.contains(&lower.as_str())
                || JOINING.contains(&lower.as_str())
                || self.starts_another_sentence(word)
            {
                return None;
            }
            if self.is_finite_verb(word) {
                if !in_group {
                    groups += 1;
                    in_group = true;
                    if groups == 2 {
                        return Some(token);
                    }
                }
            } else if !IN_VERB_GROUP.contains(&lower.as_str()) {
                in_group = false;
            }
        }
        None
    }
}

/// Does `word` open a relative clause after a comma: a form of `ktorý`, `čo` or `kto`?
fn is_relative(word: &str) -> bool {
    let lower = word.to_lowercase();
    lower.starts_with("ktor") || lower == "čo" || lower == "kto"
}

impl<T: Dictionary> Linter for SlovakCommaAfterRelativeClause<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let mut lints = Vec::new();
        for paragraph in document.iter_paragraphs() {
            for sentence in paragraph.iter_sentences() {
                // Blank tokens left out, a non-breaking space too (it is not `Space` to the
                // lexer, harper-sk#59).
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
                for i in 1..words.len() {
                    let word: String = document.get_span_content(&words[i].span).iter().collect();
                    if !words[i - 1].kind.is_comma() || !is_relative(&word) {
                        continue;
                    }
                    let Some(verb) = self.second_verb_group(document, &words[i + 1..]) else {
                        continue;
                    };
                    let message = match self.language {
                        MessageLanguage::Slovak => format!(
                            "Vložená veta „{word} …“ sa končí čiarkou: chýba pred týmto slovesom alebo pred jeho podmetom."
                        ),
                        MessageLanguage::English => format!(
                            "The clause “{word} …” set into the sentence ends with a comma: it is missing before this verb or before its subject."
                        ),
                    };
                    lints.push(Lint {
                        span: verb.span,
                        lint_kind: LintKind::Punctuation,
                        suggestions: Vec::new(),
                        message,
                        priority: 31,
                    });
                }
            }
        }
        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá chýbajúcu čiarku na konci vloženej vety, napríklad Ľudia, ktorí prišli neskoro, sa nezmestili.",
            "Checks for a missing comma at the end of a relative clause set into the sentence",
        )
    }
}

#[cfg(test)]
mod tests {
    use harper_core::Document;
    use harper_core::linting::Linter;

    use super::SlovakCommaAfterRelativeClause;
    use crate::messages::MessageLanguage;
    use crate::parsers::PlainSlovak;
    use crate::spell::slovak_dictionary;

    fn flagged(text: &str) -> Vec<String> {
        let dictionary = slovak_dictionary();
        let document = Document::new(text, &PlainSlovak, &*dictionary);
        let mut rule = SlovakCommaAfterRelativeClause::in_language(
            dictionary.clone(),
            MessageLanguage::Slovak,
        );
        rule.lint(&document)
            .into_iter()
            .map(|lint| {
                assert!(lint.suggestions.is_empty());
                document.get_span_content(&lint.span).iter().collect()
            })
            .collect()
    }

    #[test]
    fn the_end_of_a_relative_clause_without_a_comma_is_flagged() {
        assert_eq!(
            flagged("Ľudia, ktorí prišli neskoro sa nezmestili."),
            ["nezmestili"]
        );
        assert_eq!(
            flagged("Deti, ktoré žijú v zlých podmienkach sú často choré."),
            ["sú"]
        );
        assert_eq!(
            flagged("Kto má záujem prezentácia bude zajtra."),
            Vec::<String>::new(),
            "no comma before kto: not a relative clause the rule sees"
        );
        assert_eq!(
            flagged("Pre tých, kto má záujem prezentácia bude zajtra."),
            ["bude"]
        );
        assert_eq!(
            flagged("Dom, ktorý sme kúpili minulý rok mal veľkú záhradu."),
            ["mal"]
        );
    }

    #[test]
    fn a_closed_or_joined_relative_clause_is_left_alone() {
        for text in [
            "Ľudia, ktorí prišli neskoro, sa nezmestili.",
            "Brat, ktorý prišiel a odišiel, sa nevrátil.",
            "Dom, ktorý sme kúpili, mal záhradu.",
            "Videl som muža, ktorý prišiel včera.",
            "Veci, ktoré mu budú pripomínať, kde je.",
            "Úlohy, ktoré tvoria minimálne tri časti.",
            "Vec, ktorá sa stihla uhnúť, sa nič nestalo.",
            // Infinitives and auxiliaries are not a second verb group.
            "Človek, ktorý chce prísť, je vítaný.",
            "Veci, ktoré by sme mohli urobiť.",
        ] {
            assert_eq!(flagged(text), Vec::<String>::new(), "{text}");
        }
    }
}
