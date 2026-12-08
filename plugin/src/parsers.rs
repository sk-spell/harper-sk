//! Slovak text parsers.

use std::sync::LazyLock;

use harper_core::lexing::{FoundToken, lex_english_token, lex_with, lex_word};
use harper_core::parsers::{Parser, condense_abbreviations, condense_ordinals};
use harper_core::{Punctuation, Span, Token, TokenKind};

/// A parser that lexes as many tokens as possible, until the end of input.
///
/// Slovak words, numbers, URLs and e-mail addresses split the same way as English ones, so the
/// English lexer is reused, with one exception (see [`lex_slovak_token`]).
#[derive(Clone, Copy)]
pub struct PlainSlovak;

impl Parser for PlainSlovak {
    fn parse(&self, source: &[char]) -> Vec<Token> {
        let mut tokens = lex_with(source, lex_slovak_token);
        condense_abbreviations(&mut tokens, source, &ABBREVIATION_FORMS);
        split_abbreviations_ending_a_sentence(&mut tokens, source);
        condense_ordinals(&mut tokens, source, ordinal_follows);
        tokens
    }

    /// Not English, so [`Document`](harper_core::Document) skips the Brill tagger and the
    /// neural chunker, which are English-only models.
    fn is_english(&self) -> bool {
        false
    }
}

/// Slovak abbreviations written with a full stop, as they are written inside a sentence.
///
/// hunspell-sk lists them without the stop ("napr", "tzv"), so the dictionary knows the letters;
/// this list says that the stop after them belongs to the word and does not end the sentence.
/// Each is also matched with a capital first letter, for the start of a sentence ("Napr.").
const ABBREVIATIONS: &[&str] = &[
    // Common in running text.
    "napr.",
    "tzv.",
    "resp.",
    "príp.",
    "pozn.",
    "porov.",
    "t. j.",
    "t. z.",
    "t. č.",
    "t. r.",
    "m. r.",
    "b. r.",
    "atď.",
    "a pod.",
    "a i.",
    "a p.",
    "hl.",
    "sv.",
    "st.",
    "stor.",
    "pred n. l.",
    "n. l.",
    "p. n. l.",
    "zv.",
    // References: numbers, pages, paragraphs, laws.
    "č.",
    "č. p.",
    "s.",
    "str.",
    "r.",
    "roč.",
    "ods.",
    "písm.",
    "čl.",
    "zák.",
    "Zb.",
    "Z. z.",
    "obr.",
    "tab.",
    "kap.",
    "príl.",
    "vyd.",
    "ul.",
    "nám.",
    "tel.",
    "p.",
    // Units and amounts written with a stop.
    "hod.",
    "min.",
    "tis.",
    "mil.",
    "mld.",
    // Legal forms.
    "a. s.",
    "s. r. o.",
    "spol. s r. o.",
    "k. s.",
    "v. o. s.",
    "n. o.",
    "o. z.",
    "š. p.",
    // Titles and ranks.
    "Bc.",
    "Mgr.",
    "Ing.",
    "MUDr.",
    "MVDr.",
    "JUDr.",
    "PhDr.",
    "RNDr.",
    "PaedDr.",
    "ThDr.",
    "PharmDr.",
    "Dr.",
    "PhD.",
    "CSc.",
    "DrSc.",
    "doc.",
    "prof.",
    "arch.",
    "akad.",
    "mjr.",
    "pplk.",
    "plk.",
    "por.",
    "npor.",
    "kpt.",
    "gen.",
];

/// The abbreviations that often close a sentence as well ("jablká, hrušky atď."): before the end
/// of the text, a line break or a word with a capital letter, their full stop also ends the
/// sentence. The others are usually followed by a name ("napr. Bratislava"), so they never do.
pub(crate) const MAY_END_A_SENTENCE: &[&str] = &[
    "atď.",
    "a pod.",
    "a i.",
    "a p.",
    "a. s.",
    "s. r. o.",
    "spol. s r. o.",
    "k. s.",
    "v. o. s.",
    "n. o.",
    "o. z.",
    "š. p.",
    "PhD.",
    "CSc.",
    "DrSc.",
    "hod.",
    "min.",
    "tis.",
    "mil.",
    "mld.",
    "stor.",
    "n. l.",
    "pred n. l.",
    "p. n. l.",
    "t. r.",
    "m. r.",
    "b. r.",
];

/// [`ABBREVIATIONS`] and their forms with a capital first letter.
static ABBREVIATION_FORMS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let capitalized = ABBREVIATIONS.iter().filter_map(|a| {
        let mut chars = a.chars();
        let first = chars.next()?;
        if first.is_uppercase() {
            return None;
        }
        let form: String = first.to_uppercase().chain(chars).collect();
        Some(&*Box::leak(form.into_boxed_str()))
    });
    ABBREVIATIONS.iter().copied().chain(capitalized).collect()
});

/// Is `word` one of the abbreviations [`PlainSlovak`] joins into one word with its full stop?
/// The spell check uses this to accept them, since the dictionary has them without the stop.
pub fn is_abbreviation(word: &[char]) -> bool {
    word.last() == Some(&'.')
        && ABBREVIATION_FORMS
            .iter()
            .any(|a| a.chars().eq(word.iter().copied()))
}

/// Give a sentence-closing abbreviation its full stop back as a sentence end when what follows
/// starts a new sentence (see [`MAY_END_A_SENTENCE`]).
fn split_abbreviations_ending_a_sentence(tokens: &mut Vec<Token>, source: &[char]) {
    let mut i = 0;
    while i < tokens.len() {
        let token = &tokens[i];
        let text = token.get_ch(source);
        let may_end = token.kind.is_word()
            && text.last() == Some(&'.')
            && MAY_END_A_SENTENCE.iter().any(|a| {
                let mut a = a.chars();
                // Matched with either case of the first letter, like ABBREVIATION_FORMS.
                match (a.next(), text.first()) {
                    (Some(x), Some(y)) => {
                        x.to_lowercase().eq(y.to_lowercase()) && a.eq(text[1..].iter().copied())
                    }
                    _ => false,
                }
            });
        if may_end && starts_a_sentence(&tokens[i + 1..], source) {
            let end = token.span.end;
            tokens[i].span = Span::new(token.span.start, end - 1);
            tokens.insert(
                i + 1,
                Token {
                    span: Span::new(end - 1, end),
                    kind: TokenKind::Punctuation(Punctuation::Period),
                },
            );
            i += 1;
        }
        i += 1;
    }
}

/// Do `rest`, the tokens after a full stop, begin a new sentence: nothing more, a line break, or
/// a word or number after spaces that starts with a capital letter?
fn starts_a_sentence(rest: &[Token], source: &[char]) -> bool {
    let mut rest = rest.iter().skip_while(|t| t.kind.is_space());
    match rest.next() {
        None => true,
        Some(t) if t.kind.is_newline() || t.kind.is_paragraph_break() => true,
        Some(t) if t.kind.is_word() => t.get_ch(source).first().is_some_and(|c| c.is_uppercase()),
        _ => false,
    }
}

/// After a number with a full stop, does `next` show the number is an ordinal ("8. novembra",
/// "8. 11. 2026", "5. miesto")? A word with a capital letter starts a new sentence instead
/// ("Prišlo ich 8. Potom …").
fn ordinal_follows(next: &[char]) -> bool {
    next.first()
        .is_some_and(|c| c.is_lowercase() || c.is_ascii_digit())
}

/// The English lexer, except that a word never ends in the middle of letters.
///
/// The English lexer reads two ASCII characters ending in `s` followed by anything but an ASCII
/// letter or digit as a word of its own (for "1s" and "Bs", Automattic/harper#774). Slovak "usídli"
/// then becomes "us" and "ídli", and the second half is flagged as a misspelling.
pub fn lex_slovak_token(source: &[char]) -> FoundToken {
    let found = lex_english_token(source);
    let cut_inside_a_word = matches!(found.token, TokenKind::Word(_))
        && source
            .get(found.next_index)
            .is_some_and(|c| c.is_alphabetic());
    if cut_inside_a_word {
        lex_word(source).unwrap_or(found)
    } else {
        found
    }
}

#[cfg(test)]
mod tests {
    use harper_core::parsers::Parser;
    use harper_core::spell::MergedDictionary;
    use harper_core::{Document, TokenStringExt};

    use super::PlainSlovak;

    fn words(text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        PlainSlovak
            .parse(&chars)
            .into_iter()
            .filter(|t| t.kind.is_word())
            .map(|t| chars[t.span.start..t.span.end].iter().collect())
            .collect()
    }

    #[test]
    fn a_word_with_s_and_a_diacritic_stays_whole() {
        assert_eq!(
            words("usídli usúdil osírotieť isú"),
            ["usídli", "usúdil", "osírotieť", "isú"]
        );
    }

    /// The text of each sentence, as `Document` splits it.
    fn sentences(text: &str) -> Vec<String> {
        let document = Document::new_from_chars(
            text.chars().collect::<Vec<_>>().into(),
            &PlainSlovak,
            &MergedDictionary::new(),
        );
        document
            .iter_sentences()
            .map(|s| {
                let start = s.first().unwrap().span.start;
                let end = s.last().unwrap().span.end;
                document.get_source()[start..end]
                    .iter()
                    .collect::<String>()
                    .trim()
                    .to_string()
            })
            .filter(|s| !s.is_empty())
            .collect()
    }

    #[test]
    fn an_abbreviation_does_not_end_the_sentence() {
        assert_eq!(sentences("Napr. dom je tu."), ["Napr. dom je tu."]);
        assert_eq!(sentences("Je to t. j. dom."), ["Je to t. j. dom."]);
        assert_eq!(
            sentences("Kúpil napr. jablká, tzv. zimné, resp. iné."),
            ["Kúpil napr. jablká, tzv. zimné, resp. iné."]
        );
        assert_eq!(
            sentences("Prišiel Ing. Novák, PhD. z OFZ, a. s. v Istebnom."),
            ["Prišiel Ing. Novák, PhD. z OFZ, a. s. v Istebnom."]
        );
    }

    #[test]
    fn an_abbreviation_is_one_word() {
        assert_eq!(
            words("napr. dom, t. j. to, s. r. o. a pod. veci"),
            ["napr.", "dom", "t. j.", "to", "s. r. o.", "a pod.", "veci"]
        );
    }

    #[test]
    fn a_closing_abbreviation_still_ends_the_sentence() {
        assert_eq!(
            sentences("Mám jablká, hrušky atď. Potom prídem."),
            ["Mám jablká, hrušky atď.", "Potom prídem."]
        );
        assert_eq!(sentences("Firma Alfa, s. r. o."), ["Firma Alfa, s. r. o."]);
        assert_eq!(words("hrušky atď. Potom"), ["hrušky", "atď", "Potom"]);
    }

    #[test]
    fn an_abbreviation_needs_a_word_start() {
        // "Wortz." is not "z." after a word, and "napr" without the stop stays a plain word.
        assert_eq!(words("domč. napr dom"), ["domč", "napr", "dom"]);
    }

    #[test]
    fn an_ordinal_does_not_end_the_sentence() {
        assert_eq!(
            sentences("Prišiel 8. 11. 2026 na 5. miesto."),
            ["Prišiel 8. 11. 2026 na 5. miesto."]
        );
        assert_eq!(sentences("Bolo to 8. novembra."), ["Bolo to 8. novembra."]);
    }

    #[test]
    fn a_number_before_a_capital_ends_the_sentence() {
        assert_eq!(
            sentences("Prišlo ich 8. Potom odišli."),
            ["Prišlo ich 8.", "Potom odišli."]
        );
        assert_eq!(sentences("Bolo ich 8."), ["Bolo ich 8."]);
    }

    #[test]
    fn plural_digits_still_lex_as_before() {
        assert_eq!(words("1s and Bs, as is"), ["1s", "and", "Bs", "as", "is"]);
    }
}
