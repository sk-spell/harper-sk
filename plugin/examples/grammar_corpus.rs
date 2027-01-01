//! Runs the grammar rules over a corpus of one sentence per line (Leipzig format: `id<TAB>text`)
//! and prints every lint as `rule<TAB>flagged<TAB>sentence`, to measure false alarms.
//! `cargo run --example grammar_corpus -- <file>...`
use harper_core::Document;
use harper_core::linting::Linter;
use harper_sk::linting::missing_comma::SlovakMissingComma;
use harper_sk::linting::preposition_case::SlovakPrepositionCase;
use harper_sk::linting::relative_clause::SlovakCommaAfterRelativeClause;
use harper_sk::linting::typography::{
    SlovakDash, SlovakDateSpace, SlovakDecimalComma, SlovakGreetingComma, SlovakNumberUnit,
    SlovakOrdinalSpace, SlovakQuotationMarks, SlovakSentenceStart, SlovakSpacing,
    SlovakStraightQuotes, SlovakThousandsSpace, SlovakTimePoint, SlovakVocativeComma,
};
use harper_sk::linting::vocalization::SlovakVocalization;
use harper_sk::linting::written_forms::{SlovakCommaBeforeListEnding, SlovakNumeralEnding};
use harper_sk::messages::MessageLanguage;
use harper_sk::parsers::PlainSlovak;
use harper_sk::spell::slovak_dictionary;
use std::io::{BufRead, BufReader, Write};

fn main() {
    let dictionary = slovak_dictionary();
    let l = MessageLanguage::Slovak;
    let mut rules: Vec<(&str, Box<dyn Linter>)> = vec![
        (
            "vocalization",
            Box::new(SlovakVocalization::in_language(dictionary.clone(), l)),
        ),
        (
            "ze",
            Box::new(SlovakMissingComma::before_ze(dictionary.clone(), l)),
        ),
        (
            "ktory",
            Box::new(SlovakMissingComma::before_ktory(dictionary.clone(), l)),
        ),
        (
            "prep_ktory",
            Box::new(SlovakMissingComma::before_preposition_ktory(
                dictionary.clone(),
                l,
            )),
        ),
        (
            "subordinator",
            Box::new(SlovakMissingComma::before_subordinator(
                dictionary.clone(),
                l,
            )),
        ),
        (
            "list_ending",
            Box::new(SlovakCommaBeforeListEnding::in_language(l)),
        ),
        ("numeral", Box::new(SlovakNumeralEnding::in_language(l))),
        ("spacing", Box::new(SlovakSpacing::in_language(l))),
        (
            "sentence_start",
            Box::new(SlovakSentenceStart::in_language(dictionary.clone(), l)),
        ),
        (
            "quotation_marks",
            Box::new(SlovakQuotationMarks::in_language(dictionary.clone(), l)),
        ),
        (
            "straight_quotes",
            Box::new(SlovakStraightQuotes::in_language(l)),
        ),
        (
            "number_unit",
            Box::new(SlovakNumberUnit::in_language(dictionary.clone(), l)),
        ),
        (
            "decimal_comma",
            Box::new(SlovakDecimalComma::in_language(dictionary.clone(), l)),
        ),
        (
            "thousands_space",
            Box::new(SlovakThousandsSpace::in_language(dictionary.clone(), l)),
        ),
        (
            "ordinal_space",
            Box::new(SlovakOrdinalSpace::in_language(dictionary.clone(), l)),
        ),
        (
            "date_space",
            Box::new(SlovakDateSpace::in_language(dictionary.clone(), l)),
        ),
        (
            "time_point",
            Box::new(SlovakTimePoint::in_language(dictionary.clone(), l)),
        ),
        ("greeting", Box::new(SlovakGreetingComma::in_language(l))),
        (
            "vocative",
            Box::new(SlovakVocativeComma::in_language(dictionary.clone(), l)),
        ),
        (
            "dash",
            Box::new(SlovakDash::in_language(dictionary.clone(), l)),
        ),
        (
            "relative_end",
            Box::new(SlovakCommaAfterRelativeClause::in_language(
                dictionary.clone(),
                l,
            )),
        ),
        (
            "preposition_case",
            Box::new(SlovakPrepositionCase::in_language(dictionary.clone(), l)),
        ),
    ];
    let out = std::io::stdout();
    let mut out = out.lock();
    for path in std::env::args().skip(1) {
        let file = BufReader::new(std::fs::File::open(&path).unwrap());
        for line in file.lines() {
            let line = line.unwrap();
            let text = line.split_once('\t').map_or(line.as_str(), |(_, t)| t);
            // A whole letter on one line: `\n` stands for a line break.
            let document = Document::new(&text.replace("\\n", "\n"), &PlainSlovak, &*dictionary);
            for (name, rule) in rules.iter_mut() {
                for lint in rule.lint(&document) {
                    let flagged: String = document.get_span_content(&lint.span).iter().collect();
                    writeln!(out, "{name}\t{flagged}\t{text}").unwrap();
                }
            }
        }
    }
}
