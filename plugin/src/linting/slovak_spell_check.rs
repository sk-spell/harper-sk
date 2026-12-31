//! Slovak spell check.

use harper_core::linting::{Lint, LintKind, Linter, Suggestion};
use harper_core::spell::{
    Dictionary, EditKind, SuggestionHints, suggest_correct_spelling_with_hints,
};
use harper_core::{Document, Span, TokenStringExt};

use crate::messages::MessageLanguage;
use crate::parsers::is_abbreviation;
use crate::spell::frequency::frequency_class;
use crate::spell::slovak_suggestion_hints;

/// Flags words that are not in the Slovak dictionary and suggests corrections, ranked with the
/// hunspell-sk suggestion hints.
pub struct SlovakSpellCheck<T>
where
    T: Dictionary,
{
    dictionary: T,
    hints: &'static SuggestionHints,
    language: MessageLanguage,
}

impl<T: Dictionary> SlovakSpellCheck<T> {
    /// A spell check that writes its messages in Slovak.
    pub fn new(dictionary: T) -> Self {
        Self::in_language(dictionary, MessageLanguage::Slovak)
    }

    /// A spell check that writes its messages in `language`.
    pub fn in_language(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            hints: slovak_suggestion_hints(),
            language,
        }
    }

    fn message(&self, word: &str, suggestions: &[Vec<char>]) -> String {
        if suggestions.is_empty() {
            return match self.language {
                MessageLanguage::Slovak => format!("Slovo „{word}“ nie je v slovníku."),
                MessageLanguage::English => {
                    format!("The word “{word}” is not in the Slovak dictionary.")
                }
            };
        }
        let listed: Vec<String> = suggestions
            .iter()
            .map(|s| s.iter().collect::<String>())
            .collect();
        let listed = listed.join(", ");
        match self.language {
            MessageLanguage::Slovak => {
                format!("Slovo „{word}“ môže byť napísané nesprávne. Mysleli ste: {listed}?")
            }
            MessageLanguage::English => {
                format!("The word “{word}” may be misspelled. Did you mean: {listed}?")
            }
        }
    }

    /// The most suggestions offered for one word.
    const MAX_SUGGESTIONS: usize = 5;

    /// How many edit-distance matches are ranked. `fuzzy_match` cuts its results in code point
    /// order, so a small limit drops words with diacritics ("ťo" would never get "to" or "čo").
    const CANDIDATE_LIMIT: usize = 200;

    /// `get_suggestions_at` for a word at the start of a sentence.
    #[cfg(test)]
    fn get_suggestions(&self, word: &[char]) -> Vec<Vec<char>> {
        self.get_suggestions_at(word, true)
    }

    /// Spelling suggestions for a word, ranked with the Slovak suggestion hints (REP, MAP, KEY,
    /// TRY) imported from hunspell-sk, common words first among suggestions of the same kind,
    /// and ways of splitting it into two words (`insert_splits`). `starts_sentence` tells
    /// whether the word starts its sentence: a capitalized word inside a sentence is more
    /// likely a name than two words written together.
    fn get_suggestions_at(&self, word: &[char], starts_sentence: bool) -> Vec<Vec<char>> {
        if word.len() > MAX_SUGGESTED_LEN {
            return Vec::new();
        }
        let ranked = suggest_correct_spelling_with_hints(
            word,
            Self::CANDIDATE_LIMIT,
            2,
            &self.dictionary,
            self.hints,
        );
        let ranked = order_by_frequency(word, ranked, self.hints, frequency_class);
        let mut suggestions: Vec<Vec<char>> = merge_case_variants(word, ranked);
        let mut by_case = self.case_corrections(word);
        // The capitalization fix of the same word ("usa" → "USA") first, unless the best edit is
        // one of the most common words ("co" → "čo" before "CO"). The frequency of the fix itself
        // says nothing: the classes ignore case, so "CO" would count as the frequent "co".
        let best_is_more_common = !by_case.is_empty()
            && suggestions
                .first()
                .is_some_and(|best| frequency_class(best) == 3);
        suggestions.retain(|s| !by_case.contains(s));
        let at = usize::from(best_is_more_common).min(suggestions.len());
        suggestions.splice(at..at, by_case.drain(..));
        self.insert_splits(word, starts_sentence, &mut suggestions);
        suggestions.truncate(Self::MAX_SUGGESTIONS);

        match_capitalization(word, suggestions)
    }

    /// Put the best ways of splitting `word` into two dictionary words ("nieje" → "nie je")
    /// among the suggestions. Splits whose parts are both among the most common words come
    /// first, unless an edit from the replacement table fits ("bezneho" is far more likely
    /// "bežného" than "bez neho"), the best edit is itself one of the most common words or the
    /// word is capitalized inside a sentence; otherwise the best split takes the last place shown.
    fn insert_splits(
        &self,
        word: &[char],
        starts_sentence: bool,
        suggestions: &mut Vec<Vec<char>>,
    ) {
        let splits = self.split_suggestions(word);
        if splits.is_empty() {
            return;
        }
        // An edit with the hunspell-sk replacement table (diacritics, i and y, s and z) is a
        // likelier fix than a split: "bezneho" is "bežného", "telefónnimi" is "telefónnymi".
        let likely_fix = suggestions.iter().any(|s| {
            same_but_for_diacritics_and_y(s, word)
                || matches!(self.hints.classify(word, s), EditKind::Map | EditKind::Rep)
        });
        // A capitalized word inside a sentence is often a name ("Horemuž"); a split stays last.
        let name = !starts_sentence && word.first().is_some_and(|c| c.is_uppercase());
        // A very common word one edit away ("žein" → "žien") is a likelier fix than a split.
        let common_edit = suggestions
            .first()
            .is_some_and(|best| frequency_class(best) >= SPLIT_FIRST);
        let first: Vec<Vec<char>> = splits
            .iter()
            .filter(|(rank, _)| *rank >= SPLIT_FIRST && !likely_fix && !common_edit && !name)
            .map(|(_, split)| split.clone())
            .collect();
        if !first.is_empty() {
            suggestions.retain(|s| !first.contains(s));
            suggestions.splice(0..0, first);
            return;
        }
        let (_, best) = &splits[0];
        if suggestions.contains(best) {
            return;
        }
        let at = suggestions.len().min(Self::MAX_SUGGESTIONS - 1);
        suggestions.insert(at, best.clone());
    }

    /// Ways of writing `word` as two dictionary words with a space between them, best first,
    /// each with its rank (the frequency class of its rarer part). The parts must be common
    /// words (`is_common_enough_split`), so that ordinary typos do not get odd splits; a
    /// one-letter part is only a preposition or conjunction written together with the next
    /// word ("vškole").
    fn split_suggestions(&self, word: &[char]) -> Vec<(u8, Vec<char>)> {
        let mut found: Vec<(u8, u8, Vec<char>)> = Vec::new();
        // An all-capital word is an abbreviation or a code ("KSA"), not two words, and a word
        // that looks foreign ("without", "sending") is not two Slovak words either.
        if (word.len() > 1 && word.iter().all(|c| !c.is_lowercase())) || looks_foreign(word) {
            return Vec::new();
        }
        for at in 1..word.len() {
            let (left, right) = word.split_at(at);
            if !is_split_part(left, true)
                || !is_split_part(right, false)
                || !one_letter_word_fits(left, right)
                || is_compound_first_part(left)
                || self.is_prefixed_verb(left, right)
            {
                continue;
            }
            if !is_spelled_correctly(&self.dictionary, left)
                || !is_spelled_correctly(&self.dictionary, right)
            {
                continue;
            }
            let (l, r) = (frequency_class(left), frequency_class(right));
            let rank = l.min(r);
            if !is_common_enough_split(left, right, l, r) {
                continue;
            }
            let mut split = left.to_vec();
            split.push(' ');
            split.extend_from_slice(right);
            found.push((rank, l.max(r), split));
        }
        found.sort_by_key(|(rank, other, _)| std::cmp::Reverse((*rank, *other)));
        found
            .into_iter()
            .take(MAX_SPLITS)
            .map(|(rank, _, split)| (rank, split))
            .collect()
    }

    /// Is `left` + `right` a prefixed verb missing from the dictionary ("dohľadať"), not a
    /// preposition before a verb? Slovak does not write a preposition right before a verb.
    fn is_prefixed_verb(&self, left: &[char], right: &[char]) -> bool {
        const PREFIXES: &[&str] = &[
            "do", "na", "o", "ob", "od", "po", "pre", "pri", "roz", "s", "u", "v", "vy", "z", "za",
        ];
        let lower: String = left.iter().flat_map(|c| c.to_lowercase()).collect();
        PREFIXES.contains(&lower.as_str())
            && self
                .dictionary
                .get_word_metadata(right)
                .is_some_and(|m| m.is_verb())
    }

    /// Dictionary spellings of the same word that differ from `word` only in case ("USA" for
    /// "usa"). The edit-distance search leaves them out, because they are the same word to it.
    fn case_corrections(&self, word: &[char]) -> Vec<Vec<char>> {
        let mut out: Vec<Vec<char>> = Vec::new();
        for spelling in self.dictionary.get_correct_capitalizations_of(word) {
            if !capitalization_allows(spelling, word) && !out.iter().any(|s| s == spelling) {
                out.push(spelling.to_vec());
            }
        }
        out
    }
}

/// Can the one-letter word `left` stand before `right`? Only before a word of four letters or
/// more, and not where Slovak writes "vo", "so", "zo", "ku" before a word starting with the same
/// or a similar sound ("vo vláde", "so sestrou"): "vvláda" is a doubled letter, not "v vláda".
/// Longer words always fit.
fn one_letter_word_fits(left: &[char], right: &[char]) -> bool {
    let ([l], Some(r)) = (left, right.first()) else {
        return true;
    };
    // A short word after it is more often a typo ("side" is not "s ide").
    if right.len() < 4 {
        return false;
    }
    let (l, r) = (base_letter(*l), base_letter(*r));
    let clashes: &[char] = match l {
        'v' => &['v', 'f'],
        's' | 'z' => &['s', 'z'],
        'k' => &['k', 'g'],
        other => return other != r,
    };
    !clashes.contains(&r)
}

/// Is `a` the same as `b` but for diacritics and "i" or "y" ("telefónnymi" and
/// "telefónnimi")? Case is ignored.
fn same_but_for_diacritics_and_y(a: &[char], b: &[char]) -> bool {
    let soft = |c: char| match base_letter(c) {
        'y' => 'i',
        other => other,
    };
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| soft(*x) == soft(*y))
}

/// Does `word` look foreign: letters Slovak does not use (w, q, x), letter pairs it almost
/// never has ("th", "oo", "oi", "ck") or the English ending "ng"? Such words ("without",
/// "sending", "endpoint") are missing from the dictionary because they are foreign, and any
/// split of them into short dictionary words is wrong.
fn looks_foreign(word: &[char]) -> bool {
    let lower: String = word.iter().flat_map(|c| c.to_lowercase()).collect();
    lower.contains(['w', 'q', 'x'])
        || ["th", "oo", "oi", "ck"]
            .iter()
            .any(|pair| lower.contains(pair))
        || lower.ends_with("ng")
}

/// The lowercase letter without its Slovak diacritic ("Ž" → 'z', "ô" → 'o').
pub(crate) fn base_letter(c: char) -> char {
    let lower = c.to_lowercase().next().unwrap_or(c);
    match lower {
        'á' | 'ä' => 'a',
        'č' => 'c',
        'ď' => 'd',
        'é' | 'ě' => 'e',
        'í' => 'i',
        'ĺ' | 'ľ' => 'l',
        'ň' => 'n',
        'ó' | 'ô' => 'o',
        'ŕ' | 'ř' => 'r',
        'š' => 's',
        'ť' => 't',
        'ú' | 'ů' => 'u',
        'ý' => 'y',
        'ž' => 'z',
        other => other,
    }
}

/// Are the two parts of a split common enough to suggest it? Either both are common words
/// (frequency class 2 or 3), or one of them is and the other is a listed word of at least three
/// letters ("navrhujú teraz"). A short rare part matches too many typos.
fn is_common_enough_split(left: &[char], right: &[char], l: u8, r: u8) -> bool {
    match l.min(r) {
        0 => false,
        1 => l.max(r) >= 2 && left.len() >= 3 && right.len() >= 3,
        _ => true,
    }
}

/// The longest word that gets suggestions. Nothing longer can have one: a suggestion is a
/// dictionary word a few letters away or two dictionary words, and no dictionary word is half
/// this long. Looking for one, though, gets very expensive with the length: 17 seconds and over
/// 800 MB for a pasted block of 10 000 letters.
const MAX_SUGGESTED_LEN: usize = 100;

/// A split whose parts are both at least this common comes before the edits.
const SPLIT_FIRST: u8 = 3;

/// The most splits offered for one word.
const MAX_SPLITS: usize = 2;

/// One-letter words that are written together with the next word by mistake ("vškole",
/// "akeď"). Any other part of a split must have at least two letters.
const ONE_LETTER_WORDS: &[char] = &['a', 'i', 'k', 'o', 's', 'u', 'v', 'z'];

/// Two-letter words that may be a part of a split. Other two-letter forms in the dictionary and
/// the frequency list are mostly foreign ("in", "it", "de") or rare, and would split English
/// words ("into" → "in to").
const TWO_LETTER_WORDS: &[&str] = &[
    "aj", "ak", "až", "ba", "by", "či", "do", "ho", "ja", "je", "ju", "ku", "ma", "mi", "mu", "my",
    "na", "no", "od", "on", "po", "sa", "si", "so", "ťa", "ti", "to", "tu", "ty", "už", "vo", "vy",
    "za", "zo",
];

/// Words that begin compounds written as one word ("webstránka", "predvyplnený",
/// "vysokočistý", "spoluinvestícia"). Such a compound missing from the dictionary is not two
/// words written together. Adverbs in "-ko" ("nízko", "vysoko") count too.
fn is_compound_first_part(part: &[char]) -> bool {
    const PARTS: &[&str] = &[
        "auto", "bio", "eko", "elektro", "euro", "foto", "hydro", "info", "mail", "makro", "medzi",
        "mega", "mikro", "multi", "nad", "pod", "pred", "proti", "samo", "spolu", "super", "video",
        "web",
    ];
    let lower: String = part.iter().flat_map(|c| c.to_lowercase()).collect();
    PARTS.contains(&lower.as_str()) || (lower.chars().count() >= 5 && lower.ends_with("ko"))
}

/// May `part` be one of the two words of a split? Only letters; a one-letter part only as the
/// first word and only from `ONE_LETTER_WORDS`, a two-letter part only from `TWO_LETTER_WORDS`.
fn is_split_part(part: &[char], first: bool) -> bool {
    if !part.iter().all(|c| c.is_alphabetic()) {
        return false;
    }
    match part {
        [] => false,
        [c] => first && c.to_lowercase().all(|l| ONE_LETTER_WORDS.contains(&l)),
        [_, _] => {
            let lower: String = part.iter().flat_map(|c| c.to_lowercase()).collect();
            TWO_LETTER_WORDS.contains(&lower.as_str())
        }
        _ => true,
    }
}

/// Within each run of suggestions of the same kind of edit (`SuggestionHints::classify`: a
/// diacritic swapped, a doubled letter, a neighbouring key...), the more common word first.
///
/// Within a kind, the ranking in harper-core falls back on signals that say little about which
/// word was meant: whether the first letter matches (`l` and `ľ` do not, so for "ludia" the rare
/// "lúdia" beat "ľudia") and the position of the differing letter in `TRY`. The sort is stable,
/// so suggestions equally common keep that order.
fn order_by_frequency<'a>(
    word: &[char],
    mut ranked: Vec<&'a [char]>,
    hints: &SuggestionHints,
    class: impl Fn(&[char]) -> u8,
) -> Vec<&'a [char]> {
    let kinds: Vec<_> = ranked.iter().map(|c| hints.classify(word, c)).collect();
    let mut start = 0;
    while start < ranked.len() {
        let end = start
            + kinds[start..]
                .iter()
                .take_while(|k| **k == kinds[start])
                .count();
        ranked[start..end].sort_by_key(|c| std::cmp::Reverse(class(c)));
        start = end;
    }
    ranked
}

/// One suggestion per word, whatever its capitalization.
///
/// The dictionary keeps spellings that differ only in case as separate words ("se" and "Se",
/// "jel" and the name "Jel"), and both would take a place among the few suggestions shown.
/// Each word keeps the place of its best-ranked spelling and takes the lowercase spelling when
/// the writer typed lowercase (as the German plugin does).
fn merge_case_variants(word: &[char], ranked: Vec<&[char]>) -> Vec<Vec<char>> {
    let lower_initial = |w: &[char]| w.first().is_some_and(|c| c.is_lowercase());
    let mut out: Vec<Vec<char>> = Vec::new();
    for candidate in ranked {
        let folded: Vec<char> = candidate.iter().flat_map(|c| c.to_lowercase()).collect();
        let same = out.iter_mut().find(|kept| {
            kept.iter()
                .flat_map(|c| c.to_lowercase())
                .eq(folded.iter().copied())
        });
        match same {
            Some(kept) => {
                if lower_initial(word) && lower_initial(candidate) && !lower_initial(kept) {
                    *kept = candidate.to_vec();
                }
            }
            None => out.push(candidate.to_vec()),
        }
    }
    out
}

/// Carry the misspelled word's capitalization over to the suggestions.
///
/// The dictionary stores most words in lowercase, so without this a word capitalized at the
/// start of a sentence ("Nezavisle") would be corrected to a lowercase word ("nezávisle"). An
/// all-uppercase word ("NEZAVISLE") gets all-uppercase suggestions. A suggestion with a capital
/// letter after its first character has its own fixed capitalization and is left alone, as in
/// the English spell check. Suggestions that become identical are merged.
fn match_capitalization(word: &[char], suggestions: Vec<Vec<char>>) -> Vec<Vec<char>> {
    let Some(first) = word.first() else {
        return suggestions;
    };

    let all_uppercase = word.len() > 1 && word.iter().all(|c| !c.is_lowercase());
    if !first.is_uppercase() {
        return suggestions;
    }

    let mut out: Vec<Vec<char>> = Vec::with_capacity(suggestions.len());
    for mut suggestion in suggestions {
        let has_internal_caps = suggestion.iter().skip(1).any(|c| c.is_uppercase());
        if all_uppercase {
            suggestion = suggestion.iter().flat_map(|c| c.to_uppercase()).collect();
        } else if !has_internal_caps && let Some(f) = suggestion.first_mut() {
            *f = f.to_uppercase().next().unwrap_or(*f);
        }
        if !out.contains(&suggestion) {
            out.push(suggestion);
        }
    }
    out
}

/// Is `word` in the dictionary with a capitalization that allows it to be written this way?
///
/// The dictionary looks words up regardless of case, so "co" would pass because of the
/// abbreviation "CO" and "bratislavu" because of the name. As in hunspell, a dictionary word in
/// lowercase may also be written with a capital first letter (at the start of a sentence) or all
/// in capitals, a word with a capital first letter may also be written all in capitals, and any
/// other spelling ("USA", "iPhone") only as it is or all in capitals.
fn is_spelled_correctly(dictionary: &impl Dictionary, word: &[char]) -> bool {
    dictionary
        .get_correct_capitalizations_of(word)
        .any(|spelling| capitalization_allows(spelling, word))
}

/// May the dictionary spelling `spelling` be written as `written`? Both are the same word up
/// to case.
fn capitalization_allows(spelling: &[char], written: &[char]) -> bool {
    if spelling == written {
        return true;
    }
    let has_letters = written.iter().any(|c| c.is_alphabetic());
    if has_letters && written.iter().all(|c| !c.is_lowercase()) {
        return true;
    }
    let (Some((first, rest)), Some((w_first, w_rest))) =
        (spelling.split_first(), written.split_first())
    else {
        return false;
    };
    // A lowercase dictionary word with a capital first letter.
    first.is_lowercase()
        && w_first.is_uppercase()
        && rest == w_rest
        && rest.iter().all(|c| !c.is_uppercase())
}

/// Is the word a designation with digits ("A4", "D1", "B12", "3D")? Such words are not in the
/// dictionary, and hunspell does not check them either. A digit between two lowercase letters
/// is more likely a typo for a letter ("porovnate1nú"), so such a word is still checked.
fn is_designation_with_digits(word: &[char]) -> bool {
    if !word.iter().any(|c| c.is_ascii_digit()) {
        return false;
    }
    let mut last_letter: Option<char> = None;
    let mut digits_since_letter = false;
    for &c in word {
        if c.is_ascii_digit() {
            digits_since_letter = true;
        } else {
            if digits_since_letter
                && c.is_lowercase()
                && last_letter.is_some_and(|l| l.is_lowercase())
            {
                return false;
            }
            last_letter = Some(c);
            digits_since_letter = false;
        }
    }
    true
}

/// Is the word at `span` the ending of an adjective written with a sign, "ný" in "20 %-ný" or
/// "ného" in "5 ‰-ného" (STN 01 6910, as `SlovakNumberUnit` suggests)? The ending must be one
/// of "percentný": "percent" + ending must be in the dictionary, so "20 %-nyy" is still flagged.
fn is_suffix_after_sign(dictionary: &impl Dictionary, source: &[char], span: Span<char>) -> bool {
    if span.start < 2
        || source[span.start - 1] != '-'
        || !matches!(source[span.start - 2], '%' | '‰')
    {
        return false;
    }
    let mut adjective: Vec<char> = "percent".chars().collect();
    adjective.extend(
        source[span.start..span.end]
            .iter()
            .flat_map(|c| c.to_lowercase()),
    );
    is_spelled_correctly(dictionary, &adjective)
}

/// Is the word at `span` an abbreviation whose full stop the parser gave back as the end of the
/// sentence ("a pod" in "… a pod. Kúpili sme …")? The stop right after it completes it.
fn is_abbreviation_before_its_stop(source: &[char], span: Span<char>) -> bool {
    source.get(span.end) == Some(&'.')
        && source
            .get(span.start..span.end + 1)
            .is_some_and(is_abbreviation)
}

/// Calls `f` with every word of `document`: where it is, whether it starts its sentence, and
/// whether the spell check accepts it. The spell check and the plugin's answer to "which words
/// do you not know" both go through here, so they cannot disagree.
pub(crate) fn for_each_word(
    document: &Document,
    dictionary: &impl Dictionary,
    mut f: impl FnMut(Span<char>, bool, bool),
) {
    for paragraph in document.iter_paragraphs() {
        for sentence in paragraph.iter_sentences() {
            for (position, word) in sentence.iter_words().enumerate() {
                let word_chars = document.get_span_content(&word.span);
                let known = is_designation_with_digits(word_chars)
                    || is_spelled_correctly(dictionary, word_chars)
                    || is_abbreviation(word_chars)
                    || is_abbreviation_before_its_stop(document.get_source(), word.span)
                    || is_suffix_after_sign(dictionary, document.get_source(), word.span);
                f(word.span, position == 0, known);
            }
        }
    }
}

impl<T: Dictionary> Linter for SlovakSpellCheck<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let mut lints = Vec::new();

        for_each_word(
            document,
            &self.dictionary,
            |span, starts_sentence, known| {
                if known {
                    return;
                }
                let word_chars = document.get_span_content(&span);
                let suggestions = self.get_suggestions_at(word_chars, starts_sentence);
                let word_str: String = word_chars.iter().collect();

                let message = self.message(&word_str, &suggestions);

                lints.push(Lint {
                    span,
                    lint_kind: LintKind::Spelling,
                    suggestions: suggestions
                        .into_iter()
                        .map(Suggestion::ReplaceWith)
                        .collect(),
                    priority: 20,
                    message,
                });
            },
        );

        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Hľadá preklepy v slovenskom texte.",
            "Checks for spelling errors in Slovak text",
        )
    }
}

#[cfg(test)]
mod tests {
    use harper_core::Document;
    use harper_core::linting::Linter;
    use harper_core::spell::Dictionary;

    use super::{
        MAX_SUGGESTED_LEN, SlovakSpellCheck, match_capitalization, merge_case_variants,
        order_by_frequency,
    };
    use crate::messages::MessageLanguage;
    use crate::parsers::{MAY_END_A_SENTENCE, PlainSlovak};
    use crate::spell::{slovak_dictionary, slovak_suggestion_hints};

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    fn strings(words: Vec<Vec<char>>) -> Vec<String> {
        words.into_iter().map(|w| w.into_iter().collect()).collect()
    }

    fn suggestions_for(word: &str) -> Vec<String> {
        let check = SlovakSpellCheck::new(slovak_dictionary());
        strings(check.get_suggestions(&chars(word)))
    }

    fn spell_check_messages(text: &str) -> Vec<String> {
        spell_check_messages_in(text, MessageLanguage::Slovak)
    }

    fn spell_check_messages_in(text: &str, language: MessageLanguage) -> Vec<String> {
        let dictionary = slovak_dictionary();
        let document = Document::new(text, &PlainSlovak, &*dictionary);
        let mut check = SlovakSpellCheck::in_language(dictionary.clone(), language);
        check
            .lint(&document)
            .into_iter()
            .map(|lint| lint.message)
            .collect()
    }

    fn flagged_words(text: &str) -> Vec<String> {
        let dictionary = slovak_dictionary();
        let document = Document::new(text, &PlainSlovak, &*dictionary);
        let mut check = SlovakSpellCheck::new(dictionary.clone());
        check
            .lint(&document)
            .into_iter()
            .map(|lint| document.get_span_content_str(&lint.span))
            .collect()
    }

    #[test]
    fn lowercase_name_or_abbreviation_is_flagged() {
        // sk-spell/harper-sk#62: "co" passed because of "CO", "bratislavu" because of the name.
        let flagged = flagged_words(
            "Neviem, co mám robiť. Bol v usa a na slovensku, videl som bratislavu. Mám dph a sr.",
        );
        assert_eq!(
            flagged,
            ["co", "usa", "slovensku", "bratislavu", "dph", "sr"],
            "got {flagged:?}"
        );
    }

    #[test]
    fn capitalization_the_dictionary_allows_passes() {
        let text = "Čo mám robiť? Bol v USA a na Slovensku, videl som Bratislavu. \
                    Dom je ČO a BRATISLAVA je DPH. Mám DPH a SR.";
        assert_eq!(flagged_words(text), Vec::<String>::new());
    }

    #[test]
    fn mixed_capitalization_of_an_abbreviation_is_flagged() {
        assert_eq!(flagged_words("Bol v Usa a mám Dph."), ["Usa", "Dph"]);
    }

    #[test]
    fn lowercase_name_gets_the_capitalized_suggestion() {
        let suggestions = suggestions_for("usa");
        assert!(
            suggestions.contains(&"USA".to_string()),
            "got {suggestions:?}"
        );
        assert_eq!(suggestions.first().map(String::as_str), Some("USA"));
        // "co" is far more often "čo" with a missing diacritic than the abbreviation.
        let suggestions = suggestions_for("co");
        assert_eq!(
            suggestions.get(..2),
            Some(&["čo".to_string(), "CO".to_string()][..])
        );
    }

    #[test]
    fn diacritic_variant_comes_first() {
        // Reported by the hunspell-sk maintainer: "ťo" used to get "bo, do, ho, io, no".
        let suggestions = suggestions_for("ťo");
        assert_eq!(
            suggestions.first().map(String::as_str),
            Some("to"),
            "got {suggestions:?}"
        );
        assert!(
            suggestions.contains(&"čo".to_string()),
            "got {suggestions:?}"
        );
    }

    #[test]
    fn common_word_comes_before_rare_one() {
        // sk-spell/harper-sk#28: "lúdia" (from "lúdiť", to lure) used to come first.
        let suggestions = suggestions_for("ludia");
        assert_eq!(
            suggestions.first().map(String::as_str),
            Some("ľudia"),
            "got {suggestions:?}"
        );
        assert!(
            suggestions.contains(&"lúdia".to_string()),
            "got {suggestions:?}"
        );
    }

    #[test]
    fn supplement_words_are_suggested_first() {
        // data/supplement.tsv: words hunspell-sk lacks, with their frequency class.
        for (typo, word) in [("tenn", "ten"), ("nasom", "našom"), ("nasmu", "nášmu")] {
            let suggestions = suggestions_for(typo);
            assert_eq!(
                suggestions.first().map(String::as_str),
                Some(word),
                "{typo}: got {suggestions:?}"
            );
        }
    }

    #[test]
    fn frequency_orders_only_within_one_kind_of_edit() {
        let hints = slovak_suggestion_hints();
        let words: Vec<Vec<char>> = ["lúdia", "ľudia", "ladia", "ludi"]
            .iter()
            .map(|w| chars(w))
            .collect();
        let ranked: Vec<&[char]> = words.iter().map(Vec::as_slice).collect();
        let class = |w: &[char]| match w.iter().collect::<String>().as_str() {
            "ľudia" => 2,
            "ludi" => 3,
            _ => 0,
        };
        let out: Vec<String> = order_by_frequency(&chars("ludia"), ranked, hints, class)
            .into_iter()
            .map(|w| w.iter().collect())
            .collect();
        // The two diacritic variants swap; the neighbouring key ("ladia") and the missing
        // letter ("ludi") stay behind them, however common "ludi" is.
        assert_eq!(out, vec!["ľudia", "lúdia", "ladia", "ludi"]);
    }

    #[test]
    fn missing_diacritic_is_restored() {
        let suggestions = suggestions_for("chraniť");
        assert_eq!(
            suggestions.first().map(String::as_str),
            Some("chrániť"),
            "got {suggestions:?}"
        );
    }

    #[test]
    fn word_typed_without_any_diacritics_is_found() {
        // Three edits away, beyond the edit-distance search; "Šťastní" is also a form of a
        // surname, so this needs the case fix of Dronakurl/harper#67.
        let suggestions = suggestions_for("stastni");
        assert_eq!(
            suggestions.first().map(String::as_str),
            Some("šťastní"),
            "got {suggestions:?}"
        );
        let suggestions = suggestions_for("Dolezity");
        assert_eq!(
            suggestions.first().map(String::as_str),
            Some("Dôležitý"),
            "got {suggestions:?}"
        );
    }

    #[test]
    fn hints_are_loaded() {
        let hints = slovak_suggestion_hints();
        assert!(hints.map.iter().any(|g| g == &["t", "ť"]));
        assert!(!hints.rep.is_empty());
    }

    #[test]
    fn lowercase_typo_keeps_lowercase_suggestions() {
        let suggestions = suggestions_for("nezavisle");
        assert!(
            suggestions.contains(&"nezávisle".to_string()),
            "got {suggestions:?}"
        );
    }

    #[test]
    fn capitalized_typo_gets_capitalized_suggestions() {
        let suggestions = suggestions_for("Nezavisle");
        assert!(
            suggestions.contains(&"Nezávisle".to_string()),
            "got {suggestions:?}"
        );
        assert!(
            suggestions
                .iter()
                .all(|s| s.starts_with(char::is_uppercase)),
            "got {suggestions:?}"
        );
    }

    #[test]
    fn uppercase_typo_gets_uppercase_suggestions() {
        let suggestions = suggestions_for("NEZAVISLE");
        assert!(
            suggestions.contains(&"NEZÁVISLE".to_string()),
            "got {suggestions:?}"
        );
    }

    #[test]
    fn a_word_is_suggested_once_whatever_its_case() {
        let out = merge_case_variants(
            &chars("seí"),
            vec![&chars("Se")[..], &chars("sedí")[..], &chars("se")[..]],
        );
        assert_eq!(strings(out), vec!["se", "sedí"]);
        let out = merge_case_variants(&chars("Seí"), vec![&chars("Se")[..], &chars("se")[..]]);
        assert_eq!(strings(out), vec!["Se"]);
    }

    #[test]
    fn suggestion_with_internal_capital_is_left_alone() {
        let out = match_capitalization(&chars("Ofz"), vec![chars("OFZ"), chars("iPhone")]);
        assert_eq!(strings(out), vec!["OFZ", "iPhone"]);
    }

    #[test]
    fn suggestions_that_become_equal_are_merged() {
        let out = match_capitalization(
            &chars("Bratislva"),
            vec![chars("Bratislava"), chars("bratislava")],
        );
        assert_eq!(strings(out), vec!["Bratislava"]);
    }

    #[test]
    fn single_capital_letter_is_not_treated_as_all_uppercase() {
        let out = match_capitalization(&chars("A"), vec![chars("ab")]);
        assert_eq!(strings(out), vec!["Ab"]);
    }

    #[test]
    fn adjective_ending_after_a_percent_sign_is_accepted() {
        for text in [
            "Je to 20 %-ný roztok.",
            "Bola 5 %-ná daň a 10 %-ného rastu.",
            "Obsah 3 ‰-ný.",
            "Je to 20%-ný podiel.",
        ] {
            assert_eq!(flagged_words(text), Vec::<String>::new(), "{text}");
        }
        // A wrong ending and a word after a plain hyphen are still checked.
        assert_eq!(flagged_words("Bola 5 %-nyy daň."), ["nyy"]);
        assert_eq!(flagged_words("Je to modro-ný."), ["ný"]);
    }

    /// The trimmed word list the module had before had "editovateľný" without its declension (#143).
    #[test]
    fn a_rare_adjective_is_known_in_every_case() {
        let text = "Editovateľný text, editovateľná tabuľka, editovateľné pole. \
                    V editovateľnej podobe, editovateľného, editovateľnému, editovateľnú, \
                    editovateľnom, editovateľnou, editovateľným, editovateľní, editovateľných, \
                    editovateľnými.";
        assert_eq!(flagged_words(text), Vec::<String>::new());
        assert_eq!(flagged_words("V editovatelnej podobe."), ["editovatelnej"]);
    }

    #[test]
    fn words_with_digits_are_accepted() {
        assert!(
            spell_check_messages(
                "Papier A4, diaľnica D1, vitamín B12, úroveň B2, pretek F1 a model X5 a4."
            )
            .is_empty()
        );
        assert_eq!(flagged_words("Papier A4 je bielyy."), vec!["bielyy"]);
    }

    #[test]
    fn a_digit_inside_a_lowercase_word_is_flagged() {
        assert_eq!(
            flagged_words("Je to porovnate1ná cena."),
            vec!["porovnate1ná"]
        );
    }

    #[test]
    fn abbreviations_with_a_full_stop_are_accepted() {
        assert!(
            spell_check_messages(
                "Napr. dom, t. j. to, s. r. o., a. s., Ing. Novák, PhD. a pod. 8. 11. 2026 č. 5."
            )
            .is_empty()
        );
    }

    #[test]
    fn an_abbreviation_closing_a_sentence_is_accepted() {
        for abbreviation in MAY_END_A_SENTENCE {
            for text in [
                format!("Prišiel aj Ing. Kováč {abbreviation} Kúpili sme jablká."),
                format!("Prišiel aj Ing. Kováč {abbreviation}"),
                format!("Prišiel aj Ing. Kováč {abbreviation}\nkúpili sme jablká."),
            ] {
                assert_eq!(
                    spell_check_messages(&text),
                    Vec::<String>::new(),
                    "{text:?}"
                );
            }
        }
    }

    #[test]
    fn a_misspelled_abbreviation_is_still_flagged() {
        assert_eq!(spell_check_messages("naprr. dom").len(), 1);
    }

    #[test]
    fn misspelling_with_suggestions_has_slovak_message() {
        let messages = spell_check_messages("Dohodli sa nezavisle.");
        assert_eq!(messages.len(), 1, "got {messages:?}");
        assert!(
            messages[0].starts_with("Slovo „nezavisle“ môže byť napísané nesprávne. Mysleli ste: "),
            "got {messages:?}"
        );
        assert!(messages[0].contains("nezávisle"), "got {messages:?}");
    }

    #[test]
    fn unknown_word_without_suggestions_has_slovak_message() {
        let messages = spell_check_messages("Dohodli sa qxzqxzqxzqxz.");
        assert_eq!(
            messages,
            vec!["Slovo „qxzqxzqxzqxz“ nie je v slovníku.".to_string()]
        );
    }

    #[test]
    fn messages_can_be_english() {
        let messages = spell_check_messages_in("Dohodli sa nezavisle.", MessageLanguage::English);
        assert_eq!(messages.len(), 1, "got {messages:?}");
        assert!(
            messages[0].starts_with("The word “nezavisle” may be misspelled. Did you mean: "),
            "got {messages:?}"
        );
        let messages =
            spell_check_messages_in("Dohodli sa qxzqxzqxzqxz.", MessageLanguage::English);
        assert_eq!(
            messages,
            vec!["The word “qxzqxzqxzqxz” is not in the Slovak dictionary.".to_string()]
        );
    }

    #[test]
    fn two_words_written_together_are_split() {
        assert_eq!(
            suggestions_for("nieje").first().map(String::as_str),
            Some("nie je")
        );
        assert_eq!(
            suggestions_for("užsme").first().map(String::as_str),
            Some("už sme")
        );
        assert_eq!(suggestions_for("navrhujúteraz"), ["navrhujú teraz"]);
        assert_eq!(suggestions_for("dobreurobené"), ["dobre urobené"]);
        assert!(suggestions_for("vškole").contains(&"v škole".to_string()));
        // Capitalization carries over to the split.
        assert_eq!(
            suggestions_for("Nieje").first().map(String::as_str),
            Some("Nie je")
        );
    }

    #[test]
    fn a_very_long_word_is_flagged_without_searching_for_suggestions() {
        // The limit leaves room for two of the longest words and an edit of each.
        let dictionary = slovak_dictionary();
        let longest = dictionary.words_iter().map(<[char]>::len).max().unwrap();
        assert!(longest > 20, "{longest}");
        assert!(2 * (longest + 2) <= MAX_SUGGESTED_LEN, "{longest}");

        // A pasted block of letters; without the limit this would take minutes.
        let block = "bcdfghjkl".repeat(5_000);
        assert_eq!(
            flagged_words(&format!("Pán povedal {block} a odišiel.")),
            [block]
        );
    }

    #[test]
    fn a_likelier_edit_comes_before_a_split() {
        // Diacritics and i/y: the edit, not the split, comes first.
        assert_eq!(
            suggestions_for("bezneho").first().map(String::as_str),
            Some("bežného")
        );
        assert_eq!(
            suggestions_for("telefónnimi").first().map(String::as_str),
            Some("telefónnymi")
        );
        // An ordinary typo gets no split at all (positive control: it is still corrected).
        let chybaa = suggestions_for("chybaa");
        assert_eq!(chybaa.first().map(String::as_str), Some("chyba"));
        assert!(chybaa.iter().all(|s| !s.contains(' ')));
    }

    #[test]
    fn a_capitalized_word_inside_a_sentence_is_not_split_first() {
        let check = SlovakSpellCheck::new(slovak_dictionary());
        let inside = strings(check.get_suggestions_at(&chars("Nieje"), false));
        assert_ne!(inside.first().map(String::as_str), Some("Nie je"));
        assert!(inside.contains(&"Nie je".to_string()));
        let messages = spell_check_messages("Nieje to pravda.");
        assert!(messages[0].contains("Mysleli ste: Nie je,"), "{messages:?}");
    }

    #[test]
    fn odd_splits_are_not_suggested() {
        for (word, split) in [
            // "vo vláde", not "v vláde": a doubled letter.
            ("vvláde", "v vláde"),
            // A one-letter word only before a longer word.
            ("side", "s ide"),
            // Foreign two-letter forms are not words of a split.
            ("into", "in to"),
            // Abbreviations in capitals.
            ("KSA", "K SA"),
            // Foreign words.
            ("without", "with out"),
            ("endpoint", "end point"),
            ("sending", "sen ding"),
            // Compounds written as one word.
            ("webstránka", "web stránka"),
            ("vysokočistý", "vysoko čistý"),
            // A prefixed verb, not a preposition before a verb.
            ("dohľadať", "do hľadať"),
        ] {
            assert!(
                !suggestions_for(word).contains(&split.to_string()),
                "{word}: {:?}",
                suggestions_for(word)
            );
        }
    }
}
