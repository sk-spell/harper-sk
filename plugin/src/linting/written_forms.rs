//! Two mistakes in how something is written, seen in the characters alone:
//!
//! - a comma before `atď.`, `a pod.`, `a i.` or `a podobne`, which close a list without one
//!   (`jablká, hrušky, atď.` → `jablká, hrušky atď.`; sk-spell/harper-sk#47);
//! - a numeral with a spelled-out ending: `20-tich`, `6-tej`, `30-ho`. Slovak writes the number
//!   alone (`20 rokov`), an ordinal with a full stop (`6. hodina`), or the word
//!   (`dvadsiatich`; sk-spell/harper-sk#48). A compound such as `10-ročný` is left alone.

use harper_core::linting::{Lint, LintKind, Linter, Suggestion};
use harper_core::{Document, Span};

use crate::messages::MessageLanguage;

/// What closes a list and takes no comma before it, each with the character that must follow.
const LIST_ENDINGS: &[&str] = &["atď.", "a pod.", "a i.", "a podobne"];

/// Endings that make a numeral a cardinal (`20-tich` → `20`).
pub(crate) const CARDINAL_ENDINGS: &[&str] = &["ti", "tich", "tim", "timi"];

/// Endings that make a numeral an ordinal (`6-tej` → `6.`).
pub(crate) const ORDINAL_ENDINGS: &[&str] = &[
    "ho", "teho", "tej", "tom", "ty", "tý", "tá", "té", "tí", "hý", "há", "hé",
];

fn starts_with(source: &[char], at: usize, text: &str) -> bool {
    text.chars()
        .enumerate()
        .all(|(offset, c)| source.get(at + offset) == Some(&c))
}

fn ends_a_word(source: &[char], at: usize) -> bool {
    source.get(at).is_none_or(|c| !c.is_alphanumeric())
}

pub struct SlovakCommaBeforeListEnding {
    language: MessageLanguage,
}

impl SlovakCommaBeforeListEnding {
    pub fn in_language(language: MessageLanguage) -> Self {
        Self { language }
    }
}

impl Linter for SlovakCommaBeforeListEnding {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let mut lints = Vec::new();

        for (i, &c) in source.iter().enumerate() {
            if c != ',' {
                continue;
            }
            let mut j = i + 1;
            while source.get(j).is_some_and(|c| *c == ' ') {
                j += 1;
            }
            if j == i + 1 {
                continue;
            }
            let Some(ending) = LIST_ENDINGS.iter().find(|ending| {
                // `a podobne` only where it closes the list: `…, a podobne ako vlani` is a clause.
                starts_with(source, j, ending)
                    && (ending.ends_with('.')
                        || source
                            .get(j + ending.chars().count())
                            .is_none_or(|c| matches!(c, '.' | ',' | ';' | ')' | '\n')))
            }) else {
                continue;
            };
            let message = match self.language {
                MessageLanguage::Slovak => format!("Pred „{ending}“ sa čiarka nepíše."),
                MessageLanguage::English => format!("Slovak writes no comma before “{ending}”."),
            };
            lints.push(Lint {
                span: Span::new(i, i + 1),
                lint_kind: LintKind::Punctuation,
                message,
                suggestions: vec![Suggestion::Remove],
                priority: 31,
            });
        }

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá čiarku pred atď., a pod., a i. a pred spojením a podobne, ktoré uzatvárajú výpočet bez čiarky.",
            "Checks for a comma before atď., a pod., a i. and a podobne, which close a list without one",
        )
    }
}

pub struct SlovakNumeralEnding {
    language: MessageLanguage,
}

impl SlovakNumeralEnding {
    pub fn in_language(language: MessageLanguage) -> Self {
        Self { language }
    }
}

impl Linter for SlovakNumeralEnding {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let mut lints = Vec::new();
        let mut i = 0;

        while i < source.len() {
            // A run of digits that starts a word.
            if !source[i].is_ascii_digit() || (i > 0 && source[i - 1].is_alphanumeric()) {
                i += 1;
                continue;
            }
            let start = i;
            while source.get(i).is_some_and(|c| c.is_ascii_digit()) {
                i += 1;
            }
            let digits: String = source[start..i].iter().collect();
            if source.get(i) != Some(&'-') {
                continue;
            }
            let ending_start = i + 1;
            let mut end = ending_start;
            while source.get(end).is_some_and(|c| c.is_alphabetic()) {
                end += 1;
            }
            if end == ending_start || !ends_a_word(source, end) {
                continue;
            }
            let ending: String = source[ending_start..end].iter().collect();
            let replacement = if CARDINAL_ENDINGS.contains(&ending.as_str()) {
                digits.clone()
            } else if ORDINAL_ENDINGS.contains(&ending.as_str()) {
                format!("{digits}.")
            } else {
                continue;
            };
            let written: String = source[start..end].iter().collect();
            let message = match self.language {
                MessageLanguage::Slovak => format!(
                    "Číslica sa nepíše s koncovkou: „{replacement}“ alebo číslovka slovom namiesto „{written}“."
                ),
                MessageLanguage::English => format!(
                    "Slovak writes “{replacement}” or the numeral as a word, not “{written}”."
                ),
            };
            lints.push(Lint {
                span: Span::new(start, end),
                lint_kind: LintKind::Typo,
                message,
                suggestions: vec![Suggestion::ReplaceWith(replacement.chars().collect())],
                priority: 31,
            });
            i = end;
        }

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá číslovku s vypísanou koncovkou, napríklad 20-tich alebo 6-tej.",
            "Checks for a numeral written with a spelled-out ending, such as 20-tich or 6-tej",
        )
    }
}

#[cfg(test)]
mod tests {
    use harper_core::Document;
    use harper_core::linting::{Linter, Suggestion};

    use super::{SlovakCommaBeforeListEnding, SlovakNumeralEnding};
    use crate::messages::MessageLanguage;
    use crate::parsers::PlainSlovak;
    use crate::spell::slovak_dictionary;

    fn run(rule: &mut impl Linter, text: &str) -> Vec<(String, Option<String>)> {
        let dictionary = slovak_dictionary();
        let document = Document::new(text, &PlainSlovak, &*dictionary);
        rule.lint(&document)
            .into_iter()
            .map(|lint| {
                let flagged = document.get_span_content(&lint.span).iter().collect();
                let fix = match &lint.suggestions[0] {
                    Suggestion::ReplaceWith(chars) => Some(chars.iter().collect()),
                    _ => None,
                };
                (flagged, fix)
            })
            .collect()
    }

    fn list(text: &str) -> usize {
        run(
            &mut SlovakCommaBeforeListEnding::in_language(MessageLanguage::Slovak),
            text,
        )
        .len()
    }

    fn numeral(text: &str) -> Vec<(String, Option<String>)> {
        run(
            &mut SlovakNumeralEnding::in_language(MessageLanguage::Slovak),
            text,
        )
    }

    fn fix(written: &str, replacement: &str) -> Vec<(String, Option<String>)> {
        vec![(written.to_owned(), Some(replacement.to_owned()))]
    }

    #[test]
    fn a_comma_before_a_list_ending_is_flagged() {
        assert_eq!(list("Kúpil jablká, hrušky, atď."), 1);
        assert_eq!(list("Obytné, úžitkové budovy, a pod."), 1);
        assert_eq!(list("Flanger, refrén, a podobne."), 1);
        assert_eq!(list("Jablká, hrušky, a i. ovocie."), 1);
    }

    #[test]
    fn a_list_ending_without_a_comma_and_other_words_are_left_alone() {
        assert_eq!(list("Kúpil jablká, hrušky atď."), 0);
        assert_eq!(
            list("Stal sa šéfom, a pod jeho vedením stavbu dokončili."),
            0
        );
        assert_eq!(list("Prišli, a podobne ako vlani zostali."), 0);
        assert_eq!(list("Prišli, a podobnejšie to už nebude."), 0);
    }

    #[test]
    fn a_cardinal_ending_is_flagged() {
        assert_eq!(
            numeral("Bola nás partia 20-tich detí."),
            fix("20-tich", "20")
        );
        assert_eq!(
            numeral("Testy urobili 129-tim zamestnancom."),
            fix("129-tim", "129")
        );
        assert_eq!(numeral("Mali sme 5-ti stoly."), fix("5-ti", "5"));
    }

    #[test]
    fn an_ordinal_ending_is_flagged() {
        assert_eq!(numeral("Od 6-tej hodiny platí zákaz."), fix("6-tej", "6."));
        assert_eq!(
            numeral("Datuje sa do 30-ho až 40-ho roku."),
            vec![
                ("30-ho".to_owned(), Some("30.".to_owned())),
                ("40-ho".to_owned(), Some("40.".to_owned()))
            ]
        );
    }

    #[test]
    fn compounds_and_other_numbers_are_left_alone() {
        for text in [
            "Je to 10-ročný chlapec.",
            "Vyhrali 3-krát po sebe.",
            "Volajte 0905-123 456.",
            "Hralo sa 2-1 a potom 3-0.",
            "Model A4-ti nie je.",
            "Bolo to 20 rokov.",
        ] {
            assert_eq!(numeral(text), vec![], "{text}");
        }
    }
}
