//! Spacing, capitals, quotation marks, numbers with units and the comma after a greeting: the
//! rules that look at how a text is written rather than at its grammar.
//!
//! - `SlovakSpacing`: two spaces between words, a space before `,` `.` `;` `!` `?`, and no space
//!   after a comma between two words (`slovo,slovo`). A space before `:` is left alone, because
//!   bibliographic references write `Bratislava : Tatran` (sk-spell/harper-sk#53). One of the two
//!   spaces may be a no-break space, which rich text editors write (sk-spell/harper-sk#59).
//! - `SlovakSentenceStart`: a sentence that starts with a small letter. On by default since
//!   about nine findings in ten are right, in news as in letters (sk-spell/harper-sk#82, #84);
//!   abbreviations that are also words (`tzn`, `zdrav`, `orig`) and a `!` in a name
//!   (`Joomla!`) are left alone (sk-spell/harper-sk#54). A letter goes on with a small letter
//!   after the greeting and its comma, and with a capital one after an exclamation mark
//!   (Pravidlá slovenského pravopisu, VIII.2.2 item 1b note 1, VI.2 item 1b). A host that sends
//!   each paragraph on its own hides the greeting, so the first word of a longer text of one
//!   paragraph is left alone.
//! - `SlovakStraightQuotes`: straight quotation marks `"…"` for Slovak `„…“`. Off by default,
//!   because code and technical text use them on purpose (sk-spell/harper-sk#55).
//! - `SlovakQuotationMarks`: a pair of quotation marks that is not Slovak: `“áno”`, `„áno”`,
//!   `„áno"`, `"áno“` → `„áno“` (Pravidlá slovenského pravopisu, VIII.2.7;
//!   sk-spell/harper-sk#145). Only a whole pair inside one paragraph; two straight marks are left
//!   to `SlovakStraightQuotes`.
//! - `SlovakNumberUnit`: a number written together with `%`, `°C`, a unit, a currency or after
//!   `§`: `11%` → `11 %`, `12°C` → `12 °C`, `500MHz` → `500 MHz`, `100€` → `100 €`, `§12` →
//!   `§ 12` (sk-spell/harper-sk#56, #145). The space belongs there also when the number and the sign stand for
//!   an adjective (`5 % roztok`) and before a suffix (`20%-ný` → `20 %-ný`): STN 01 6910 as the
//!   language advice of the Ľ. Štúr Institute of Linguistics (JÚĽŠ SAV) explains it. Other units
//!   with a suffix (`5km-ový`) are left alone. A unit symbol takes no full stop inside a
//!   sentence: `15 kg. jabĺk` → `15 kg jabĺk`, `113 m. n. m.` → `113 m n. m.` (Pravidlá
//!   slovenského pravopisu, VIII.2.1, full stop not written, item 6a). Only when a small letter
//!   follows; before a capital the full stop ends the sentence.
//! - `SlovakDecimalComma`: a decimal point before `%`, a unit or a currency: `3.5 km` →
//!   `3,5 km` (Pravidlá slovenského pravopisu, VIII.2.4.4 item 2; sk-spell/harper-sk#145). Only
//!   with one or two decimals, because three digits are mostly thousands (`300.000 eur`), and not
//!   before hours, where the full stop belongs to the time (`19.00 hod.`).
//! - `SlovakThousandsSpace`: thousands separated by a point: `300.000 eur` → `300 000 eur`,
//!   `1.977,80 €` → `1 977,80 €` (Pravidlá slovenského pravopisu, IV, note on numerals;
//!   sk-spell/harper-sk#156). Only where the number is a quantity, because `372.007` can also be
//!   a type of a locomotive and `23.100.123` a version: before money, a word in the plural
//!   (`82.919 prípadov`) or a unit after a round number, and with decimals after a comma.
//! - `SlovakOrdinalSpace`: no space after a numeral with a full stop: `6.storočie` →
//!   `6. storočie`, `27.septembra` → `27. septembra` (sk-spell/harper-sk#145). Only before a
//!   Slovak word of three letters or more, so that addresses, file names and classes (`8.A`) are
//!   left alone.
//! - `SlovakDateSpace`: a date with a year and no space after the day or the month: `1.5.2026` →
//!   `1. 5. 2026`, `01.05.2026` → `01. 05. 2026` (sk-spell/harper-sk#145). Off by default: STN 01
//!   6910, as the language advice of JÚĽŠ SAV explains it, wants the spaces in a sentence and lets
//!   forms and tables leave them out. A date without a year (`1.5.`) is left alone, because it can
//!   be the number of a chapter.
//! - `SlovakTimePoint`: a colon in the time of day in a sentence: `o 15:30 hod.` → `o 15.30 hod.`
//!   (PSP 2000, VIII.2.1, sk-spell/harper-sk#162). Off by default, because the colon is common. A
//!   time on its own (`07:45 h` in a table) keeps the colon, as STN 01 6910 has it.
//! - `SlovakGreetingComma`: a greeting followed by a name without a comma: `Ahoj Peter` →
//!   `Ahoj, Peter` (sk-spell/harper-sk#57).
//! - `SlovakVocativeComma`: no comma after a name that addresses someone, when the sentence goes
//!   on with a verb in the second person: `Ahoj, Peter ako sa máš?` → `Ahoj, Peter, ako sa máš?`,
//!   also after a comma inside the sentence: `Už je neskoro, Peter poď domov`, and right after a
//!   greeting and its comma with a verb in any person: `Dobrý deň, pán Novák posielam zmluvu`
//!   (uses the morphology of sk-spell/harper-sk#31).
//! - `SlovakDash`: a hyphen with a space on both sides, where Slovak writes a dash:
//!   `Praha - Brno` → `Praha – Brno` (Pravidlá slovenského pravopisu, VIII.1 item 2 note,
//!   VIII.2.8 item 16 and note 2). A hyphen without spaces (`Poprad-Tatry`, `10-15`) is
//!   left alone: it is right in compound names and cannot be told apart from a range without
//!   meaning. A range of years can: `1980-1990` → `1980 – 1990` (item 16a, sk-spell/harper-sk#145).
//!   Between two numbers (`10 - 4`) it suggests both the dash of a range and the minus sign.

use harper_core::linting::{Lint, LintKind, Linter, Suggestion};
use harper_core::spell::Dictionary;
use harper_core::{Document, Punctuation, Span, Token, TokenKind, TokenStringExt};

use crate::linting::written_forms::{CARDINAL_ENDINGS, ORDINAL_ENDINGS};
use crate::messages::MessageLanguage;
use crate::morphology::{GENITIVE, NOMINATIVE, PLURAL, SINGULAR};

fn lint(span: Span<char>, kind: LintKind, message: String, fix: Suggestion) -> Lint {
    Lint {
        span,
        lint_kind: kind,
        message,
        suggestions: vec![fix],
        priority: 31,
    }
}

/// A space the rules treat like a regular one: the no-break space (U+00A0), which rich text
/// editors such as Thunderbird's write for the second of two spaces.
fn is_space(c: char) -> bool {
    c == ' ' || c == '\u{a0}'
}

/// A token that is only white space. The lexer does not count a no-break space as white space,
/// so a sentence after `.\u{a0} ` would otherwise start with it (sk-spell/harper-sk#59).
fn is_blank(document: &Document, token: &Token) -> bool {
    token.kind.is_whitespace()
        || document
            .get_span_content(&token.span)
            .iter()
            .all(|c| c.is_whitespace())
}

fn replace(text: &str) -> Suggestion {
    Suggestion::ReplaceWith(text.chars().collect())
}

pub struct SlovakSpacing {
    language: MessageLanguage,
}

impl SlovakSpacing {
    pub fn in_language(language: MessageLanguage) -> Self {
        Self { language }
    }
}

impl Linter for SlovakSpacing {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let l = self.language;
        let mut lints = Vec::new();
        let mut i = 0;

        while i < source.len() {
            let c = source[i];
            // Two or more spaces between two non-space characters on one line; one of them may
            // be a no-break space (sk-spell/harper-sk#59).
            if is_space(c) && i > 0 && !source[i - 1].is_whitespace() {
                let mut end = i;
                while source.get(end).is_some_and(|&c| is_space(c)) {
                    end += 1;
                }
                if end - i >= 2 && source.get(end).is_some_and(|c| !c.is_whitespace()) {
                    lints.push(lint(
                        Span::new(i, end),
                        LintKind::Formatting,
                        l.pick(
                            "Medzi slovami má byť jedna medzera.",
                            "Use one space between words.",
                        )
                        .to_owned(),
                        replace(" "),
                    ));
                    i = end;
                    continue;
                }
                // A space before punctuation that sits on the word before it.
                if end - i == 1
                    && c == ' '
                    && let Some(&mark) = source.get(end)
                    && matches!(mark, ',' | ';' | '!' | '?' | '.')
                    && source[i - 1].is_alphabetic()
                    // `.5`, `:)`, `...` and `.NET` are something else.
                    && source.get(end + 1).is_none_or(|n| {
                        n.is_whitespace() || (mark != '.' && n.is_alphabetic())
                    })
                {
                    lints.push(lint(
                        Span::new(i, end),
                        LintKind::Formatting,
                        match l {
                            MessageLanguage::Slovak => format!("Pred „{mark}“ sa medzera nepíše."),
                            MessageLanguage::English => format!("No space before “{mark}”."),
                        },
                        Suggestion::Remove,
                    ));
                }
            }
            // `slovo,slovo`: a comma between two words with no space after it.
            if c == ','
                && i > 0
                && source[i - 1].is_alphabetic()
                && source.get(i + 1).is_some_and(|n| n.is_alphabetic())
            {
                lints.push(lint(
                    Span::new(i, i + 1),
                    LintKind::Formatting,
                    l.pick(
                        "Za čiarkou sa píše medzera.",
                        "Put a space after the comma.",
                    )
                    .to_owned(),
                    replace(", "),
                ));
            }
            i += 1;
        }

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá dve medzery medzi slovami, medzeru pred interpunkciou a chýbajúcu medzeru za čiarkou.",
            "Checks for two spaces between words, a space before punctuation and a missing space after a comma",
        )
    }
}

/// Abbreviations that are also Slovak words, so the dictionary does not give them away: `lat.`
/// (Latin), `spol.`, `sv.`, `min.`.
const ABBREVIATIONS: &[&str] = &[
    "lat", "angl", "nem", "franc", "gr", "spol", "sv", "min", "hod", "sek", "mil", "mld", "tis",
    "str", "ods", "písm", "odd", "kap", "obr", "tab", "roč", "stor", "pozn", "porov", "ul", "nám",
    "tel", "resp", "napr", "tzv", "atď", "pod", "príp", "zák", "čl", "ev", "bl", "doc", "prof",
    "slov", "ruš", "češ", "maď", "pol", "rus", "hebr", "minim", "cest", "ltd", "inc", "bros",
    "corp", "co", "mr", "dr", "ing", "mgr", "bc", "phd",
    // Found in the Leipzig corpus (300 000 sentences) before a small letter, 13. 12. 2026.
    "tzn", "max", "lek", "arm", "vých", "záp", "sev", "juh", "var", "riad", "dosl", "ang", "žel",
    "zdrav", "viď", "stol", "soc", "psych", "prac", "polit", "orig", "odb", "obyč", "obch", "nasl",
    "nár", "mot", "kat", "int", "fin", "etc", "eur", "cca", "arg", "apod", "alt", "tal", "kanc",
    "div", "hos", "dán", "fr", "špan", "port", "hist", "ekon", "tech", "voj",
    // Found in letters, 13. 12. 2026.
    "vrát", "real", "zákl", "reg",
];

/// Slovak words of one letter; any other lone small letter is a list bullet (`záves. l Na`).
const ONE_LETTER_WORDS: &[char] = &['a', 'i', 'k', 'o', 's', 'u', 'v', 'z'];

/// The longest text of one paragraph whose first word is checked, in words. Browser editors that
/// put every paragraph in a block of its own, and LibreOffice, send the paragraphs one by one, so
/// the one after `Ahoj, Peter,` arrives without the greeting. In 2 775 letters such paragraphs
/// have more than eight words in 539 cases of 565; a whole answer that starts with a small
/// letter (`áno, pošli to`) has at most eight in 142 of 155.
const MAX_LONE_PARAGRAPH_WORDS: usize = 8;

/// Words that join items: before a capital they continue a list of names or titles
/// (`Nie násiliu! a Už žiadne mučenie!`, `(1603–1613). in K. Novák`).
const JOINING_WORDS: &[&str] = &["a", "i", "aj", "alebo", "či", "ani", "in"];

/// Verbs that report speech: after `?` or `!` they continue the sentence of the quoted words
/// (`A to je kto? vtipkoval Sagan`).
const SPEECH_VERBS: &[&str] = &[
    "povedal",
    "povedala",
    "povedali",
    "spýtal",
    "spýtala",
    "opýtal",
    "opýtala",
    "pýtal",
    "pýtala",
    "vtipkoval",
    "vtipkovala",
    "zažartoval",
    "zažartovala",
    "dodal",
    "dodala",
    "odpovedal",
    "odpovedala",
    "zvolal",
    "zvolala",
    "kričal",
    "kričala",
    "zakričal",
    "zakričala",
    "napísal",
    "napísala",
    "uviedol",
    "uviedla",
    "poznamenal",
    "poznamenala",
    "reagoval",
    "reagovala",
    "odkázal",
    "odkázala",
    "pokračoval",
    "pokračovala",
    "vyhlásil",
    "vyhlásila",
    "smial",
    "smiala",
    "zasmial",
    "zasmiala",
    "vravel",
    "vravela",
    "hovoril",
    "hovorila",
    "pýta",
    "hovorí",
    "vraví",
    "dodáva",
    "odpovedá",
];

pub struct SlovakSentenceStart<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> SlovakSentenceStart<T> {
    pub fn in_language(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    /// Is `word`, standing right before a full stop, an abbreviation, an initial or an ordinal
    /// rather than the end of a sentence? `Milan V. bol`, `II. triedy`, `lat. fossa`,
    /// `spol. s r. o.`, `28. marca`.
    fn is_shortened(&self, word: &[char]) -> bool {
        // `UFA6. novembra`: a date glued to the word before it.
        if word.len() <= 2 || word.last().is_some_and(|c| c.is_ascii_digit()) {
            return true;
        }
        if word
            .iter()
            .all(|c| matches!(c, 'I' | 'V' | 'X' | 'L' | 'C' | 'D' | 'M'))
        {
            return true;
        }
        let lower: String = word.iter().flat_map(|c| c.to_lowercase()).collect();
        if ABBREVIATIONS.contains(&lower.as_str()) {
            return true;
        }
        // A word the dictionary does not know: `pedag.`, `kt.`, `Ltd.`, `BcA.`.
        !self.dictionary.contains_word(word)
            && !self
                .dictionary
                .contains_word(&lower.chars().collect::<Vec<_>>())
    }
}

/// Does the sentence start like the greeting of a letter: `Ahoj, Peter`, `Vážený pán Novák`?
fn starts_with_greeting(document: &Document, sentence: &[Token]) -> bool {
    let words: Vec<String> = sentence
        .iter()
        .filter(|t| !is_blank(document, t))
        .take(2)
        .map(|t| document.get_span_content(&t.span).iter().collect())
        .collect();
    let Some(first) = words.first() else {
        return false;
    };
    ADDRESS_ADJECTIVES.contains(&first.to_lowercase().as_str())
        || GREETINGS
            .iter()
            .any(|g| words.len() >= g.len() && g.iter().zip(&words).all(|(g, w)| g == w))
}

impl<T: Dictionary> Linter for SlovakSentenceStart<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let mut lints = Vec::new();

        // `Dobrý deň,` + an empty line + `posielam…`: a letter goes on after the greeting, and
        // `tento príkaz:` + an empty line + `update …` after a colon.
        // A lone paragraph may be a part of a letter as well.
        let mut paragraphs = document
            .iter_paragraphs()
            .filter(|p| p.iter().any(|t| !is_blank(document, t)));
        let mut after_greeting = paragraphs.next().is_some_and(|p| {
            p.iter()
                .filter(|t| matches!(t.kind, TokenKind::Word(_)))
                .count()
                > MAX_LONE_PARAGRAPH_WORDS
        }) && paragraphs.next().is_none();
        for paragraph in document.iter_paragraphs() {
            let mut previous_ended = !after_greeting;
            after_greeting = paragraph
                .iter()
                .rev()
                .find(|t| !is_blank(document, t))
                .is_some_and(|t| {
                    matches!(
                        t.kind,
                        TokenKind::Punctuation(Punctuation::Comma | Punctuation::Colon)
                    )
                });
            let mut previous_mark = None;
            for sentence in paragraph.iter_sentences() {
                let last = sentence.iter().rposition(|t| !is_blank(document, t));
                let ended = last.is_some_and(|i| {
                    let terminator = &sentence[i];
                    if !terminator.kind.is_sentence_terminator() {
                        return false;
                    }
                    // A full stop after an abbreviation, initial or ordinal ends nothing.
                    let before = i.checked_sub(1).map(|j| &sentence[j]);
                    let shortened =
                        matches!(terminator.kind, TokenKind::Punctuation(Punctuation::Period))
                            && before.is_some_and(|t| match t.kind {
                                TokenKind::Word(_) => {
                                    self.is_shortened(document.get_span_content(&t.span))
                                }
                                TokenKind::Number(_) => true,
                                // `electproject.org.`: the end of a web address.
                                TokenKind::Url | TokenKind::Hostname => true,
                                _ => false,
                            });
                    // `Yahoo!`, `Joomla!`, `Drop It!`: an exclamation mark after a capitalized
                    // word inside the sentence is part of a name. In `Ahoj, Peter!` it ends the
                    // greeting.
                    let named =
                        matches!(terminator.kind, TokenKind::Punctuation(Punctuation::Bang))
                            && !starts_with_greeting(document, sentence)
                            && before.is_some_and(|t| {
                                let word = document.get_span_content(&t.span);
                                matches!(t.kind, TokenKind::Word(_))
                                    && word.first().is_some_and(|c| c.is_uppercase())
                                    && word.iter().any(|c| c.is_lowercase())
                                    && sentence
                                        .iter()
                                        .find(|t| !is_blank(document, t))
                                        .map(|f| f.span)
                                        != Some(t.span)
                            });
                    // `Dd4!`, `Ja6?`: a lone chess move cut off by `!` or `?` belongs to the
                    // sentence after it. (Not any unknown word: `Dakujem! ide to.` is an error.)
                    let lone = matches!(
                        terminator.kind,
                        TokenKind::Punctuation(Punctuation::Bang | Punctuation::Question)
                    ) && before.is_some_and(|t| {
                        let word = document.get_span_content(&t.span);
                        matches!(t.kind, TokenKind::Word(_))
                            && sentence.iter().filter(|t| !is_blank(document, t)).count() == 2
                            && word.iter().any(|c| c.is_ascii_digit())
                    });
                    // `www.cnet.com`: a full stop with no space after it ends nothing.
                    let glued =
                        matches!(terminator.kind, TokenKind::Punctuation(Punctuation::Period))
                            && source
                                .get(terminator.span.end)
                                .is_some_and(|c| !c.is_whitespace());
                    !shortened && !glued && !named && !lone
                });
                let mark = last.map(|i| sentence[i].kind.clone());
                let Some(first) = sentence.iter().find(|t| !is_blank(document, t)) else {
                    continue;
                };
                // The text before this sentence must have ended with `.`, `!` or `?`; the
                // first sentence of a paragraph counts as following one.
                let follows_an_end = previous_ended;
                let after_question_or_bang = matches!(
                    previous_mark,
                    Some(TokenKind::Punctuation(
                        Punctuation::Bang | Punctuation::Question
                    ))
                );
                previous_ended = ended;
                previous_mark = mark;
                if !follows_an_end || !matches!(first.kind, TokenKind::Word(_)) {
                    continue;
                }
                let word = document.get_span_content(&first.span);
                let Some(&initial) = word.first() else {
                    continue;
                };
                if !initial.is_lowercase()
                    // `iPhone`, `eBay`: a capital inside means the word is written so on purpose.
                    || word.iter().skip(1).any(|c| c.is_uppercase())
                    // A word glued to what comes before (`www.x.sk`, `1.a`) starts nothing.
                    || first
                        .span
                        .start
                        .checked_sub(1)
                        .and_then(|i| source.get(i))
                        .is_some_and(|c| !c.is_whitespace() && !matches!(c, '„' | '"' | '(' | '“'))
                {
                    continue;
                }
                // `s. 297`: a page in a reference.
                let after_dot = if word.last() == Some(&'.') {
                    Some(first.span.end)
                } else if source.get(first.span.end) == Some(&'.') {
                    Some(first.span.end + 1)
                } else {
                    None
                };
                let page = after_dot.is_some_and(|at| {
                    source
                        .get(at..)
                        .and_then(|rest| rest.iter().find(|c| !c.is_whitespace()))
                        .is_some_and(|c| c.is_ascii_digit())
                });
                if page {
                    continue;
                }
                let bare: String = word.iter().take_while(|c| **c != '.').collect();
                // `Orloj. sv. Mikuláša`, `vybaví to p. Novák`: an abbreviation or an initial
                // does not start a sentence.
                if after_dot.is_some()
                    && (ABBREVIATIONS.contains(&bare.as_str()) || bare.chars().count() == 1)
                {
                    continue;
                }
                // `a) dorazím`: a letter that numbers an item.
                if source.get(first.span.end) == Some(&')') {
                    continue;
                }
                // `moj-subor-v2`: a name of a file or a page, not a word.
                if source.get(first.span.end) == Some(&'-')
                    && source
                        .get(first.span.end + 1)
                        .is_some_and(|c| c.is_alphanumeric())
                {
                    continue;
                }
                // `záves. l Na zvýšenie`: a lone letter that is no word is a list bullet.
                if word.len() == 1 && !ONE_LETTER_WORDS.contains(&initial) {
                    continue;
                }
                let next = sentence
                    .iter()
                    .skip_while(|t| t.span != first.span)
                    .skip(1)
                    .find(|t| !is_blank(document, t));
                let next_capital = next.is_some_and(|t| {
                    matches!(t.kind, TokenKind::Word(_))
                        && document
                            .get_span_content(&t.span)
                            .first()
                            .is_some_and(|c| c.is_uppercase())
                });
                if next_capital && JOINING_WORDS.contains(&bare.as_str()) {
                    continue;
                }
                // `A to je kto? vtipkoval Sagan`, `Ako ďalej, pán premiér? sa objavovala`: the
                // question or exclamation was quoted inside this sentence.
                if after_question_or_bang && (bare == "sa" || SPEECH_VERBS.contains(&bare.as_str()))
                {
                    continue;
                }
                let mut fixed: String = initial.to_uppercase().collect();
                fixed.extend(&word[1..]);
                lints.push(lint(
                    first.span,
                    LintKind::Capitalization,
                    self.language
                        .pick(
                            "Veta sa začína veľkým písmenom.",
                            "A sentence starts with a capital letter.",
                        )
                        .to_owned(),
                    replace(&fixed),
                ));
            }
        }

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Kontroluje, či sa veta začína veľkým písmenom.",
            "Checks that a sentence starts with a capital letter",
        )
    }
}

pub struct SlovakStraightQuotes {
    language: MessageLanguage,
}

impl SlovakStraightQuotes {
    pub fn in_language(language: MessageLanguage) -> Self {
        Self { language }
    }
}

impl Linter for SlovakStraightQuotes {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let mut lints = Vec::new();

        for (i, &c) in source.iter().enumerate() {
            if c != '"' {
                continue;
            }
            let before = i.checked_sub(1).and_then(|j| source.get(j));
            let after = source.get(i + 1);
            let opening = before.is_none_or(|b| b.is_whitespace() || matches!(b, '(' | '['))
                && after.is_some_and(|a| !a.is_whitespace());
            let closing = before.is_some_and(|b| !b.is_whitespace())
                && after.is_none_or(|a| a.is_whitespace() || a.is_ascii_punctuation());
            let fix = match (opening, closing) {
                (true, false) => "„",
                (false, true) => "“",
                _ => continue,
            };
            lints.push(lint(
                Span::new(i, i + 1),
                LintKind::Formatting,
                match self.language {
                    MessageLanguage::Slovak => format!("Slovenské úvodzovky sú „…“: tu „{fix}“."),
                    MessageLanguage::English => {
                        format!("Slovak quotation marks are „…“: here “{fix}”.")
                    }
                },
                replace(fix),
            ));
        }

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá rovné úvodzovky namiesto slovenských „…“.",
            "Checks for straight quotation marks instead of Slovak ones",
        )
    }
}

/// Where a quotation mark stands in the text.
#[derive(Clone, Copy, PartialEq, Eq)]
enum QuoteSide {
    Opening,
    Closing,
    /// `slovo"slovo`, a mark between two spaces: it cannot be told.
    Unclear,
}

fn quote_side(source: &[char], i: usize) -> QuoteSide {
    let before = i.checked_sub(1).map(|j| source[j]);
    let after = source.get(i + 1).copied();
    let opening = before.is_none_or(|c| c.is_whitespace() || "([{–—-/‚'>".contains(c))
        && after.is_some_and(|c| !c.is_whitespace());
    let closing = before.is_some_and(|c| !c.is_whitespace())
        && after.is_none_or(|c| c.is_whitespace() || ".,;:!?)]}…–—-/'‘<".contains(c));
    match (opening, closing) {
        (true, false) => QuoteSide::Opening,
        (false, true) => QuoteSide::Closing,
        _ => QuoteSide::Unclear,
    }
}

pub struct SlovakQuotationMarks<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> SlovakQuotationMarks<T> {
    pub fn in_language(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    /// The pairs of quotation marks in `span`, as the positions of the two marks.
    fn pairs(source: &[char], span: Span<char>) -> Vec<(usize, usize)> {
        let marks: Vec<(usize, QuoteSide)> = (span.start..span.end)
            .filter(|&i| matches!(source[i], '„' | '“' | '”' | '"'))
            .map(|i| (i, quote_side(source, i)))
            .collect();
        let mut pairs = Vec::new();
        let mut open: Option<usize> = None;
        for (k, &(i, side)) in marks.iter().enumerate() {
            match (side, open) {
                (QuoteSide::Opening, None) => open = Some(i),
                (QuoteSide::Closing, Some(start)) => {
                    // `„Kúpil 24" monitor“`: inches inside the quoted words.
                    if source[i] == '"'
                        && source[start] != '"'
                        && source[i - 1].is_ascii_digit()
                        && marks
                            .get(k + 1)
                            .is_some_and(|(_, next)| *next == QuoteSide::Closing)
                    {
                        continue;
                    }
                    if source[start + 1..i].iter().any(|c| c.is_alphanumeric()) {
                        pairs.push((start, i));
                    }
                    open = None;
                }
                // A quotation inside another one, or a mark that cannot be told: start again.
                _ => open = None,
            }
        }
        pairs
    }

    fn message(&self, fix: char, written: char) -> String {
        match (self.language, fix) {
            (MessageLanguage::Slovak, '„') => {
                format!("Slovenské úvodzovky sú „…“: na začiatku sa píše znak „, nie {written}.")
            }
            (MessageLanguage::Slovak, _) => {
                format!("Slovenské úvodzovky sú „…“: na konci sa píše znak “, nie {written}.")
            }
            (MessageLanguage::English, '„') => {
                format!("Slovak quotation marks are „…“: the opening mark is „, not {written}.")
            }
            (MessageLanguage::English, _) => {
                format!("Slovak quotation marks are „…“: the closing mark is “, not {written}.")
            }
        }
    }
}

impl<T: Dictionary> Linter for SlovakQuotationMarks<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let mut lints = Vec::new();
        let mut foreign = None;

        for paragraph in document.iter_paragraphs() {
            let Some(span) = paragraph.span() else {
                continue;
            };
            for (start, end) in Self::pairs(source, span) {
                // Right already, or straight marks, which have a rule of their own.
                if matches!((source[start], source[end]), ('„', '“') | ('"', '"')) {
                    continue;
                }
                let foreign =
                    foreign.get_or_insert_with(|| foreign_sentences(&self.dictionary, document));
                if foreign.iter().any(|s| s.start <= end && start < s.end) {
                    continue;
                }
                for (at, fix) in [(start, '„'), (end, '“')] {
                    if source[at] != fix {
                        lints.push(lint(
                            Span::new(at, at + 1),
                            LintKind::Formatting,
                            self.message(fix, source[at]),
                            replace(&fix.to_string()),
                        ));
                    }
                }
            }
        }

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá dvojicu úvodzoviek, ktorá nie je slovenská, napríklad “áno” alebo „áno” namiesto „áno“.",
            "Checks for a pair of quotation marks that is not Slovak, such as “áno” or „áno” instead of „áno“",
        )
    }
}

/// Units and currencies written after a number with a space: `500 MHz`, `5 km`, `11 %`, `12 °C`,
/// `100 €`.
const UNITS: &[&str] = &[
    "%", "‰", "°C", "°F", "mm", "cm", "dm", "km", "mg", "kg", "ml", "MB", "GB", "TB", "kB", "Hz",
    "kHz", "MHz", "GHz", "kW", "MW", "kWh", "MWh", "mAh", "km/h", "€", "EUR", "eur", "Kč",
];

/// Unit symbols that take no full stop after a number (`15 kg jabĺk`): the units above and the
/// short symbols that are only safe right after a number. `t` is left out (`t. j.`), and so are
/// capital letters (`5 A.`).
const DOT_UNITS: &[&str] = &[
    "%", "‰", "°C", "°F", "mm", "cm", "dm", "km", "mg", "kg", "ml", "MB", "GB", "TB", "kB", "Hz",
    "kHz", "MHz", "GHz", "kW", "MW", "kWh", "MWh", "mAh", "km/h", "m", "g", "l", "dl", "hl", "h",
    "s", "min", "ha", "dB",
];

/// A full stop after a unit symbol inside a sentence: the digit at `i`, an optional space, the
/// unit, `.`, a space and a small letter. Returns the position of the full stop.
fn unit_full_stop(source: &[char], i: usize) -> Option<usize> {
    let mut at = i + 1;
    if source.get(at).is_some_and(|c| is_space(*c)) {
        at += 1;
    }
    let rest = &source[at..];
    let unit = DOT_UNITS
        .iter()
        .map(|u| u.chars().collect::<Vec<char>>())
        .filter(|u| rest.starts_with(u) && ends_unit(source, at + u.len()))
        .max_by_key(Vec::len)?;
    let dot = at + unit.len();
    if source.get(dot) != Some(&'.') {
        return None;
    }
    let next = source[dot + 1..].iter().position(|c| !is_space(*c))?;
    (next > 0 && source[dot + 1 + next].is_lowercase()).then_some(dot)
}

/// The start of the number that ends at `end`, with its groups of three digits: `30 000`.
fn number_start(source: &[char], end: usize) -> usize {
    let run_start = |end: usize| {
        source[..=end]
            .iter()
            .rposition(|c| !(c.is_ascii_digit() || matches!(c, ',' | '.')))
            .map_or(0, |p| p + 1)
    };
    let mut start = run_start(end);
    loop {
        // `000`, `000,50` after a space and one to three digits.
        let whole = source[start..=end]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count();
        if whole != 3 || start < 2 || !is_space(source[start - 1]) {
            return start;
        }
        let before = run_start(start - 2);
        let group = &source[before..start - 1];
        if !(1..=3).contains(&group.len()) || !group.iter().all(char::is_ascii_digit) {
            return start;
        }
        start = before;
    }
}

/// What may follow a unit: a word ends there.
fn ends_unit(source: &[char], at: usize) -> bool {
    source.get(at).is_none_or(|c| !c.is_alphanumeric())
}

/// Common English words that are not Slovak words. The Slovak dictionary has some English words
/// too ("the", "is", "in"), so a sentence with several of these is English even when the
/// dictionary knows most of its words.
const ENGLISH_WORDS: &[&str] = &[
    "the", "and", "of", "is", "are", "for", "with", "from", "this", "that", "will", "be", "have",
    "has", "was", "were", "per", "our", "your", "we", "you", "it", "at", "an", "as", "in", "or",
    "not", "can", "which", "price", "please",
];

/// The sentences of `document` written in English: among their words (three or more) is a
/// common English word (`ENGLISH_WORDS`), and such words make a fifth of them or most of
/// the words are missing from the Slovak dictionary. Missing words alone would not do:
/// Slovak typed without diacritics has as many. `Cr 65% min` in an English specification inside
/// a Slovak mail follows English rules, not the Slovak space before `%`.
fn foreign_sentences<T: Dictionary>(dictionary: &T, document: &Document) -> Vec<Span<char>> {
    let mut out = Vec::new();
    for paragraph in document.iter_paragraphs() {
        for sentence in paragraph.iter_sentences() {
            let words: Vec<&[char]> = sentence
                .iter()
                .filter(|t| matches!(t.kind, TokenKind::Word(_)))
                .map(|t| document.get_span_content(&t.span))
                .filter(|w| w.iter().filter(|c| c.is_alphabetic()).count() >= 2)
                .collect();
            if words.len() < 3 {
                continue;
            }
            // Exact spelling: case-insensitive lookup would take "Cr" for the
            // abbreviation "CR".
            let unknown = words
                .iter()
                .filter(|w| {
                    let lower: Vec<char> = w.iter().flat_map(|c| c.to_lowercase()).collect();
                    !dictionary.contains_exact_word(w) && !dictionary.contains_exact_word(&lower)
                })
                .count();
            let english = words
                .iter()
                .filter(|w| {
                    let lower: String = w.iter().flat_map(|c| c.to_lowercase()).collect();
                    ENGLISH_WORDS.contains(&lower.as_str())
                })
                .count();
            if english >= 1
                && (english * 5 >= words.len() || unknown * 2 > words.len())
                && let (Some(first), Some(last)) = (sentence.first(), sentence.last())
            {
                out.push(Span::new(first.span.start, last.span.end));
            }
        }
    }
    out
}

pub struct SlovakNumberUnit<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> SlovakNumberUnit<T> {
    pub fn in_language(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    fn message(&self, fixed: &str) -> String {
        match self.language {
            MessageLanguage::Slovak => {
                format!("Medzi číslom a značkou sa píše medzera: „{fixed}“.")
            }
            MessageLanguage::English => {
                format!("Slovak puts a space between a number and its unit: “{fixed}”.")
            }
        }
    }

    fn full_stop_message(&self) -> String {
        self.language
            .pick(
                "Za značkou jednotky sa bodka nepíše.",
                "Slovak writes no full stop after a unit symbol.",
            )
            .to_owned()
    }
}

impl<T: Dictionary> Linter for SlovakNumberUnit<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let mut lints = Vec::new();
        let foreign = foreign_sentences(&self.dictionary, document);

        for i in 0..source.len() {
            if foreign.iter().any(|s| s.start <= i && i < s.end) {
                continue;
            }
            // `§12` → `§ 12`.
            if source[i] == '§' && source.get(i + 1).is_some_and(|c| c.is_ascii_digit()) {
                lints.push(lint(
                    Span::new(i, i + 1),
                    LintKind::Formatting,
                    self.message("§ "),
                    replace("§ "),
                ));
                continue;
            }
            // `15 kg. jabĺk` → `15 kg jabĺk`.
            if source[i].is_ascii_digit()
                && !source.get(i + 1).is_some_and(|c| c.is_ascii_digit())
                && let Some(dot) = unit_full_stop(source, i)
            {
                lints.push(lint(
                    Span::new(dot, dot + 1),
                    LintKind::Punctuation,
                    self.full_stop_message(),
                    Suggestion::Remove,
                ));
            }
            // A digit, then a unit right after it.
            if !source[i].is_ascii_digit() || source.get(i + 1).is_some_and(|c| c.is_ascii_digit())
            {
                continue;
            }
            let rest = &source[i + 1..];
            let Some(unit) = UNITS
                .iter()
                .filter(|u| {
                    let u: Vec<char> = u.chars().collect();
                    rest.starts_with(&u) && ends_unit(source, i + 1 + u.len())
                })
                .max_by_key(|u| u.chars().count())
            else {
                continue;
            };
            // `5km-ový`: left alone; `20%-ný` is written `20 %-ný` (STN 01 6910).
            let after = i + 1 + unit.chars().count();
            if source.get(after) == Some(&'-') && !matches!(*unit, "%" | "‰") {
                continue;
            }
            let number_start = number_start(source, i);
            let number: String = source[number_start..=i].iter().collect();
            lints.push(lint(
                Span::new(number_start, after),
                LintKind::Formatting,
                self.message(&format!("{number} {unit}")),
                replace(&format!("{number} {unit}")),
            ));
        }

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá číslo napísané spolu so značkou %, °C, €, jednotkou alebo so znakom § a bodku za značkou jednotky uprostred vety.",
            "Checks for a number written together with %, °C, €, a unit or §, and a full stop after a unit symbol inside a sentence",
        )
    }
}

/// Units and currencies after a decimal number, besides [`UNITS`]. Hours, minutes and `s` are left
/// out: `19.00 h` is a time and `s` is also a preposition.
const DECIMAL_UNITS: &[&str] = &[
    "m", "g", "l", "t", "dl", "hl", "ha", "dB", "m2", "m²", "m3", "m³", "$", "USD", "CZK", "Sk",
    "mil", "mld",
];

/// Words after a decimal number: `8.5 sekundy`, `1.2 milióna`.
const DECIMAL_UNIT_WORDS: &[&str] = &[
    "percenta",
    "percent",
    "promile",
    "milióna",
    "miliónov",
    "miliardy",
    "miliárd",
    "eura",
    "koruny",
    "korún",
    "dolára",
    "dolárov",
    "milimetra",
    "milimetrov",
    "centimetra",
    "centimetrov",
    "metra",
    "metrov",
    "kilometra",
    "kilometrov",
    "litra",
    "litrov",
    "gramu",
    "gramov",
    "kilogramu",
    "kilogramov",
    "tony",
    "ton",
    "hektára",
    "hektárov",
    "stupňa",
    "stupňov",
    "sekundy",
    "sekúnd",
];

/// `%`, a unit or a currency right at `at` or after one space.
fn unit_follows(source: &[char], at: usize) -> bool {
    let spaced = source.get(at).copied().is_some_and(is_space);
    let from = at + usize::from(spaced);
    let rest = &source[from.min(source.len())..];
    UNITS
        .iter()
        .chain(DECIMAL_UNITS)
        .chain(DECIMAL_UNIT_WORDS)
        .any(|unit| {
            let unit: Vec<char> = unit.chars().collect();
            let end = from + unit.len();
            rest.starts_with(&unit)
                && ends_unit(source, end)
                // `802.11g`: a letter right after the number belongs to a name.
                && (spaced || unit.len() > 1 || !unit[0].is_alphabetic())
                // `2.5 t. j.`
                && !(unit == ['t'] && source.get(end) == Some(&'.'))
        })
}

/// The decimal number with a point that ends right before `end`: `3.5`, `0.125`. Returns its start
/// and the position of the point.
fn point_number(source: &[char], end: usize) -> Option<(usize, usize)> {
    let digits_from = |end: usize| {
        source[..end]
            .iter()
            .rposition(|c| !c.is_ascii_digit())
            .map_or(0, |p| p + 1)
    };
    let point = digits_from(end).checked_sub(1)?;
    let start = digits_from(point);
    let whole = &source[start..point];
    // `300.000 eur` are thousands, `0.125 %` is not.
    let decimals = matches!(end - point - 1, 1 | 2) || (whole == ['0'] && end - point > 1);
    if source[point] != '.' || whole.is_empty() || !decimals {
        return None;
    }
    starts_number(source, start).then_some((start, point))
}

/// Whether a number starts at `start`: `1.2.3`, `A2.5`, `v2.5`, `10:15.5` are something else.
fn starts_number(source: &[char], start: usize) -> bool {
    match start.checked_sub(1).map(|i| source[i]) {
        None => true,
        // A minus sign or a range, not a code (`MS-2.5`).
        Some('-') => start < 2 || !source[start - 2].is_alphabetic(),
        Some(c) => c.is_whitespace() || "([„“\"'‚–−+±~≈<>=×$€£".contains(c),
    }
}

pub struct SlovakDecimalComma<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> SlovakDecimalComma<T> {
    pub fn in_language(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    fn message(&self, fixed: &str) -> String {
        match self.language {
            MessageLanguage::Slovak => {
                format!("Desatinné miesta sa oddeľujú čiarkou, nie bodkou: „{fixed}“.")
            }
            MessageLanguage::English => {
                format!("Slovak separates decimals with a comma, not a point: “{fixed}”.")
            }
        }
    }
}

impl<T: Dictionary> Linter for SlovakDecimalComma<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let mut lints = Vec::new();
        let mut foreign = None;

        for end in 1..=source.len() {
            if !source[end - 1].is_ascii_digit()
                || source.get(end).is_some_and(char::is_ascii_digit)
                || !unit_follows(source, end)
            {
                continue;
            }
            let Some((start, point)) = point_number(source, end) else {
                continue;
            };
            let foreign =
                foreign.get_or_insert_with(|| foreign_sentences(&self.dictionary, document));
            if foreign.iter().any(|s| s.start <= start && start < s.end) {
                continue;
            }
            // `1.5 – 2.5 %`: the unit belongs to both numbers of a range.
            let dash = source[..start].iter().rposition(|c| !is_space(*c));
            let first = dash
                .filter(|&i| matches!(source[i], '-' | '–'))
                .and_then(|i| source[..i].iter().rposition(|c| !is_space(*c)))
                .and_then(|i| Some((point_number(source, i + 1)?, i + 1)));
            for ((_, point), end) in first.into_iter().chain([((start, point), end)]) {
                // `6 223.20 €` as a whole.
                let start = number_start(source, end - 1);
                let fixed: String = source[start..end]
                    .iter()
                    .enumerate()
                    .map(|(i, &c)| if start + i == point { ',' } else { c })
                    .collect();
                lints.push(lint(
                    Span::new(start, end),
                    LintKind::Formatting,
                    self.message(&fixed),
                    replace(&fixed),
                ));
            }
        }

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá desatinnú bodku pred %, jednotkou alebo menou, napríklad 3.5 km namiesto 3,5 km.",
            "Checks for a decimal point before %, a unit or a currency, such as 3.5 km instead of 3,5 km",
        )
    }
}

/// Money after thousands. The words (`dolárov`, `korún`) are known by their grammar.
const MONEY: &[&str] = &["€", "EUR", "eur", "Kč", "CZK", "Sk", "$", "USD"];

/// Units after a round number of thousands (`10.000 km`). Tonnes, litres and cubic metres are
/// left out, because `25.000 t` can be a weight with three decimals.
const THOUSANDS_UNITS: &[&str] = &["km", "kg", "ha", "m2", "m²", "kWh"];

/// Words in the plural after a number that is more likely a decimal one: `12.345 sekúnd`.
const DECIMAL_WORDS: &[&str] = &[
    "bodov",
    "miliárd",
    "miliónov",
    "percent",
    "promile",
    "sekúnd",
    "stupňov",
];

/// Common genitives of the plural with a changed stem. The dictionary has them as words without a
/// case.
const COUNTED_WORDS: &[&str] = &[
    "adries", "áut", "deťmi", "detí", "firiem", "fliaš", "kariet", "kíl", "libier", "lôžok",
    "medailí", "míľ", "minút", "obyv", "oviec", "párov", "pokút", "rubľov", "rúšok", "sestier",
    "sezón", "stôp", "strán", "striel", "ton", "tried", "väzňov", "videí", "vozňov", "zmlúv",
];

/// What joins the two numbers of a range or a choice: `50.000 až 70.000 eur`.
const RANGE_WORDS: &[&str] = &["-", "–", "a", "alebo", "až", "či", "do"];

/// A number with points between its groups of three digits.
struct PointedNumber {
    start: usize,
    /// The end with the decimals after a comma, `1.977,80`.
    end: usize,
    points: usize,
    /// How many digits there are before the first point.
    first: usize,
    decimals: bool,
}

impl PointedNumber {
    /// The number that starts at `start`: `300.000`, `1.250.000`, `1.977,80`.
    fn at(source: &[char], start: usize) -> Option<Self> {
        let digits = |at: usize| {
            source[at.min(source.len())..]
                .iter()
                .take_while(|c| c.is_ascii_digit())
                .count()
        };
        let first = digits(start);
        if !(1..=3).contains(&first) || source[start] == '0' || !starts_number(source, start) {
            return None;
        }
        let mut end = start + first;
        let mut points = 0;
        while source.get(end) == Some(&'.') && digits(end + 1) == 3 {
            end += 4;
            points += 1;
        }
        let decimals = source.get(end) == Some(&',') && digits(end + 1) > 0;
        if decimals {
            end += 1 + digits(end + 1);
        }
        // `1.234.5`, `12.345:6`, `802.110g` are something else.
        let goes_on = match source.get(end) {
            None => false,
            Some('.' | ',' | ':' | '/') => digits(end + 1) > 0,
            Some(c) => c.is_alphanumeric(),
        };
        (points > 0 && !goes_on).then_some(Self {
            start,
            end,
            points,
            first,
            decimals,
        })
    }
}

pub struct SlovakThousandsSpace<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> SlovakThousandsSpace<T> {
    pub fn in_language(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    fn message(&self, fixed: &str) -> String {
        match self.language {
            MessageLanguage::Slovak => {
                format!("Tisíce sa oddeľujú medzerou, nie bodkou: „{fixed}“.")
            }
            MessageLanguage::English => {
                format!("Slovak separates thousands with a space, not a point: “{fixed}”.")
            }
        }
    }

    /// Whether `word` names what is counted. After thousands it is in the plural and never in the
    /// nominative (`prípadov`, `ľuďmi`, `nových`); after a decimal number it is in the singular
    /// (`1.459 eura`, `1.459 koruny`). `úmrtí` is a genitive of the plural and also a locative of
    /// the singular.
    fn is_counted(&self, word: &[char]) -> bool {
        let lower: String = word.iter().flat_map(|c| c.to_lowercase()).collect();
        if DECIMAL_WORDS.contains(&lower.as_str()) {
            return false;
        }
        if COUNTED_WORDS.contains(&lower.as_str()) {
            return true;
        }
        let Some(metadata) = self.dictionary.get_word_metadata(word) else {
            return false;
        };
        let m = crate::morphology::of(&metadata);
        let plural = |a: crate::morphology::Agreement| {
            a.has_number(PLURAL)
                && !a.has_case(NOMINATIVE)
                && (a.has_case(GENITIVE) || !a.has_number(SINGULAR))
        };
        // `rušeň 381.002 Českých dráh`: an adjective with a capital starts a name.
        plural(m.noun) || (plural(m.adjective) && !word[0].is_uppercase())
    }

    /// Whether the points of `number` can only separate thousands.
    fn is_quantity(&self, source: &[char], number: &PointedNumber) -> bool {
        let rest = &source[number.end..];
        // `1.977,80`, `3.000,-`
        if number.decimals || matches!(rest, [',', '-' | '–', ..]) {
            return true;
        }
        let spaced = rest.first().copied().is_some_and(is_space);
        let after = &rest[usize::from(spaced)..];
        let is_any = |symbols: &[&str]| {
            symbols.iter().any(|symbol| {
                let symbol: Vec<char> = symbol.chars().collect();
                after.starts_with(&symbol) && ends_unit(after, symbol.len())
            })
        };
        let zeros = |n: usize| source[..number.end].ends_with(&['0', '0', '0'][..n]);
        if is_any(MONEY) {
            // `1.459 €` is what a litre of petrol costs.
            return number.first > 1 || number.points > 1 || zeros(2);
        }
        if is_any(THOUSANDS_UNITS) {
            return zeros(3);
        }
        let len = after.iter().take_while(|c| c.is_alphabetic()).count();
        spaced && len > 2 && self.is_counted(&after[..len])
    }
}

impl<T: Dictionary> Linter for SlovakThousandsSpace<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let mut numbers = Vec::new();
        let mut at = 0;
        while at < source.len() {
            if !source[at].is_ascii_digit() || at > 0 && source[at - 1].is_ascii_digit() {
                at += 1;
            } else if let Some(number) = PointedNumber::at(source, at) {
                at = number.end;
                let quantity = self.is_quantity(source, &number);
                numbers.push((number, quantity));
            } else {
                at += 1;
            }
        }
        // `50.000 až 70.000 eur`: what follows belongs to both numbers.
        for i in (1..numbers.len()).rev() {
            let between: String = source[numbers[i - 1].0.end..numbers[i].0.start]
                .iter()
                .map(|&c| if is_space(c) { ' ' } else { c })
                .collect();
            if numbers[i].1 && RANGE_WORDS.contains(&between.trim()) {
                numbers[i - 1].1 = true;
            }
        }
        numbers.retain(|(_, quantity)| *quantity);
        if numbers.is_empty() {
            return Vec::new();
        }

        let foreign = foreign_sentences(&self.dictionary, document);
        numbers
            .into_iter()
            .map(|(number, _)| Span::new(number.start, number.end))
            .filter(|span| {
                !foreign
                    .iter()
                    .any(|s| s.start <= span.start && span.start < s.end)
            })
            .map(|span| {
                let fixed: String = source[span.start..span.end]
                    .iter()
                    .map(|&c| if c == '.' { ' ' } else { c })
                    .collect();
                lint(
                    span,
                    LintKind::Formatting,
                    self.message(&fixed),
                    replace(&fixed),
                )
            })
            .collect()
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá bodku medzi tisícami, napríklad 300.000 eur namiesto 300 000 eur.",
            "Checks for a point between thousands, such as 300.000 eur instead of 300 000 eur",
        )
    }
}

/// Words of the dictionary that end a file name or an address: `1.doc`, `360.info`.
const NAME_ENDINGS: &[&str] = &["com", "doc", "info", "net", "org", "pdf", "txt"];

pub struct SlovakOrdinalSpace<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> SlovakOrdinalSpace<T> {
    pub fn in_language(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    /// The end of the Slovak word that starts at `at`, when a space may be put before it.
    fn word_end(&self, source: &[char], at: usize) -> Option<usize> {
        let rest = &source[at..];
        let len = rest
            .iter()
            .position(|c| !c.is_alphabetic())
            .unwrap_or(rest.len());
        // `1.a`, `8.A`, `24.sk`: a letter of a class or an address.
        if len < 3 {
            return None;
        }
        // `83.poslancov,ktorí` is fine; `1.mája/2` and `2.doc.sk` are something else.
        let after = rest.get(len);
        let ends = match after {
            None => true,
            Some('.') => rest.get(len + 1).is_none_or(|c| !c.is_alphanumeric()),
            Some(c) => c.is_whitespace() || ",;:!?)]“”\"'…".contains(*c),
        };
        let word = &rest[..len];
        let lower: Vec<char> = word.iter().flat_map(|c| c.to_lowercase()).collect();
        let text: String = lower.iter().collect();
        let text = text.as_str();
        (ends
            && !NAME_ENDINGS.contains(&text)
            // `15.min`: the full stop is the mistake there.
            && !DOT_UNITS.contains(&text)
            // `70.tych rokoch`, `3.krát`: an ending, not a word.
            && !CARDINAL_ENDINGS.contains(&text)
            && !ORDINAL_ENDINGS.contains(&text)
            && !matches!(text, "tych" | "tých" | "krát" | "krat")
            && (self.dictionary.contains_exact_word(word)
                || self.dictionary.contains_exact_word(&lower)))
        .then_some(at + len)
    }

    fn message(&self, fixed: &str) -> String {
        match self.language {
            MessageLanguage::Slovak => {
                format!("Za číslovkou s bodkou sa píše medzera: „{fixed}“.")
            }
            MessageLanguage::English => {
                format!("Put a space after a numeral with a full stop: “{fixed}”.")
            }
        }
    }
}

impl<T: Dictionary> Linter for SlovakOrdinalSpace<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let mut lints = Vec::new();
        let mut foreign = None;

        for dot in 1..source.len() {
            if source[dot] != '.' || !source[dot - 1].is_ascii_digit() {
                continue;
            }
            let start = source[..dot]
                .iter()
                .rposition(|c| !c.is_ascii_digit())
                .map_or(0, |p| p + 1);
            // `v roku 2005.potom` ends a sentence.
            if dot - start > 3 {
                continue;
            }
            // Before the number only numbers of a date or a range (`18.12.večer`, `1.-3.ročník`).
            let before = source[..start]
                .iter()
                .rfind(|c| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '–')));
            if before.is_some_and(|c| !(c.is_whitespace() || "([„“\"'‚".contains(*c))) {
                continue;
            }
            let Some(end) = self.word_end(source, dot + 1) else {
                continue;
            };
            let foreign =
                foreign.get_or_insert_with(|| foreign_sentences(&self.dictionary, document));
            if foreign.iter().any(|s| s.start <= dot && dot < s.end) {
                continue;
            }
            let number: String = source[start..=dot].iter().collect();
            let word: String = source[dot + 1..end].iter().collect();
            let fixed = format!("{number} {word}");
            lints.push(lint(
                Span::new(start, end),
                LintKind::Formatting,
                self.message(&fixed),
                replace(&fixed),
            ));
        }

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá chýbajúcu medzeru za číslovkou s bodkou, napríklad 6.storočie alebo 27.septembra.",
            "Checks for a missing space after a numeral with a full stop, such as 6.storočie or 27.septembra",
        )
    }
}

/// The date that starts at `start` and lacks a space after the day or the month: its end and the
/// date with the spaces.
fn date_without_space(source: &[char], start: usize) -> Option<(usize, String)> {
    let digits = |at: usize| {
        source[at..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count()
    };
    let mut at = start;
    let mut fixed = String::new();
    let mut lacks_space = false;
    for range in [1..=31, 1..=12] {
        let len = digits(at);
        let number: String = source[at..at + len].iter().collect();
        if len > 2
            || source.get(at + len) != Some(&'.')
            || !number.parse().is_ok_and(|n: u8| range.contains(&n))
        {
            return None;
        }
        at += len + 1;
        fixed.push_str(&number);
        fixed.push('.');
        match source.get(at) {
            Some(&c) if is_space(c) => {
                fixed.push(c);
                at += 1;
            }
            _ => {
                fixed.push(' ');
                lacks_space = true;
            }
        }
    }
    let end = at + 4;
    if !lacks_space || digits(at) != 4 || !matches!(source[at], '1' | '2') {
        return None;
    }
    // `1.5.2026/2`, `1.5.2026.pdf` and `1.5.2026.3` are something else.
    let ends = match source.get(end) {
        Some('.') => source.get(end + 1).is_none_or(|c| !c.is_alphanumeric()),
        Some(c) => !(c.is_alphanumeric() || matches!(c, '/' | '_')),
        None => true,
    };
    fixed.extend(&source[at..end]);
    (ends && starts_number(source, start)).then_some((end, fixed))
}

pub struct SlovakDateSpace<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> SlovakDateSpace<T> {
    pub fn in_language(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    fn message(&self, fixed: &str) -> String {
        match self.language {
            MessageLanguage::Slovak => {
                format!("V dátume sa za dňom aj mesiacom píše medzera: „{fixed}“.")
            }
            MessageLanguage::English => {
                format!("Put a space after the day and the month of a date: “{fixed}”.")
            }
        }
    }
}

impl<T: Dictionary> Linter for SlovakDateSpace<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let mut lints = Vec::new();
        let mut foreign = None;

        for start in 0..source.len() {
            if !source[start].is_ascii_digit() || (start > 0 && source[start - 1].is_ascii_digit())
            {
                continue;
            }
            let Some((end, fixed)) = date_without_space(source, start) else {
                continue;
            };
            let foreign =
                foreign.get_or_insert_with(|| foreign_sentences(&self.dictionary, document));
            if foreign.iter().any(|s| s.start <= start && start < s.end) {
                continue;
            }
            lints.push(lint(
                Span::new(start, end),
                LintKind::Formatting,
                self.message(&fixed),
                replace(&fixed),
            ));
        }

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá dátum bez medzier, napríklad 1.5.2026 namiesto 1. 5. 2026.",
            "Checks for a date without spaces, such as 1.5.2026 instead of 1. 5. 2026",
        )
    }
}

/// The prepositions before a time of day: `o 15:30`, `od 8:00 do 16:00`.
const TIME_PREPOSITIONS: &[&str] = &["o", "od", "do", "pred", "po"];

/// The abbreviation and the symbol of the hour after a time: `15:30 hod.`, `15:30 h`.
const HOUR_UNITS: &[&str] = &["hod", "h"];

/// After one of these, `9:18` is minutes and seconds: `zaostal o 9:18 min`.
const MINUTE_WORDS: &[&str] = &[
    "min", "minút", "minúty", "minútu", "sek", "sekúnd", "sekundy", "sekundu",
];

/// The word that starts at `at` or after one space, in lower case.
fn word_after(source: &[char], at: usize) -> String {
    let at = at + usize::from(source.get(at).is_some_and(|&c| is_space(c)));
    source
        .iter()
        .skip(at)
        .take_while(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// The end of the time with a colon that starts at `start`: `15:30`. With seconds (`15:30:10`),
/// decimals or a letter other than the symbol of the hour it is something else.
fn colon_time(source: &[char], start: usize) -> Option<usize> {
    let digits = |at: usize| {
        source
            .iter()
            .skip(at)
            .take_while(|c| c.is_ascii_digit())
            .count()
    };
    let colon = start + digits(start);
    if colon == start || colon > start + 2 || source.get(colon) != Some(&':') {
        return None;
    }
    let end = colon + 3;
    if digits(colon + 1) != 2 {
        return None;
    }
    let number = |from: usize, to: usize| source[from..to].iter().collect::<String>().parse();
    let (Ok(hours), Ok(minutes)): (Result<u8, _>, Result<u8, _>) =
        (number(start, colon), number(colon + 1, end))
    else {
        return None;
    };
    let ends = match source.get(end) {
        Some('.' | ',' | ':') => !source.get(end + 1).is_some_and(|c| c.is_ascii_digit()),
        Some(c) if c.is_alphanumeric() => HOUR_UNITS.contains(&word_after(source, end).as_str()),
        Some(c) => !matches!(c, '/' | '_'),
        None => true,
    };
    (ends && minutes < 60 && (hours < 24 || (hours, minutes) == (24, 0))).then_some(end)
}

/// The start of the time that `end` is joined to: `8:00 – 16:00`, `8:00, 10:00 a 12:00`.
fn next_time(source: &[char], end: usize) -> Option<usize> {
    ["-", "–", " - ", " – ", ", ", " a ", " alebo "]
        .iter()
        .map(|joint| (joint, end + joint.chars().count()))
        .find(|(joint, next)| {
            source.get(end..*next).is_some_and(|found| {
                joint
                    .chars()
                    .zip(found)
                    .all(|(j, &c)| j == c || (j == ' ' && is_space(c)))
            }) && source.get(*next).is_some_and(|c| c.is_ascii_digit())
        })
        .map(|(_, next)| next)
}

pub struct SlovakTimePoint<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> SlovakTimePoint<T> {
    pub fn in_language(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    fn message(&self, fixed: &str) -> String {
        match self.language {
            MessageLanguage::Slovak => {
                format!("Vo vete sa medzi hodinami a minútami píše bodka: „{fixed}“.")
            }
            MessageLanguage::English => {
                format!("In a sentence, put a full stop between hours and minutes: “{fixed}”.")
            }
        }
    }

    /// Whether the times from `start` to `end` are the time of day in a sentence: after a
    /// preposition, or before `hod.` or `h` on a line with another word. A time on its own
    /// (`07:45 h` in a table) keeps the colon.
    fn in_sentence(source: &[char], start: usize, end: usize) -> bool {
        let after = word_after(source, end);
        if MINUTE_WORDS.contains(&after.as_str()) {
            return false;
        }
        if start > 0 && is_space(source[start - 1]) {
            let mut before: Vec<char> = source[..start - 1]
                .iter()
                .rev()
                .take_while(|c| c.is_alphanumeric())
                .flat_map(|c| c.to_lowercase())
                .collect();
            before.reverse();
            let before: String = before.into_iter().collect();
            if TIME_PREPOSITIONS.contains(&before.as_str()) {
                return true;
            }
        }
        if !HOUR_UNITS.contains(&after.as_str()) {
            return false;
        }
        let line_start = source[..start]
            .iter()
            .rposition(|&c| c == '\n')
            .map_or(0, |i| i + 1);
        source[line_start..]
            .split(|&c| c == '\n')
            .next()
            .unwrap_or_default()
            .split(|c| !c.is_alphabetic())
            .map(|word| word.iter().collect::<String>())
            .any(|word| !word.is_empty() && !HOUR_UNITS.contains(&word.as_str()))
    }
}

impl<T: Dictionary> Linter for SlovakTimePoint<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let mut lints = Vec::new();
        let mut foreign = None;
        let mut start = 0;

        while start < source.len() {
            let Some(mut end) = (source[start].is_ascii_digit() && starts_number(source, start))
                .then(|| colon_time(source, start))
                .flatten()
            else {
                start += 1;
                continue;
            };
            let mut times = vec![(start, end)];
            while let Some((next, next_end)) =
                next_time(source, end).and_then(|next| Some((next, colon_time(source, next)?)))
            {
                times.push((next, next_end));
                end = next_end;
            }
            if Self::in_sentence(source, start, end) {
                let foreign =
                    foreign.get_or_insert_with(|| foreign_sentences(&self.dictionary, document));
                if !foreign.iter().any(|s| s.start <= start && start < s.end) {
                    for (from, to) in times {
                        let fixed = source[from..to]
                            .iter()
                            .map(|&c| if c == ':' { '.' } else { c })
                            .collect::<String>();
                        lints.push(lint(
                            Span::new(from, to),
                            LintKind::Formatting,
                            self.message(&fixed),
                            replace(&fixed),
                        ));
                    }
                }
            }
            start = end;
        }

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá dvojbodku v čase vo vete, napríklad o 15:30 namiesto o 15.30.",
            "Checks for a colon in the time of day in a sentence, such as 15:30 instead of 15.30",
        )
    }
}

/// Greetings that are followed by a comma before the name: `Ahoj, Peter`.
const GREETINGS: &[&[&str]] = &[
    &["Ahoj"],
    &["Čau"],
    &["Servus"],
    &["Dobrý", "deň"],
    &["Dobrý", "večer"],
    &["Dobré", "ráno"],
    &["Dobré", "popoludnie"],
];

/// Forms of `byť` and `mať` without morphology in the dictionary (`som`, `je`).
const IRREGULAR_FINITE: &[&str] = &[
    "som", "si", "je", "sme", "ste", "sú", "bol", "bola", "bolo", "boli", "budem", "bude",
    "budeme", "budete", "budú",
];

/// Capitalized pronouns of politeness after a greeting: `Dobrý deň Vám prajem`.
const PRONOUNS: &[&str] = &[
    "Vám", "Vás", "Vy", "Ti", "Ťa", "Tebe", "Teba", "Tebou", "Vami", "Váš", "Vaša", "Vaše",
];

/// Words that address someone after a greeting: `Dobrý deň, pán Novák`.
const TITLES: &[&str] = &[
    "pán",
    "pani",
    "pane",
    "slečna",
    "slečno",
    "kolega",
    "kolegyňa",
    "kolegovia",
    "kolegyne",
];

pub struct SlovakGreetingComma {
    language: MessageLanguage,
}

impl SlovakGreetingComma {
    pub fn in_language(language: MessageLanguage) -> Self {
        Self { language }
    }
}

impl Linter for SlovakGreetingComma {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let mut lints = Vec::new();

        for paragraph in document.iter_paragraphs() {
            for sentence in paragraph.iter_sentences() {
                let words: Vec<_> = sentence.iter().filter(|t| !is_blank(document, t)).collect();
                for greeting in GREETINGS {
                    if words.len() <= greeting.len() {
                        continue;
                    }
                    let matches = greeting.iter().zip(&words).all(|(g, t)| {
                        document
                            .get_span_content(&t.span)
                            .iter()
                            .copied()
                            .eq(g.chars())
                    });
                    if !matches {
                        continue;
                    }
                    let last = words[greeting.len() - 1];
                    let name = words[greeting.len()];
                    let name_chars = document.get_span_content(&name.span);
                    // A name: a capitalized word right after the greeting.
                    let title: String = name_chars.iter().collect();
                    // `Dobrý deň Vám prajem`: a pronoun is no one addressed.
                    if PRONOUNS.contains(&title.as_str()) {
                        continue;
                    }
                    if !matches!(name.kind, TokenKind::Word(_))
                        || !(name_chars.first().is_some_and(|c| c.is_uppercase())
                            || TITLES.contains(&title.as_str()))
                    {
                        continue;
                    }
                    lints.push(lint(
                        last.span,
                        LintKind::Punctuation,
                        self.language
                            .pick(
                                "Za pozdravom pred oslovením sa píše čiarka.",
                                "Slovak puts a comma after a greeting, before the name.",
                            )
                            .to_owned(),
                        Suggestion::InsertAfter(vec![',']),
                    ));
                }
            }
        }

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá chýbajúcu čiarku za pozdravom pred oslovením, napríklad Ahoj, Peter.",
            "Checks for a comma after a greeting followed by a name, as in Ahoj, Peter",
        )
    }
}

/// Pronouns that address the reader themselves: `Peter a ty ste prišli` has no name addressed.
const YOU: &[&str] = &["ty", "vy", "Ty", "Vy"];

/// Imperatives of irregular verbs that the dictionary has without morphology.
const IRREGULAR_IMPERATIVES: &[&str] = &["poď", "poďte", "choď", "choďte", "buďte"];

/// Short words that may stand between the name and its verb: `Peter, ako sa máš?`,
/// `Peter, to si zober`, `Jana, zajtra prídeš?`.
const BEFORE_VERB: &[&str] = &[
    "sa", "si", "mi", "ti", "ma", "ťa", "mu", "jej", "ho", "nám", "vám", "ich", "to", "tú", "ten",
    "ako", "čo", "kedy", "kde", "kam", "prečo", "koľko", "už", "ešte", "aj", "tiež", "zase", "len",
    "dnes", "zajtra", "teraz", "potom", "prosím", "naozaj", "nie", "ne", "vraj", "rýchlo", "sem",
    "tam", "hneď",
];

/// Words the dictionary has as an imperative of a rare verb, but which are mostly something
/// else: `boli` (past of `byť`), `pri` (preposition; `priť sa`), `proste` (colloquial
/// `simply`), `nič` (pronoun; `ničiť`). `buď` is left out of the irregular imperatives: it is mostly `buď … alebo`.
const NOT_IMPERATIVES: &[&str] = &["boli", "pri", "proste", "nič"];

/// Adjectives that start a name addressing someone: `Milý Peter`.
const ADDRESS_ADJECTIVES: &[&str] = &[
    "milý",
    "milá",
    "milé",
    "milí",
    "drahý",
    "drahá",
    "drahé",
    "drahí",
    "vážený",
    "vážená",
    "vážené",
    "vážení",
    "ctený",
    "ctená",
    "ctení",
    "milovaný",
    "milovaná",
];

/// The index of the accusative in the cases of the morphology.
const ACCUSATIVE: usize = 3;

/// Feminine and neuter nouns of time that start a sentence as an adverb (`Ráno príď`), which
/// the dictionary has only as nouns.
const TIME_NOUNS: &[&str] = &[
    "ráno",
    "dopoludnie",
    "poludnie",
    "popoludnie",
    "noc",
    "streda",
    "sobota",
    "nedeľa",
    "jar",
    "jeseň",
    "zima",
    "leto",
    "chvíľa",
    "hodina",
    "minúta",
    "sekunda",
    "dnes",
    "zajtra",
];

/// Words that join a name to another one: `Peter a Jana prídete?` is left alone.
const JOINING: &[&str] = &["a", "i", "aj", "alebo", "ani", "či"];

/// A comma missing after the name that addresses someone, when the sentence goes on:
/// `Ahoj, Peter ako sa máš?` → `Ahoj, Peter, ako sa máš?`, `Peter poď sem` → `Peter, poď sem`
/// (Pravidlá slovenského pravopisu, VIII.2.4.1 item 2: a name that addresses someone is set
/// off by commas on both sides).
///
/// The vocative of most Slovak names is written like the nominative, so the case alone does
/// not show that a name addresses someone. What shows it is the verb: a noun cannot be the
/// subject of a verb in the second person, so a name at the start of a sentence (or after a
/// greeting) whose first verb is in the second person addresses someone. The person comes from
/// the morphology of the dictionary (sk-spell/harper-sk#31). The first verb decides, so
/// `Peter povedal, čo robíš` is left alone; a sentence with `ty` or `vy` before the verb is
/// left alone too.
///
/// The name is looked for at the start of the sentence, after a greeting and right after a
/// comma inside the sentence (`Už je neskoro, Peter poď domov`), where the comma before it is
/// already written.
///
/// What counts as a name at the start of a sentence: a capitalized word the dictionary does
/// has only with a capital letter (`Jana`, `Novák`), a noun that names a person
/// (`Peter`, `pán`, `chlapci`) or a title (`pán`, `pani`). `Večer prídeš?` is therefore left
/// alone. After a greeting any noun in the nominative or vocative counts (`Ahoj, mama poď`).
pub struct SlovakVocativeComma<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> SlovakVocativeComma<T> {
    pub fn in_language(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    fn morphology(&self, word: &[char]) -> Option<crate::morphology::Morphology> {
        self.dictionary
            .get_word_metadata(word)
            .map(|m| crate::morphology::of(&m))
    }

    fn is_verb(&self, word: &[char]) -> bool {
        self.dictionary
            .get_word_metadata(word)
            .is_some_and(|m| m.verb.is_some() || !crate::morphology::of(&m).verb.is_empty())
    }

    /// A capitalized word the dictionary has only with a capital letter. A word it does not know
    /// is not taken: in text written without diacritics too many of them start a sentence.
    fn is_name(&self, word: &[char]) -> bool {
        if !word.first().is_some_and(|c| c.is_uppercase()) || word.len() < 2 {
            return false;
        }
        let lower: Vec<char> = word.iter().flat_map(|c| c.to_lowercase()).collect();
        self.dictionary.contains_exact_word(word)
            && !self.dictionary.contains_exact_word(&lower)
            && word[1..].iter().all(|c| c.is_lowercase())
    }

    /// Whether `word` can be the head of a name that addresses someone.
    fn is_addressee(&self, word: &[char], after_greeting: bool) -> bool {
        let text: String = word.iter().collect();
        if PRONOUNS.contains(&text.as_str()) || YOU.contains(&text.as_str()) {
            return false;
        }
        let lower: String = text.to_lowercase();
        if TITLES.contains(&lower.as_str()) || self.is_name(word) {
            return true;
        }
        let Some(m) = self.morphology(word) else {
            return false;
        };
        let nominative = m.noun.has_case(crate::morphology::NOMINATIVE)
            || m.noun.has_case(crate::morphology::VOCATIVE);
        nominative && (after_greeting || m.noun.is_personal()) && !self.is_verb(word)
    }

    /// A feminine or neuter noun in the nominative or vocative that is not also an adverb
    /// (`Mama`, `Sestra`, `Dieťa`, but not `Ráno`). The dictionary marks only masculine nouns as
    /// naming a person, so these address someone only when an imperative follows
    /// (`Mama poď sem`), see `imperative_follows`.
    fn is_feminine_or_neuter_noun(&self, word: &[char]) -> bool {
        let Some(metadata) = self.dictionary.get_word_metadata(word) else {
            return false;
        };
        let m = crate::morphology::of(&metadata);
        let nominative = m.noun.has_case(crate::morphology::NOMINATIVE)
            || m.noun.has_case(crate::morphology::VOCATIVE);
        let gender = m.noun.has_gender(crate::morphology::FEMININE)
            || m.noun.has_gender(crate::morphology::NEUTER);
        let lower: String = word.iter().collect::<String>().to_lowercase();
        // A form that is also accusative (`Vrecko vytiahnite`, `Fotky nechaj`) is more likely the
        // object put first than a name: `mama` (accusative `mamu`) qualifies, `vrecko` does not.
        let accusative = m.noun.has_case(ACCUSATIVE);
        nominative
            && gender
            && !accusative
            && !TIME_NOUNS.contains(&lower.as_str())
            && metadata.adverb.is_none()
            && m.adjective.is_empty()
            && !self.is_verb(word)
    }

    /// The first verb after the name, before any punctuation, is an imperative (`poď`, `príď`).
    fn imperative_follows(&self, document: &Document, rest: &[&Token]) -> bool {
        for token in rest {
            if !matches!(token.kind, TokenKind::Word(_)) {
                return false;
            }
            let word = document.get_span_content(&token.span);
            let text: String = word.iter().collect::<String>().to_lowercase();
            if IRREGULAR_IMPERATIVES.contains(&text.as_str()) {
                return true;
            }
            if self.is_verb(word) {
                // A capitalized "imperative" is a name or a title (`Edícia Naši rodáci`).
                return word.first().is_some_and(|c| c.is_lowercase())
                    && self
                        .dictionary
                        .get_word_metadata(word)
                        .is_some_and(|m| crate::morphology::of(&m).imperative)
                    && !NOT_IMPERATIVES.contains(&text.as_str());
            }
            if !BEFORE_VERB.contains(&text.as_str()) {
                return false;
            }
        }
        false
    }

    /// The first verb after the name, before any punctuation, is in some person (`posielam`,
    /// `posiela`), used after a greeting with its comma, where a name or a title is the person
    /// addressed whatever verb follows (`Dobrý deň, pán Novák posielam zmluvu`).
    fn finite_verb_follows(&self, document: &Document, rest: &[&Token]) -> bool {
        for token in rest {
            if !matches!(token.kind, TokenKind::Word(_)) {
                return false;
            }
            let word = document.get_span_content(&token.span);
            let text: String = word.iter().collect::<String>().to_lowercase();
            if IRREGULAR_IMPERATIVES.contains(&text.as_str())
                || IRREGULAR_FINITE.contains(&text.as_str())
            {
                return true;
            }
            if self.is_verb(word) {
                let Some(metadata) = self.dictionary.get_word_metadata(word) else {
                    return false;
                };
                let m = crate::morphology::of(&metadata);
                let other = metadata.noun.is_some()
                    || metadata.adjective.is_some()
                    || metadata.adverb.is_some()
                    || metadata.pronoun.is_some()
                    || metadata.determiner.is_some()
                    || metadata.conjunction.is_some()
                    || metadata.preposition;
                return (0..3).any(|p| m.verb.has_person(p))
                    && word.first().is_some_and(|c| c.is_lowercase())
                    && m.noun.is_empty()
                    && m.adjective.is_empty()
                    && !other
                    && !NOT_IMPERATIVES.contains(&text.as_str());
            }
            if !BEFORE_VERB.contains(&text.as_str()) {
                return false;
            }
        }
        false
    }

    /// The first verb after the name, before any punctuation, is in the second person only.
    fn second_person_follows(&self, document: &Document, rest: &[&Token]) -> bool {
        for token in rest {
            if !matches!(token.kind, TokenKind::Word(_)) {
                return false;
            }
            let word = document.get_span_content(&token.span);
            let text: String = word.iter().collect();
            if YOU.contains(&text.as_str()) {
                return false;
            }
            if IRREGULAR_IMPERATIVES.contains(&text.to_lowercase().as_str()) {
                return true;
            }
            if self.is_verb(word) {
                let Some(metadata) = self.dictionary.get_word_metadata(word) else {
                    return false;
                };
                let m = crate::morphology::of(&metadata);
                let other = metadata.noun.is_some()
                    || metadata.adjective.is_some()
                    || metadata.adverb.is_some()
                    || metadata.pronoun.is_some()
                    || metadata.determiner.is_some()
                    || metadata.conjunction.is_some()
                    || metadata.preposition;
                return m.verb.only_person(crate::morphology::SECOND)
                    && m.noun.is_empty()
                    && m.adjective.is_empty()
                    && !other
                    && !NOT_IMPERATIVES.contains(&text.to_lowercase().as_str());
            }
            if !BEFORE_VERB.contains(&text.to_lowercase().as_str()) {
                return false;
            }
        }
        false
    }
}

impl<T: Dictionary> Linter for SlovakVocativeComma<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let mut lints = Vec::new();

        for paragraph in document.iter_paragraphs() {
            for sentence in paragraph.iter_sentences() {
                let words: Vec<&Token> =
                    sentence.iter().filter(|t| !is_blank(document, t)).collect();
                let text =
                    |t: &Token| -> String { document.get_span_content(&t.span).iter().collect() };

                // Where the name may start: at the start, or after a greeting (and its comma).
                let mut start = 0;
                let mut after_greeting = false;
                let mut greeting_comma = false;
                for greeting in GREETINGS {
                    if words.len() > greeting.len()
                        && greeting.iter().zip(&words).all(|(g, t)| text(t) == *g)
                    {
                        start = greeting.len();
                        after_greeting = true;
                        if words[start].kind.is_comma() {
                            start += 1;
                            greeting_comma = true;
                        }
                        break;
                    }
                }

                // Where else a name may address someone: right after a comma inside the
                // sentence (`Neboj sa, Malka, ja ti neublížim`; VIII.2.4.1 item 2).
                let mut starts = vec![(start, after_greeting)];
                for i in start + 1..words.len() {
                    if words[i - 1].kind.is_comma() {
                        starts.push((i, false));
                    }
                }
                for (start, after_greeting) in starts {
                    // The name: an optional adjective (`Milý`), the head, then capitalized words.
                    let is_word = |i: usize| {
                        words
                            .get(i)
                            .is_some_and(|t| matches!(t.kind, TokenKind::Word(_)))
                    };
                    let mut head = start;
                    if is_word(head) && is_word(head + 1) {
                        let first = document.get_span_content(&words[head].span);
                        let first: String = first.iter().collect();
                        if ADDRESS_ADJECTIVES.contains(&first.to_lowercase().as_str()) {
                            head += 1;
                        }
                    }
                    if !is_word(head) {
                        continue;
                    }
                    let head_word = document.get_span_content(&words[head].span);
                    // A feminine or neuter noun counts only with an imperative after it.
                    let needs_imperative = start == 0
                        && head == 0
                        && !self.is_addressee(head_word, after_greeting || head > start)
                        && self.is_feminine_or_neuter_noun(head_word);
                    if !needs_imperative
                        && !self.is_addressee(head_word, after_greeting || head > start)
                    {
                        continue;
                    }
                    let mut end = head;
                    while is_word(end + 1) {
                        let next = document.get_span_content(&words[end + 1].span);
                        if self.is_name(next) && !self.is_verb(next) {
                            end += 1;
                        } else {
                            break;
                        }
                    }
                    let Some(after) = words.get(end + 1) else {
                        continue;
                    };
                    // Right after a greeting and its comma a name or a title addresses someone
                    // whatever the person of the verb (`Dobrý deň, pán Novák posielam`).
                    let head_text: String = head_word.iter().collect();
                    let any_person = after_greeting
                        && greeting_comma
                        && (self.is_name(head_word)
                            || TITLES.contains(&head_text.to_lowercase().as_str()));
                    let verb_follows = if any_person {
                        self.finite_verb_follows(document, &words[end + 1..])
                    } else {
                        self.second_person_follows(document, &words[end + 1..])
                    };
                    if !matches!(after.kind, TokenKind::Word(_))
                        || JOINING.contains(&text(after).as_str())
                        || !verb_follows
                        || (needs_imperative
                            && !self.imperative_follows(document, &words[end + 1..]))
                    {
                        continue;
                    }
                    lints.push(lint(
                        words[end].span,
                        LintKind::Punctuation,
                        self.language
                            .pick(
                                "Oslovenie sa oddeľuje čiarkou aj za ním.",
                                "Slovak sets off a name that addresses someone with a comma after it too.",
                            )
                            .to_owned(),
                        Suggestion::InsertAfter(vec![',']),
                    ));
                }
            }
        }

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá chýbajúcu čiarku za oslovením, keď veta pokračuje, napríklad Peter, poď sem.",
            "Checks for a comma after a name that addresses someone, as in Peter, poď sem",
        )
    }
}

pub struct SlovakDash<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> SlovakDash<T> {
    pub fn in_language(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    fn range_message(&self, fixed: &str) -> String {
        match self.language {
            MessageLanguage::Slovak => {
                format!("V rozsahu sa píše pomlčka s medzerami, nie spojovník: „{fixed}“.")
            }
            MessageLanguage::English => {
                format!("Slovak writes a range with a dash and spaces, not a hyphen: “{fixed}”.")
            }
        }
    }
}

/// A range of years with the hyphen at `hyphen`, `1990-1992`: two numbers from 1000 to 2099, the
/// second one greater. Other numbers with a hyphen are too often a code, a score or a telephone
/// number, and a longer chain (`EN 1992-1-1`, `2025-2026-12`), a path or a file name is not a range.
fn year_range(source: &[char], hyphen: usize) -> Option<Span<char>> {
    let (start, end) = (hyphen.checked_sub(4)?, hyphen + 5);
    let year = |digits: &[char]| -> Option<u32> {
        let text: String = digits.iter().collect();
        text.parse().ok().filter(|y| (1000..2100).contains(y))
    };
    if year(source.get(start..hyphen)?)? >= year(source.get(hyphen + 1..end)?)? {
        return None;
    }
    let before = start.checked_sub(1).map(|b| source[b]);
    let further = start.checked_sub(2).map(|b| source[b]);
    let starts = match before {
        None => true,
        // `r.1948-1960`, but not `12.1948-1960`.
        Some('.') => further.is_some_and(char::is_alphabetic),
        // `02 1234-1567`
        Some(c) if is_space(c) => !further.is_some_and(|c| c.is_ascii_digit()),
        Some(c) => c.is_whitespace() || "([„“\"'‚".contains(c),
    };
    let next = source.get(end);
    let ends = match next {
        None => true,
        // `2014-2020.pdf`, `1200-1500,50`
        Some('.' | ',') => !source.get(end + 1).is_some_and(|c| c.is_alphanumeric()),
        Some(c) => c.is_whitespace() || ";:!?)]“”\"'…".contains(*c),
    };
    (starts && ends).then_some(Span::new(start, end))
}

/// Can `c` end the text before a dash: a word, a number, or a closing mark after one?
fn may_precede_dash(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '.' | ')' | '“' | '"' | '\'' | '%' | '°')
}

/// Can `c` start the text after a dash?
fn may_follow_dash(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '(' | '„' | '"' | '§')
}

impl<T: Dictionary> Linter for SlovakDash<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let mut lints = Vec::new();
        let mut foreign = None;

        for i in 2..source.len().saturating_sub(2) {
            if source[i] == '-'
                && let Some(span) = year_range(source, i)
            {
                let foreign =
                    foreign.get_or_insert_with(|| foreign_sentences(&self.dictionary, document));
                if !foreign.iter().any(|s| s.start <= i && i < s.end) {
                    let (from, to) = (&source[span.start..i], &source[i + 1..span.end]);
                    let fixed: String = from.iter().chain(&[' ', '–', ' ']).chain(to).collect();
                    lints.push(lint(
                        span,
                        LintKind::Formatting,
                        self.range_message(&fixed),
                        replace(&fixed),
                    ));
                }
                continue;
            }
            // `slovo - slovo`: one space on each side, text on the same line before and after.
            // A hyphen at the start of a line (a list item), with a space on one side only (a
            // heading `LONDÝN -`) or next to another hyphen (`--`, `- -`) is something else.
            if source[i] == '-'
                && is_space(source[i - 1])
                && is_space(source[i + 1])
                && may_precede_dash(source[i - 2])
                && may_follow_dash(source[i + 2])
            {
                // Between two numbers the hyphen is either a range (`10 – 15`) or a subtraction
                // (`10 − 4`); only the meaning tells them apart, so offer both. The two signs look almost the
                // same in a list of suggestions, so the message says which one is which.
                if source[i - 2].is_ascii_digit() && source[i + 2].is_ascii_digit() {
                    let mut l = lint(
                        Span::new(i, i + 1),
                        LintKind::Formatting,
                        self.language
                            .pick(
                                "Medzi číslami sa nepíše spojovník. Prvý návrh je pomlčka „–“ pre rozsah (10 – 15), druhý je znamienko mínus „−“ pre odčítanie (10 − 4).",
                                "Slovak writes no hyphen between numbers. The first suggestion is the dash “–” for a range (10 – 15), the second is the minus sign “−” for a subtraction (10 − 4).",
                            )
                            .to_owned(),
                        replace("–"),
                    );
                    l.suggestions.push(replace("−"));
                    lints.push(l);
                    continue;
                }
                lints.push(lint(
                    Span::new(i, i + 1),
                    LintKind::Formatting,
                    self.language
                        .pick(
                            "Medzi slovami oddelenými medzerami sa píše pomlčka „–“, nie spojovník.",
                            "Between words set apart by spaces, Slovak writes a dash “–”, not a hyphen.",
                        )
                        .to_owned(),
                    replace("–"),
                ));
            }
        }

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá spojovník s medzerami, napríklad Praha - Brno, a v rozsahu rokov 1990-1992, kde sa píše pomlčka.",
            "Checks for a hyphen with spaces, as in Praha - Brno, and in a range of years, 1990-1992, where Slovak writes a dash",
        )
    }
}

#[cfg(test)]
mod tests {
    use harper_core::Document;
    use harper_core::linting::{Linter, Suggestion};

    use super::*;
    use crate::parsers::PlainSlovak;
    use crate::spell::slovak_dictionary;

    /// The flagged text and the replacement (`-` for a removal, `+,` for an inserted comma).
    fn run(rule: &mut impl Linter, text: &str) -> Vec<(String, String)> {
        let dictionary = slovak_dictionary();
        let document = Document::new(text, &PlainSlovak, &*dictionary);
        rule.lint(&document)
            .into_iter()
            .map(|lint| {
                let flagged = document.get_span_content(&lint.span).iter().collect();
                let fix = match &lint.suggestions[0] {
                    Suggestion::ReplaceWith(c) => c.iter().collect(),
                    Suggestion::Remove => "-".to_owned(),
                    Suggestion::InsertAfter(c) => format!("+{}", c.iter().collect::<String>()),
                };
                (flagged, fix)
            })
            .collect()
    }

    fn pair(a: &str, b: &str) -> (String, String) {
        (a.to_owned(), b.to_owned())
    }

    const SK: MessageLanguage = MessageLanguage::Slovak;

    #[test]
    fn hyphen_with_spaces_becomes_a_dash() {
        let mut r = SlovakDash::in_language(slovak_dictionary(), SK);
        assert_eq!(
            run(&mut r, "Vlak ide na trase Košice - Žilina - Praha."),
            vec![pair("-", "–"), pair("-", "–")]
        );
        assert_eq!(run(&mut r, "Otvorené 8 - 16 hod."), vec![pair("-", "–")]);
        assert_eq!(
            run(&mut r, "Hrali Slovan - Trenčín (2 - 1)."),
            vec![pair("-", "–"), pair("-", "–")]
        );
        // A no-break space on one side.
        assert_eq!(
            run(&mut r, "Bratislava\u{a0}- Viedeň"),
            vec![pair("-", "–")]
        );
    }

    #[test]
    fn range_of_years() {
        let mut r = SlovakDash::in_language(slovak_dictionary(), SK);
        for (text, written, fixed) in [
            ("Žil tam v rokoch 1990-1992.", "1990-1992", "1990 – 1992"),
            ("Maliar (1838-1883) tam žil.", "1838-1883", "1838 – 1883"),
            ("Eurofondy 2014-2020, vraj.", "2014-2020", "2014 – 2020"),
            ("Bol tam v r.1948-1960.", "1948-1960", "1948 – 1960"),
            ("1405-1408", "1405-1408", "1405 – 1408"),
        ] {
            assert_eq!(run(&mut r, text), vec![pair(written, fixed)], "{text}");
        }
        for text in [
            "Žil tam v rokoch 1990 – 1992 a 1995–1997.",
            "Norma EN 1992-1-1 a kód 2025-2026-12.",
            "Zmluva OFZ-1234-2026 a 1234/2015-2026.",
            "Súbor sprava_2014-2020 a plan 2014-2020.pdf.",
            "Volajte 02 1234-1567 alebo 5555-6666.",
            "Skóre 10-15 a sezóna 2006-07.",
            "Dátum 12.1948-1960 a rok 1992-1990.",
            "The programme for the years 2014-2020 is over.",
        ] {
            assert_eq!(run(&mut r, text), vec![], "{text}");
        }
    }

    #[test]
    fn hyphen_between_numbers_may_also_be_a_minus() {
        let dictionary = slovak_dictionary();
        let mut r = SlovakDash::in_language(slovak_dictionary(), SK);
        for (text, flagged) in [("10 - 4 = 6.", 3), ("Cena je 10 - 15 eur.", 11)] {
            let document = Document::new(text, &PlainSlovak, &*dictionary);
            let lints = r.lint(&document);
            assert_eq!(lints.len(), 1, "{text}");
            assert_eq!(lints[0].span.start, flagged, "{text}");
            assert_eq!(
                lints[0].suggestions,
                vec![replace("–"), replace("−")],
                "{text}"
            );
            assert!(lints[0].message.contains("mínus"), "{text}");
        }
        // Between words only the dash.
        let document = Document::new("Praha - Brno", &PlainSlovak, &*dictionary);
        let lints = r.lint(&document);
        assert_eq!(lints[0].suggestions, vec![replace("–")]);
        assert!(!lints[0].message.contains("mínus"));
    }

    #[test]
    fn the_message_between_numbers_names_the_suggestions_in_their_order() {
        // sk-spell/harper-sk#125: the two signs look almost the same in a list of suggestions.
        let dictionary = slovak_dictionary();
        let document = Document::new("10 - 4 = 6.", &PlainSlovak, &*dictionary);
        for (language, first, second) in [
            (
                SK,
                "Prvý návrh je pomlčka „–“",
                "druhý je znamienko mínus „−“",
            ),
            (
                MessageLanguage::English,
                "The first suggestion is the dash “–”",
                "the second is the minus sign “−”",
            ),
        ] {
            let lints = SlovakDash::in_language(slovak_dictionary(), language).lint(&document);
            assert_eq!(lints[0].suggestions, vec![replace("–"), replace("−")]);
            let message = &lints[0].message;
            assert!(message.contains(first), "{message}");
            assert!(message.contains(second), "{message}");
        }
    }

    #[test]
    fn hyphen_that_is_not_a_dash_is_left_alone() {
        let mut r = SlovakDash::in_language(slovak_dictionary(), SK);
        for text in [
            "Stanica Štrba-Tatry a rozsah 10-15.",
            "Nákup:\n- chlieb\n- mlieko",
            "  - odrážka v zozname",
            "SPRÁVY -\nDnes sa nič nestalo.",
            "Teplota klesla na -5 stupňov.",
            "Oddeľovač --- a - - nič.",
            "Už to je – s pomlčkou – správne.",
        ] {
            assert!(
                run(&mut r, text).is_empty(),
                "{text}: {:?}",
                run(&mut r, text)
            );
        }
    }

    /// Rich text editors (Thunderbird) store the second of two spaces as a no-break space
    /// (sk-spell/harper-sk#59).
    #[test]
    fn no_break_space() {
        let mut r = SlovakSpacing::in_language(SK);
        assert_eq!(
            run(&mut r, "Toto je\u{a0} veta."),
            vec![pair("\u{a0} ", " ")]
        );
        assert_eq!(
            run(&mut r, "Toto je \u{a0}veta."),
            vec![pair(" \u{a0}", " ")]
        );
        assert_eq!(
            run(&mut r, "Toto je\u{a0}\u{a0}veta."),
            vec![pair("\u{a0}\u{a0}", " ")]
        );
        // One no-break space is how `5 kg` and `§ 12` should be written.
        assert!(run(&mut r, "Kúpil 5\u{a0}kg a podľa §\u{a0}12 aj viac.").is_empty());
        assert!(run(&mut r, "Prišiel\u{a0}, ale odišiel.").is_empty());

        let mut g = SlovakGreetingComma::in_language(SK);
        for text in [
            "Kúpil 5kg.\u{a0} Ahoj Peter, ako sa máš?",
            "Kúpil chlieb.\u{a0} Ahoj Peter, ako sa máš?",
            "\u{a0}Ahoj Peter, ako sa máš?",
        ] {
            assert_eq!(run(&mut g, text), vec![pair("Ahoj", "+,")], "{text:?}");
        }

        let dictionary = slovak_dictionary();
        let mut s = SlovakSentenceStart::in_language(dictionary, SK);
        assert_eq!(
            run(&mut s, "Prišiel domov.\u{a0} potom odišiel."),
            vec![pair("potom", "Potom")]
        );
    }

    #[test]
    fn spacing() {
        let mut r = SlovakSpacing::in_language(SK);
        assert_eq!(run(&mut r, "Prišiel  domov."), vec![pair("  ", " ")]);
        assert_eq!(
            run(&mut r, "Prišiel , ale odišiel ."),
            vec![pair(" ", "-"), pair(" ", "-")]
        );
        assert_eq!(
            run(&mut r, "Jablká,hrušky a slivky."),
            vec![pair(",", ", ")]
        );
        for text in [
            "Prišiel domov, ale odišiel.",
            "Cena je 3,5 eura a 1 000 kusov.",
            "Napísal :) a odišiel.",
            "Používa .NET a beží o 5 .",
            "Zoznam:\n  prvý riadok",
        ] {
            assert_eq!(run(&mut r, text), vec![], "{text}");
        }
    }

    #[test]
    fn sentence_start() {
        let mut r = SlovakSentenceStart::in_language(slovak_dictionary(), SK);
        assert_eq!(
            run(&mut r, "Prišiel. potom odišiel."),
            vec![pair("potom", "Potom")]
        );
        assert_eq!(
            run(&mut r, "prišiel domov."),
            vec![pair("prišiel", "Prišiel")]
        );
        // An exclamation mark after a small or capital-only word ends the sentence.
        assert_eq!(
            run(&mut r, "Je to sestra! lavecka nedala výpoveď."),
            vec![pair("lavecka", "Lavecka")]
        );
        assert_eq!(
            run(&mut r, "ALE U VŠETKÝCH! nie tento bordel."),
            vec![pair("nie", "Nie")]
        );
        // A joining word before a small letter, and a lone known word, still start sentences.
        assert_eq!(run(&mut r, "Toto nie. a idem."), vec![pair("a", "A")]);
        assert_eq!(run(&mut r, "Kde? v izbe."), vec![pair("v", "V")]);
        assert_eq!(run(&mut r, "Dakujem! ide to."), vec![pair("ide", "Ide")]);
        // A paragraph after one that ended a sentence starts a new one.
        assert_eq!(
            run(&mut r, "Prišiel domov.\n\nposielam faktúru."),
            vec![pair("posielam", "Posielam")]
        );
        // So does the text after a greeting with an exclamation mark.
        for text in [
            "Ahoj, Peter!\n\nposielam faktúru na schválenie.",
            "Ahoj, Peter!\nposielam faktúru na schválenie.",
            "Vážený pán Novák!\nposielam faktúru na schválenie.",
            "Dobrý deň, Jana! posielam faktúru na schválenie.",
        ] {
            assert_eq!(
                run(&mut r, text),
                vec![pair("posielam", "Posielam")],
                "{text}"
            );
        }
        // The first word of a longer text is checked when more paragraphs show that it is whole.
        assert_eq!(
            run(
                &mut r,
                "posielam vám faktúru za november, prosím o jej schválenie do piatka.\n\nPeter"
            ),
            vec![pair("posielam", "Posielam")]
        );
        for text in [
            "Prišiel. Potom odišiel.",
            "Kúpil napr. jablká a hrušky.",
            "Bolo to 8. novembra.",
            "Má nový iPhone. iPhone je drahý.",
            "Stránka www.sme.sk je známa.",
            "Zdroj: www.cnet.com a www.telegraph.co.uk.",
            "Milan V. bol obvinený.",
            "Cesty I. a II. triedy.",
            "Za vlády Menelika II. porazil Talianov.",
            "Bedrová jama (lat. fossa iliaca).",
            "Firma Ferostav, spol. s r. o. sa rozrástla.",
            "Dňa 28. marca prišiel.",
            "Najhľadanejšie výrazy na Yahoo! za rok 2011.",
            "Systém Joomla! nasadíte všade.",
            "Platí to aj pre tzv. a tzn. skratky, max. dve.",
            "Údaje z portálu electproject.org. vyplýva z nich, že áno.",
            "Pop (2008). s. 297.",
            "Vypovedali o tom nápisy ako Nie násiliu! a Už žiadne mučenie!",
            "Perrie, M. The Time of Troubles (1613). in K. Novák (ed.).",
            "Použite hrubší záves. l Na zvýšenie účinnosti vložte fóliu.",
            "Stojí pri Bazilike. sv. Mikuláša je zasvätená.",
            "A to je kto? vtipkoval Sagan a odišiel.",
            "Relácia Ako ďalej, pán premiér? sa vysielala pred voľbami.",
            "Biely zahral Dd4! a čierny získa výhodu.",
            "Dobrý deň,\n\nposielam faktúru na schválenie.",
            "Ahoj Peter,\n\nv týždni budem na ceste.",
            "Ahoj, Peter,\nv týždni budem na ceste.",
            // The paragraph after the greeting, sent on its own.
            "posielam vám faktúru za november, prosím o jej schválenie do piatka.",
            "posielam vám faktúru za november, prosím o jej schválenie do piatka.\n\n",
            "Pripravil tento príkaz:\n\nupdate tabulka set a = 1",
            "Dohodli sme sa. p. Novák to vybaví.",
            "Pozri súbor. moj-subor-v2 je hotový.",
            "Dve možnosti.\n\na) prídem v stredu.",
        ] {
            assert_eq!(run(&mut r, text), vec![], "{text}");
        }
    }

    #[test]
    fn straight_quotes() {
        let mut r = SlovakStraightQuotes::in_language(SK);
        assert_eq!(
            run(&mut r, "Povedal \"áno\" a odišiel."),
            vec![pair("\"", "„"), pair("\"", "“")]
        );
        assert_eq!(run(&mut r, "Povedal „áno“ a odišiel."), vec![]);
    }

    #[test]
    fn quotation_marks() {
        let mut r = SlovakQuotationMarks::in_language(slovak_dictionary(), SK);
        let opening = |c| pair(c, "„");
        let closing = |c| pair(c, "“");
        for (text, found) in [
            ("Povedal “áno” a odišiel.", vec![opening("“"), closing("”")]),
            ("Povedal „áno” a odišiel.", vec![closing("”")]),
            ("Povedal „áno\" a odišiel.", vec![closing("\"")]),
            ("Povedal “áno“ a odišiel.", vec![opening("“")]),
            ("Povedal ”áno” a odišiel.", vec![opening("”"), closing("”")]),
            ("Povedal \"áno“ a odišiel.", vec![opening("\"")]),
            (
                "Povedal “áno\" a odišiel.",
                vec![opening("“"), closing("\"")],
            ),
            ("Povedal „áno„ a odišiel.", vec![closing("„")]),
            // Next to brackets, punctuation and an ending.
            ("Kniha („Zima”) je tu.", vec![closing("”")]),
            (
                "„Volala mama,” hlási Jana. „Už idem!”",
                vec![closing("”"); 2],
            ),
            // Over two sentences.
            ("„Prídem zajtra. Počkaj ma” povedal.", vec![closing("”")]),
            // Inches do not end the quoted words.
            ("Písal „mám 24\" monitor” a odišiel.", vec![closing("”")]),
            ("Vraj „od roku 1990\" tam býva.", vec![closing("\"")]),
        ] {
            assert_eq!(run(&mut r, text), found, "{text}");
        }
        for text in [
            "Povedal „áno“ a odišiel.",
            "„Volala mama,“ hlási Jana, „vraj ‚kúp chlieb‘ a zložila.“",
            // Two straight marks are the matter of another rule.
            "Povedal \"áno\" a odišiel.",
            // One mark only: a sentence cut out of a longer quotation.
            "Prídeme až zajtra,” povedal.",
            "„Prídeme až zajtra. Počkajte nás.",
            "Písal „mám 24\" monitor“ a odišiel.",
            "Dostal 24\" monitor a 27\" televízor.",
            "Kniha »Zima« a kniha «Leto».",
            "Znaky „ ” a “ ” a „”.",
            // The pair does not reach over a paragraph.
            "Napísal „toto.\n\nA potom odišiel” domov.",
            "He said that “this is the way” and he left.",
        ] {
            assert_eq!(run(&mut r, text), vec![], "{text}");
        }
    }

    #[test]
    fn number_unit() {
        let mut r = SlovakNumberUnit::in_language(slovak_dictionary(), SK);
        assert_eq!(run(&mut r, "Rast bol 11%."), vec![pair("11%", "11 %")]);
        assert_eq!(run(&mut r, "Vonku je 12°C."), vec![pair("12°C", "12 °C")]);
        assert_eq!(
            run(&mut r, "Frekvencia 500MHz."),
            vec![pair("500MHz", "500 MHz")]
        );
        assert_eq!(run(&mut r, "Podľa §12 zákona."), vec![pair("§", "§ ")]);
        assert_eq!(
            run(&mut r, "Prešiel 2,5km pešo."),
            vec![pair("2,5km", "2,5 km")]
        );
        assert_eq!(
            run(&mut r, "Je to 20%-ný podiel."),
            vec![pair("20%", "20 %")]
        );
        assert_eq!(run(&mut r, "Obsah 3‰-ný."), vec![pair("3‰", "3 ‰")]);
        for (text, written, fixed) in [
            ("Cena je 100€ za kus.", "100€", "100 €"),
            ("Stojí to 2,50€.", "2,50€", "2,50 €"),
            ("Vyjde to na 30 000€ ročne.", "30 000€", "30 000 €"),
            ("Dlh je 1 250 000,50€.", "1 250 000,50€", "1 250 000,50 €"),
            ("Zaplatil 28€/m2.", "28€", "28 €"),
            ("Dostal 50-80€ mesačne.", "80€", "80 €"),
            ("Dostal 500EUR a 20 bonusov.", "500EUR", "500 EUR"),
            ("Lístok za 10eur kúpil.", "10eur", "10 eur"),
            ("Pivo za 45Kč.", "45Kč", "45 Kč"),
            // Not a group of the number: a year has four digits.
            ("V roku 2005 100€ stačilo.", "100€", "100 €"),
        ] {
            assert_eq!(run(&mut r, text), vec![pair(written, fixed)], "{text}");
        }
        for text in [
            "Cena je 100 € za kus, teda 30 000 € ročne.",
            "Dlh je 3500,- EUR a 5europalet.",
            "Rast bol 11 % a 20 %-ný podiel.",
            "Trasa 5km-ová.",
            "Model A4 a cesta D1 a 3D tlač.",
            "Volal 5x a mal 4G sieť.",
            "Podľa § 12 zákona.",
            // An English sentence inside a Slovak text.
            "The price is 5% more or less in the owner's option.",
        ] {
            assert_eq!(run(&mut r, text), vec![], "{text}");
        }
    }

    #[test]
    fn decimal_comma() {
        let mut r = SlovakDecimalComma::in_language(slovak_dictionary(), SK);
        for (text, written, fixed) in [
            ("Prešiel 3.5 km pešo.", "3.5", "3,5"),
            ("Rast bol 2.75% za rok.", "2.75", "2,75"),
            ("Kaviareň pýta 1.80€ za šálku.", "1.80", "1,80"),
            ("Vonku je -2.5 °C.", "2.5", "2,5"),
            ("Obsah je 0.125 % hmotnosti.", "0.125", "0,125"),
            ("Predali 1.2 milióna kusov.", "1.2", "1,2"),
            ("Zaplatil 6 223.20 € vopred.", "6 223.20", "6 223,20"),
            ("Motor (2.3 l) je nový.", "2.3", "2,3"),
            ("Dostal $34.9 miliardy.", "34.9", "34,9"),
            ("Rúrka má 12.7\u{a0}mm.", "12.7", "12,7"),
        ] {
            assert_eq!(run(&mut r, text), vec![pair(written, fixed)], "{text}");
        }
        for text in ["Podiel 1.5 – 2.5 % stačí.", "Podiel 1.5-2.5% stačí."] {
            assert_eq!(
                run(&mut r, text),
                vec![pair("1.5", "1,5"), pair("2.5", "2,5")],
                "{text}"
            );
        }
        for text in [
            "Prešiel 3,5 km pešo.",
            // Thousands.
            "Škoda je 300.000 eur a 1.250.000 €.",
            // Times and dates.
            "Začíname o 19.00 hod. a končíme o 22.30 h.",
            "Prišiel 12.5. s otcom a 24.12 mal voľno.",
            "Norma 802.11g a verzia v2.5 MB.",
            "Kód MS-2.5 mm a bod 1.2.3 m.",
            "Bolo to 2.5 t. j. málo.",
            "Kapitola 3.5 hovorí o cene.",
            "The price is 5.5 % of the total and it will be paid.",
        ] {
            assert_eq!(run(&mut r, text), vec![], "{text}");
        }
    }

    #[test]
    fn thousands_space() {
        let mut r = SlovakThousandsSpace::in_language(slovak_dictionary(), SK);
        for (text, written, fixed) in [
            ("Oprava stála 300.000 eur.", "300.000", "300 000"),
            ("Dom kúpil za 85.500€ vlani.", "85.500", "85 500"),
            ("Pokuta je 2.000 € ročne.", "2.000", "2 000"),
            ("Prišlo 82.919 divákov.", "82.919", "82 919"),
            ("Zápas sledovalo 3.245 ľudí.", "3.245", "3 245"),
            ("Pribudlo 11.742 nových bytov.", "11.742", "11 742"),
            ("Pomohli 14.393 rodinám.", "14.393", "14 393"),
            ("Evidujú 17.172 úmrtí.", "17.172", "17 172"),
            ("Predali 65.800 áut.", "65.800", "65 800"),
            ("Zaplatil 1.977,80 eura.", "1.977,80", "1 977,80"),
            ("Cena: 3.000,- Sk", "3.000", "3 000"),
            ("Spolu je to 1.206.072 testov.", "1.206.072", "1 206 072"),
            ("Najazdil 20.000 km za rok.", "20.000", "20 000"),
            ("Mesto má (430.000 obyvateľov).", "430.000", "430 000"),
        ] {
            assert_eq!(run(&mut r, text), vec![pair(written, fixed)], "{text}");
        }
        for text in [
            "Oprava stojí 50.000 až 70.000 eur.",
            "Oprava stojí 50.000-70.000 eur.",
            "Oprava stojí 50.000 – 70.000 €.",
        ] {
            assert_eq!(
                run(&mut r, text),
                vec![pair("50.000", "50 000"), pair("70.000", "70 000")],
                "{text}"
            );
        }
        for text in [
            "Oprava stála 300 000 eur.",
            // Types and codes.
            "Rušeň 372.007 sa pokazil.",
            "Rušne 380.007 a 380.008, obe modré, stoja.",
            "Rušeň 381.002 Českých dráh stojí.",
            "Kód A12.345 kusov a verzia v12.345 kusov.",
            "Volajte 905.123.456 alebo 192.168.100.200 hneď.",
            "Nainštalovali verziu 23.100.123.",
            // Decimal numbers.
            "Liter stojí 1.459 € alebo 1.459 eura, teda 43.956 koruny.",
            "Skončil s časom 58.123 sekúnd a ziskom 66.692 percent.",
            "Váha ukázala 25.340 t a 25.000 t.",
            "Obsah je 0.125 litra.",
            "It will cost 300.000 eur and that is the price.",
        ] {
            assert_eq!(run(&mut r, text), vec![], "{text}");
        }
    }

    #[test]
    fn ordinal_space() {
        let mut r = SlovakOrdinalSpace::in_language(slovak_dictionary(), SK);
        for (text, written, fixed) in [
            ("Hrad je zo 14.storočia.", "14.storočia", "14. storočia"),
            ("Prídem 27.septembra ráno.", "27.septembra", "27. septembra"),
            ("Skončili na 5.mieste, vraj.", "5.mieste", "5. mieste"),
            ("Koncert (2.časť) sa začína.", "2.časť", "2. časť"),
            ("Prídem 18.12.večer.", "12.večer", "12. večer"),
            ("Súťaž pre 1.-3.ročník.", "3.ročník", "3. ročník"),
            ("Stretneme sa 7.Januára.", "7.Januára", "7. Januára"),
        ] {
            assert_eq!(run(&mut r, text), vec![pair(written, fixed)], "{text}");
        }
        for text in [
            "Hrad je zo 14. storočia.",
            "Stránka 24.sk a portál 360.info.",
            "Súbor 1.doc a obrázok foto2.mesto.jpg.",
            "Trieda 8.A a písmeno 1.a zákona.",
            "V 70.tych rokoch a 3.krát.",
            "Čakal 15.min pred dverami.",
            "Bolo to v roku 2005.potom odišiel.",
            "Verzia v2.nová a adresa mesto.sk/2.časť/obsah.",
            "This is the 2.rad of our price list.",
        ] {
            assert_eq!(run(&mut r, text), vec![], "{text}");
        }
    }

    #[test]
    fn date_space() {
        let mut r = SlovakDateSpace::in_language(slovak_dictionary(), SK);
        for (text, written, fixed) in [
            ("Stretneme sa 1.5.2026 ráno.", "1.5.2026", "1. 5. 2026"),
            ("Platí od 01.05.2026.", "01.05.2026", "01. 05. 2026"),
            ("Platí od 1. 5.2026, vraj.", "1. 5.2026", "1. 5. 2026"),
            ("Platí od 1.5. 2026 (streda).", "1.5. 2026", "1. 5. 2026"),
            (
                "Narodil sa v meste (31.12.1987).",
                "31.12.1987",
                "31. 12. 1987",
            ),
            (
                "Platí do 1.\u{a0}5.2026.",
                "1.\u{a0}5.2026",
                "1.\u{a0}5. 2026",
            ),
        ] {
            assert_eq!(run(&mut r, text), vec![pair(written, fixed)], "{text}");
        }
        assert_eq!(
            run(&mut r, "Výstava potrvá 1.5.2026-3.6.2026 denne."),
            vec![
                pair("1.5.2026", "1. 5. 2026"),
                pair("3.6.2026", "3. 6. 2026")
            ]
        );
        for text in [
            "Stretneme sa 1. 5. 2026 ráno.",
            "Stretneme sa 1. mája 2026 ráno.",
            // Without a year it can be a chapter.
            "Opísané je to v časti 4.2. a 1.5. nižšie.",
            "Verzia 1.5.202 a verzia 1.13.2026 nestačia.",
            "Adresa 10.1.5.2026 a kód v1.5.2026 nefungujú.",
            "Súbor 1.5.2026.pdf a číslo 1.5.2026/2 chýbajú.",
            "Pokazil sa rozvod 0.5.2026 a 32.5.2026 včera.",
            "The meeting will take place on 1.5.2026 in the town.",
        ] {
            assert_eq!(run(&mut r, text), vec![], "{text}");
        }
    }

    #[test]
    fn time_point() {
        let mut r = SlovakTimePoint::in_language(slovak_dictionary(), SK);
        for (text, written, fixed) in [
            ("Porada bude o 15:30 hod.", "15:30", "15.30"),
            ("O 7:45 otvoria bránu.", "7:45", "7.45"),
            ("Vlak mešká, príde po 09:05.", "09:05", "09.05"),
            ("Príď pred\u{a0}18:00, prosím.", "18:00", "18.00"),
            ("Obchod zatvoria do 24:00.", "24:00", "24.00"),
            ("Stretneme sa zajtra 15:30h pri fontáne.", "15:30", "15.30"),
            ("Začiatok je v piatok 17:15 h.", "17:15", "17.15"),
            ("Plán na stredu (od 8:20): upratať.", "8:20", "8.20"),
        ] {
            assert_eq!(run(&mut r, text), vec![pair(written, fixed)], "{text}");
        }
        for text in [
            "Máme otvorené od 8:00 do 16:00.",
            "Máme otvorené 8:00 – 16:00 hod.",
            "Máme otvorené od 8:00-16:00.",
            "Prehliadky sú o 8:00 a 16:00.",
        ] {
            assert_eq!(
                run(&mut r, text),
                vec![pair("8:00", "8.00"), pair("16:00", "16.00")],
                "{text}"
            );
        }
        for text in [
            "Porada bude o 15.30 hod.",
            // On its own the time keeps the colon.
            "07:45 h",
            "Odchod\n07:45 h; 12:10 hod.\nPríchod",
            "Príchod: 12:10",
            // Minutes and seconds, a time with seconds.
            "Brankár zaostal o 9:18 min za víťazom.",
            "Záznam sa začína o 10:15:42 a končí sa skoro.",
            "Domáci vyhrali 3:10 a zmiešali to v pomere 1:20.",
            "Prečítaj si Ján 3:16 ešte dnes.",
            "Pracuje do 25:00 alebo o 12:75, čo neexistuje.",
            "Na adrese o 10:30/a nič nie je.",
            "The meeting will start at 15:30 h in the town.",
        ] {
            assert_eq!(run(&mut r, text), vec![], "{text}");
        }
    }

    #[test]
    fn unit_full_stop() {
        let mut r = SlovakNumberUnit::in_language(slovak_dictionary(), SK);
        assert_eq!(run(&mut r, "Kúpil 15 kg. jabĺk."), vec![pair(".", "-")]);
        assert_eq!(
            run(&mut r, "Chata stojí vo výške 900 m. n. m. pod lesom."),
            vec![pair(".", "-")]
        );
        assert_eq!(run(&mut r, "Prišiel o 7:30 h. ráno."), vec![pair(".", "-")]);
        assert_eq!(
            run(&mut r, "Čakal 10 min. pred dverami."),
            vec![pair(".", "-")]
        );
        assert_eq!(
            run(&mut r, "Zjedol 2\u{a0}dl. polievky."),
            vec![pair(".", "-")]
        );
        // Written together: the space and the full stop are two findings.
        assert_eq!(
            run(&mut r, "Kúpil 5kg. múky."),
            vec![pair(".", "-"), pair("5kg", "5 kg")]
        );
        for text in [
            "Vážilo to 15 kg.",
            "Vážilo to 15 kg. Potom odišiel.",
            "Kúpil 15 kg jabĺk.",
            "Prišlo 5 t. j. päť ton.",
            "Bolo to 5 hod. pred koncom.",
            "Rozdiel 5 A. potom nič.",
            "Stál v rade 3. a potom 4. v poradí.",
            "Okres 2 m.n.m. bez medzier.",
        ] {
            assert_eq!(run(&mut r, text), vec![], "{text}");
        }
    }

    #[test]
    fn vocative_comma() {
        let mut r = SlovakVocativeComma::in_language(slovak_dictionary(), SK);
        for (text, name) in [
            ("Ahoj, Peter ako sa máš?", "Peter"),
            ("Peter poď sem.", "Peter"),
            ("Peter rob, čo chceš.", "Peter"),
            ("Jana prídeš zajtra?", "Jana"),
            ("Pán Novák prídete zajtra?", "Novák"),
            ("Milý Peter máš pravdu.", "Peter"),
            ("Chlapci robíte to dobre.", "Chlapci"),
            ("Ahoj, mama prídeš na obed?", "mama"),
            ("Už je neskoro, Peter poď domov.", "Peter"),
            ("Ak chceš, Jana príď zajtra.", "Jana"),
            ("Mama poď sem.", "Mama"),
            ("Sestra príď zajtra.", "Sestra"),
            // After a greeting and its comma, a name or a title with a verb in any person.
            ("Dobrý deň, pán Novák posielam zmluvu.", "Novák"),
            ("Ahoj, Janka posielam fotky.", "Janka"),
            (
                "Dobrý deň, pani Kováčová som rád, že ste prišli.",
                "Kováčová",
            ),
        ] {
            assert_eq!(run(&mut r, text), vec![pair(name, "+,")], "{text}");
        }
        // Without the first comma both are reported, each by its own rule.
        assert_eq!(
            run(&mut r, "Ahoj Peter ako sa máš?"),
            vec![pair("Peter", "+,")]
        );
        for text in [
            "Ahoj, Peter, ako sa máš?",
            "Peter, poď sem.",
            "Peter prišiel domov.",
            "Peter povedal, čo robíš.",
            "Peter vie že máš pravdu.",
            "Večer prídeš?",
            "Ráno máš čas?",
            "Potom prídeš?",
            "Dnes máš voľno.",
            "Ty máš pravdu.",
            "Peter a ty ste prišli.",
            "Peter a Jana prídete?",
            "Ahoj, dnes máš čas?",
            "Ahoj.",
            "Peter.",
            "Mama varí obed.",
            "Peter si to kúpil.",
            // Any person only for a name or a title right after a greeting and its comma.
            "Dobrý deň, faktúra je v prílohe.",
            "Dobrý deň pán Novák posielam zmluvu.",
            "Dobrý deň, pán Novák, posielam zmluvu.",
            "Dostupná buď vo verzii s pohonom 4x4.",
            "Peter to má proste ťažké.",
            "Ked sa mu dari, je to dobre.",
            // After a comma: the verb is in the third person, or the comma is there.
            "Keď prídeš, Peter ti otvorí.",
            // A feminine or neuter noun only with an imperative.
            "Ráno príď.",
            "Mama prídeš zajtra?",
            "Voda tečie.",
            "Vrecko vytiahnite až cez okraj.",
            "Fotky nechaj tak.",
            "Edícia Naši rodáci.",
            "Bolo to inak, vláda nič nežiadala.",
            "Už je neskoro, Peter, poď domov.",
            // After "a" the rule does not look (it would need a comma before the name too).
            "Prídem a Peter poď sem.",
        ] {
            assert_eq!(run(&mut r, text), vec![], "{text}");
        }
    }

    #[test]
    fn greeting_comma() {
        let mut r = SlovakGreetingComma::in_language(SK);
        assert_eq!(
            run(&mut r, "Ahoj Peter, ako sa máš?"),
            vec![pair("Ahoj", "+,")]
        );
        assert_eq!(run(&mut r, "Dobrý deň pán Novák."), vec![pair("deň", "+,")]);
        for text in [
            "Dobrý deň pani Nováková, posielam zmluvu.",
            "Dobrý deň Ing. Novák, ďakujem.",
            "Ahoj Peťo, kedy prídeš?",
            "Čau Jano!",
            "Dobrý večer kolegovia, posielam zápis.",
            "Dobré ráno Mária.",
            "Ahoj Mami, ako sa máš?",
        ] {
            assert_eq!(run(&mut r, text).len(), 1, "{text}");
        }
        for text in [
            "Ahoj, Peter, ako sa máš?",
            "Ahoj všetci.",
            "Dobrý deň, pán Novák.",
            "Vďaka Petrovi sme to stihli.",
            "Dobrý deň prajem.",
            "Dobrý deň Vám prajem, pán Novák.",
            "Dobrý deň, prajem pekný deň.",
            "Dobré ráno Vám všetkým.",
            "Ahoj, mami.",
            "Ahoj všetci, ahojte kolegovia.",
            "Dobrý deň,\n\nposielam prílohu.",
            "Dobrý deň.",
            "Zdravím Petra a Janu.",
            "Zdravím Vás.",
            "Dobrý večer želám.",
            "Čau, Jano.",
        ] {
            assert_eq!(run(&mut r, text), vec![], "{text}");
        }
    }
}
