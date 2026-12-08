//! A missing comma before a word that opens a subordinate clause: `Dúfam že príde` for
//! `Dúfam, že príde` (sk-spell/harper-sk#43) and `Ľudia ktorí odišli` for `Ľudia, ktorí odišli`
//! (sk-spell/harper-sk#44).
//!
//! Both rules need no grammatical case. They flag the clause word when the word right before it
//! carries no comma, except where Slovak writes none: after a preposition (the comma then goes
//! before the preposition: `s ktorým`), after a coordinating conjunction or a particle tied to
//! the clause word (`a že`, `len že`, `nielen že`, `a ktorý`), and in a few fixed phrases.

use harper_core::linting::{Lint, LintKind, Linter, Suggestion};
use harper_core::{Document, Span, Token, TokenKind, TokenStringExt};

use crate::messages::MessageLanguage;

/// Prepositions: a clause word after one of them belongs with it, and the comma, if any, goes
/// before the preposition.
const PREPOSITIONS: &[&str] = &[
    "s",
    "z",
    "k",
    "v",
    "so",
    "zo",
    "ku",
    "vo",
    "na",
    "do",
    "od",
    "po",
    "pri",
    "pre",
    "o",
    "u",
    "za",
    "pred",
    "nad",
    "pod",
    "medzi",
    "cez",
    "bez",
    "proti",
    "voči",
    "okrem",
    "podľa",
    "popri",
    "spod",
    "vďaka",
    "kvôli",
    "počas",
    "namiesto",
    "pomocou",
    "prostredníctvom",
    "ohľadom",
    "oproti",
    "naproti",
    "pozdĺž",
    "vrátane",
    "mimo",
    "koncom",
    "začiatkom",
    "vzhľadom",
];

/// Coordinating conjunctions and particles that join a clause word without a comma of their own.
const CONJUNCTIONS: &[&str] = &[
    "a",
    "i",
    "ani",
    "alebo",
    "či",
    "aj",
    "ba",
    "ale",
    "no",
    "lebo",
    "že",
    "než",
    "ako",
    "až",
    "len",
    "iba",
    "teda",
    "tak",
    "respektíve",
    "resp",
    "prípadne",
    "najmä",
    "hlavne",
    "práve",
    "predovšetkým",
    "dokonca",
    "napr",
];

/// Words that, in speech-like text, stand right before `že` as one unit.
const BEFORE_ZE: &[&str] = &[
    "nielen",
    "nie",
    "samozrejme",
    "pravda",
    "pravdaže",
    "asi",
    "možno",
    "hádam",
    "vraj",
    "ibaže",
    "to",
];

/// Words after `že` that make a fixed phrase: `že až`.
const AFTER_ZE: &[&str] = &["až", "áno", "nie"];

/// The forms of `ktorý` the rule checks. The others (`ktorého`, `ktorej`, `ktorých`…) follow a
/// noun inside the clause too often (`súčasťou ktorej`) to be checked without grammatical case.
const KTORY: &[&str] = &["ktorý", "ktorá", "ktoré", "ktorí", "ktorú"];

/// Words that make a fixed phrase with `ktorý`: `ten ktorý`, `v tej ktorej krajine`, `čo ktorý`.
const BEFORE_KTORY: &[&str] = &[
    "ten", "tá", "to", "tej", "toho", "tom", "tú", "tí", "tie", "tých", "čo",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClauseWord {
    Ze,
    Ktory,
}

pub struct SlovakMissingComma {
    clause_word: ClauseWord,
    language: MessageLanguage,
}

impl SlovakMissingComma {
    /// The comma before `že`.
    pub fn before_ze(language: MessageLanguage) -> Self {
        Self {
            clause_word: ClauseWord::Ze,
            language,
        }
    }

    /// The comma before `ktorý`, `ktorá`, `ktoré`, `ktorí` and `ktorú`.
    pub fn before_ktory(language: MessageLanguage) -> Self {
        Self {
            clause_word: ClauseWord::Ktory,
            language,
        }
    }

    fn is_clause_word(&self, word: &str) -> bool {
        match self.clause_word {
            ClauseWord::Ze => word == "že",
            ClauseWord::Ktory => KTORY.contains(&word),
        }
    }

    fn message(&self, word: &str) -> String {
        match self.language {
            MessageLanguage::Slovak => format!("Pred „{word}“ chýba čiarka."),
            MessageLanguage::English => format!("A comma is missing before “{word}”."),
        }
    }
}

fn text(document: &Document, span: &Span<char>) -> String {
    document.get_span_content(span).iter().collect()
}

fn lower(document: &Document, span: &Span<char>) -> String {
    text(document, span).to_lowercase()
}

impl Linter for SlovakMissingComma {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let mut lints = Vec::new();

        for paragraph in document.iter_paragraphs() {
            for sentence in paragraph.iter_sentences() {
                // Everything but white space, so that `[i - 1]` is the token right before.
                let tokens: Vec<&Token> = sentence
                    .iter()
                    .filter(|t| !matches!(t.kind, TokenKind::Space(_) | TokenKind::Newline(_)))
                    .collect();

                for i in 1..tokens.len() {
                    let token = tokens[i];
                    if !matches!(token.kind, TokenKind::Word(_)) {
                        continue;
                    }
                    let word = text(document, &token.span);
                    if !self.is_clause_word(&word) {
                        continue;
                    }

                    let before = tokens[i - 1];
                    if !matches!(before.kind, TokenKind::Word(_)) {
                        continue;
                    }
                    let previous = lower(document, &before.span);
                    if PREPOSITIONS.contains(&previous.as_str())
                        || CONJUNCTIONS.contains(&previous.as_str())
                    {
                        continue;
                    }

                    match self.clause_word {
                        ClauseWord::Ze => {
                            if BEFORE_ZE.contains(&previous.as_str()) {
                                continue;
                            }
                            if tokens.get(i + 1).is_some_and(|next| {
                                AFTER_ZE.contains(&lower(document, &next.span).as_str())
                            }) {
                                continue;
                            }
                        }
                        ClauseWord::Ktory => {
                            if BEFORE_KTORY.contains(&previous.as_str()) {
                                continue;
                            }
                            // `na základe ktorého`: the comma goes before the preposition.
                            if i >= 2
                                && PREPOSITIONS
                                    .contains(&lower(document, &tokens[i - 2].span).as_str())
                            {
                                continue;
                            }
                        }
                    }

                    lints.push(Lint {
                        span: before.span,
                        lint_kind: LintKind::Punctuation,
                        message: self.message(&word),
                        suggestions: vec![Suggestion::InsertAfter(vec![','])],
                        priority: 31,
                    });
                }
            }
        }

        lints
    }

    fn description(&self) -> &str {
        match self.clause_word {
            ClauseWord::Ze => "Checks for a missing comma before the conjunction že",
            ClauseWord::Ktory => "Checks for a missing comma before the relative pronoun ktorý",
        }
    }
}

#[cfg(test)]
mod tests {
    use harper_core::Document;
    use harper_core::linting::{Linter, Suggestion};

    use super::SlovakMissingComma;
    use crate::messages::MessageLanguage;
    use crate::parsers::PlainSlovak;
    use crate::spell::slovak_dictionary;

    /// The words after which each rule asks for a comma in `text`.
    fn flagged(rule: &mut SlovakMissingComma, text: &str) -> Vec<String> {
        let dictionary = slovak_dictionary();
        let document = Document::new(text, &PlainSlovak, &*dictionary);
        rule.lint(&document)
            .into_iter()
            .map(|lint| {
                assert_eq!(lint.suggestions, vec![Suggestion::InsertAfter(vec![','])]);
                document.get_span_content(&lint.span).iter().collect()
            })
            .collect()
    }

    fn ze(text: &str) -> Vec<String> {
        flagged(
            &mut SlovakMissingComma::before_ze(MessageLanguage::Slovak),
            text,
        )
    }

    fn ktory(text: &str) -> Vec<String> {
        flagged(
            &mut SlovakMissingComma::before_ktory(MessageLanguage::Slovak),
            text,
        )
    }

    #[test]
    fn a_missing_comma_before_ze_is_flagged() {
        assert_eq!(ze("Dúfam že príde."), vec!["Dúfam"]);
        assert_eq!(ze("Prokurátor tvrdí že to tak nebolo."), vec!["tvrdí"]);
        assert_eq!(ze("Napriek tomu že pršalo, išli von."), vec!["tomu"]);
        assert_eq!(ze("Je to tým že nespí."), vec!["tým"]);
    }

    #[test]
    fn a_comma_before_ze_is_accepted() {
        assert_eq!(ze("Dúfam, že príde."), Vec::<String>::new());
        assert_eq!(
            ze("Napriek tomu, že pršalo, išli von."),
            Vec::<String>::new()
        );
    }

    #[test]
    fn ze_after_a_conjunction_or_a_tied_particle_is_left_alone() {
        for text in [
            "Povedal, že príde a že zostane.",
            "Nevedel, či že áno.",
            "Nielen že prišiel, ale aj pomohol.",
            "Samozrejme že prídem.",
            "Len že to nevedel.",
            "Škrípe to že až.",
            "Že príde, vedel každý.",
            "Takže prídem.",
        ] {
            assert_eq!(ze(text), Vec::<String>::new(), "{text}");
        }
    }

    #[test]
    fn a_missing_comma_before_ktory_is_flagged() {
        assert_eq!(ktory("Ľudia ktorí odišli, sa nevrátili."), vec!["Ľudia"]);
        assert_eq!(ktory("To je liek ktorý pomáha."), vec!["liek"]);
        assert_eq!(ktory("Vidím ženu ktorú poznám."), vec!["ženu"]);
        assert_eq!(ktory("Rád by som vedel ktorý farár to bol."), vec!["vedel"]);
    }

    #[test]
    fn a_comma_before_ktory_is_accepted() {
        assert_eq!(
            ktory("Ľudia, ktorí odišli, sa nevrátili."),
            Vec::<String>::new()
        );
        assert_eq!(ktory("Je to dom, v ktorom bývam."), Vec::<String>::new());
    }

    #[test]
    fn ktory_after_a_preposition_or_in_a_fixed_phrase_is_left_alone() {
        for text in [
            "Je to dom v ktorom bývam.",
            "Bola to dohoda na základe ktorého podpísali zmluvu.",
            "Vznikla iniciatíva v rámci ktorej pomáhajú.",
            "Bol to ten ktorý prišiel.",
            "Záleží na situácii v tej ktorej krajine.",
            "Vie, čo ktorý človek vykoná.",
            "Prišiel brat a ktorý ďalší?",
            "Ktorý je tvoj?",
        ] {
            assert_eq!(ktory(text), Vec::<String>::new(), "{text}");
        }
    }

    /// A known false alarm: here `ktoré` asks "which situations" and opens no clause. Telling
    /// the two apart needs the part of speech of `situácie`, which the dictionary gives only for
    /// base forms (sk-spell/harper-sk#31). Seen once in 300,000 sentences.
    #[test]
    fn an_interrogative_ktore_is_still_flagged() {
        assert_eq!(ktory("Ako riešia ktoré situácie, nevedno."), vec!["riešia"]);
    }

    #[test]
    fn the_other_forms_of_ktory_are_not_checked() {
        assert_eq!(
            ktory("Vyšla kniha súčasťou ktorej je mapa."),
            Vec::<String>::new()
        );
    }

    #[test]
    fn the_message_names_the_clause_word() {
        let dictionary = slovak_dictionary();
        let document = Document::new("Dúfam že príde.", &PlainSlovak, &*dictionary);
        for (language, expected) in [
            (MessageLanguage::Slovak, "Pred „že“ chýba čiarka."),
            (MessageLanguage::English, "A comma is missing before “že”."),
        ] {
            let mut rule = SlovakMissingComma::before_ze(language);
            let messages: Vec<String> = rule
                .lint(&document)
                .into_iter()
                .map(|l| l.message)
                .collect();
            assert_eq!(messages, vec![expected.to_owned()]);
        }
    }
}
