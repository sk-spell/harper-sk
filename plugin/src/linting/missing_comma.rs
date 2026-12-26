//! A missing comma before a word that opens a subordinate clause: `Dúfam že príde` for
//! `Dúfam, že príde` (sk-spell/harper-sk#43) and `Ľudia ktorí odišli` for `Ľudia, ktorí odišli`
//! (sk-spell/harper-sk#44).
//!
//! Both rules need no grammatical case. They flag the clause word when the word right before it
//! carries no comma, except where Slovak writes none: after a preposition (the comma then goes
//! before the preposition: `s ktorým`), after a coordinating conjunction or a particle tied to
//! the clause word (`a že`, `len že`, `nielen že`, `a ktorý`), and in a few fixed phrases.

use harper_core::linting::{Lint, LintKind, Linter, Suggestion};
use harper_core::spell::Dictionary;
use harper_core::{Document, Punctuation, Span, Token, TokenKind, TokenStringExt};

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

/// Every form of `ktorý`. After a preposition (`v ktorom`, `na ktorých`) each one opens a
/// relative clause, so there the rule checks them all.
const KTORY_ALL: &[&str] = &[
    "ktorý", "ktorá", "ktoré", "ktorí", "ktorú", "ktorého", "ktorej", "ktorých", "ktorému",
    "ktorým", "ktorou", "ktorom", "ktorými",
];

/// Subordinating conjunctions that always open a clause (sk-spell/harper-sk#46). `ako` (also a
/// comparison: `väčší ako`), `čo` (many uses) and `kedy` (also "ever": `najlepší, aký som kedy
/// videl`) are left out. `keď` is in: the words that join it without a comma (`aj keď`, `až
/// keď`, `len keď`, `a keď`) are among the conjunctions and particles above. `kde` and `prečo`
/// open a clause too (`Neviem, kde je`, `dôvod, prečo prišiel`), except where they have no
/// predicate of their own (see [`SlovakMissingComma::opens_no_clause`]). `keby`, `pokiaľ` (not in `pokiaľ možno`) and
/// `akonáhle` open a clause as well. `či` does so only after some words (see [`WHETHER_STEMS`]).
const SUBORDINATORS: &[&str] = &[
    "aby",
    "lebo",
    "pretože",
    "keďže",
    "hoci",
    "ak",
    "kým",
    "keď",
    "kde",
    "prečo",
    "keby",
    "pokiaľ",
    "akonáhle",
];

/// Words that stand right before a subordinating conjunction as one unit: `čo ak`, `lenže ak`,
/// `zvlášť ak`, `jedine ak`, `čiže aby`, `miesto aby`.
const BEFORE_SUBORDINATOR: &[&str] = &[
    "čo",
    "lenže",
    "ibaže",
    "akoby",
    "keby",
    "tobôž",
    "zvlášť",
    "jedine",
    "čiže",
    "ešte",
    "miesto",
    "namiesto",
    "zas",
    "zase",
    "akurát",
    "obzvlášť",
    "hlavne",
    "takže",
    "napríklad",
    "akože",
    "veď",
    // The same words typed without diacritics.
    "ze",
    "cize",
    "lenze",
    "ibaze",
    "zvlast",
    "ved",
];

/// Words that open a subordinate clause themselves. When the next clause starts right after one of
/// them, the two clause words meet and no comma goes between them (`ktorý ak príde`, `aby ak
/// môže`; Pravidlá slovenského pravopisu, VIII.2.4.1, item 10c). `že`, `lebo` and `ako` are among
/// the conjunctions above.
const CLAUSE_WORDS: &[&str] = &[
    "ktorý", "ktorá", "ktoré", "ktorí", "ktorú", "ktorého", "ktorej", "ktorých", "ktorému",
    "ktorým", "ktorou", "ktorom", "ktorými", "kde", "kam", "kadiaľ", "odkiaľ", "kedy", "keď",
    "prečo", "kto", "koho", "komu", "kým", "čo", "čoho", "čomu", "čom", "čím", "aký", "aká", "aké",
    "akí", "akú", "aby", "pretože", "keďže", "hoci", "ak", "keby", "akoby", "pokiaľ",
];

/// Forms of `mať` before `kde` or `prečo` with an infinitive, which take no comma: `nemajú kde
/// spať`, `nemáš prečo sa báť`.
const MAT: &[&str] = &[
    "mať", "mám", "máš", "má", "máme", "máte", "majú", "mal", "mala", "malo", "mali", "nemať",
    "nemám", "nemáš", "nemá", "nemáme", "nemáte", "nemajú", "nemal", "nemala", "nemalo", "nemali",
];

/// Words that, like `mať`, take `kde` or `prečo` with an infinitive and no comma: `niet kde
/// spať`, `nebolo kde sedieť` (Pravidlá slovenského pravopisu, VIII.2.4.1, item 10, note 2).
const EXISTS: &[&str] = &[
    "niet", "nieto", "je", "bolo", "nebolo", "bude", "nebude", "byť",
];

/// Short words that may stand between those verbs and `kde`: `nemal som kde spať`.
const AFTER_EXISTS: &[&str] = &["som", "si", "sme", "ste", "by", "sa", "tu", "už", "ani"];

/// Nouns and adverbs that `prečo` or `kde` right after them describes, so that it opens a clause
/// even in a question without a verb before it: `Nejaký dôvod, prečo neprišiel?`, `Tam, kde
/// býva?`. The nouns are given by how their forms start.
const DESCRIBED: &[&str] = &["dôvod", "príčin", "otázk", "vysvetlen", "argument"];
const DESCRIBED_ADVERBS: &[&str] = &["tam", "všade"];

/// The auxiliaries of the past tense, singular and plural. They are also the verb "to be".
const SINGULAR_AUXILIARIES: &[&str] = &["som", "si"];
const PLURAL_AUXILIARIES: &[&str] = &["sme", "ste"];

/// Other forms of `byť`, without the negative ones.
const BE_PRESENT: &[&str] = &["je", "sú"];
const BE_PAST: &[&str] = &["bol", "bola", "bolo", "boli"];
const BE_FUTURE: &[&str] = &["budem", "budeš", "bude", "budeme", "budete", "budú"];

/// How the forms of the modal verbs start: they make one predicate with an infinitive (`Auto
/// môžem kde nechať?`). `mať` is in [`MAT`].
const MODAL_STEMS: &[&str] = &["môž", "moh", "chc", "mus", "smie", "smel"];

/// `či` opens a clause ("whether") only after certain words; elsewhere it means "or" and takes no
/// comma: `dnes či zajtra` (sk-spell/harper-sk#136). The lists below hold those words. Nouns such
/// as `otázka` and `rozhodnutie` are left out, because after them `či` often joins two nouns.
///
/// Verbs of knowing, asking, finding out and deciding, by how their forms start without `ne-`.
const WHETHER_STEMS: &[&str] = &[
    "tuš",
    "pýta",
    "spýta",
    "opýta",
    "zist",
    "zisť",
    "over",
    "prever",
    "kontrol",
    "skontrol",
    "skúm",
    "preskúm",
    "test",
    "otest",
    "zváž",
    "zvaž",
    "uvaž",
    "rozmýšľ",
    "premýšľ",
    "váha",
    "pochyb",
    "posúd",
    "posudz",
    "rozhod",
    "urč",
    "potvrd",
    "poved",
    "povie",
    "ukáž",
    "ukáza",
    "uvid",
    "zaujím",
    "zálež",
    "závis",
];

/// The forms of `vedieť`, which start like those of `viesť`, and words made from them.
const WHETHER_KNOW: &[&str] = &[
    "viem", "vieš", "vie", "vieme", "viete", "vedia", "vedieť", "vedel", "vedela", "vedelo",
    "vedeli", "vedno", "ktovie", "bohvie",
];

/// Adjectives and `jedno` that do the same after `byť`: `nie je jasné, či`, `je mi jedno, či`,
/// `som zvedavá, či`.
const WHETHER_ADJECTIVES: &[&str] = &[
    "jasné", "nejasné", "isté", "neisté", "istý", "istá", "istí", "zrejmé", "známe", "otázne",
    "sporné", "jedno", "zvedavý", "zvedavá", "zvedaví",
];

/// Verbs other than `byť` that link such an adjective: `zostáva otázne, či`.
const LINKING_STEMS: &[&str] = &["ostáv", "zostáv"];

/// The present forms of `ísť`, which the dictionary does not mark as verbs.
const GO: &[&str] = &["idem", "ideš", "ide", "ideme", "idete", "idú", "nejdú"];

/// The forms of `to` that stand for the clause: `bez ohľadu na to, či`, `záleží na tom, či`.
const WHETHER_TO: &[&str] = &["to", "toho", "tomu", "tom", "tým"];

/// `ten`, `istý` and the like: `to isté` means "the same" and says nothing about knowing.
const DEMONSTRATIVES: &[&str] = &["ten", "tá", "to", "tí", "tie"];

/// Short words that may stand between the verb and `či`: `spýtaj sa ho, či`.
const CLITICS: &[&str] = &[
    "sa", "si", "ma", "ťa", "ho", "ju", "to", "mi", "ti", "mu", "jej", "nás", "vás", "ich", "nám",
    "vám", "im", "som", "sme", "ste", "by",
];

/// Words after `hoci` that make it the particle "even": `hoci aj 50 rokov`.
const AFTER_HOCI: &[&str] = &["aj", "len", "i", "už"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClauseWord {
    Ze,
    Ktory,
    PrepositionKtory,
    Subordinator,
}

/// What a word can be in the predicate of a clause.
#[derive(Clone, Copy, PartialEq, Eq)]
enum VerbForm {
    /// `som`, `si`, `sme`, `ste`.
    Auxiliary,
    /// The other forms of `byť`, and the past ones among them.
    Be {
        past: bool,
    },
    Infinitive,
    /// `prišiel`, `prišli`; `modal` for `mohol`, `chcel`.
    Past {
        modal: bool,
    },
    /// A form with a person: `vieš`, `býva`, `povedz`; `modal` for `môžem`, `chce`.
    Personal {
        modal: bool,
    },
}

impl VerbForm {
    /// A form that can be the predicate of a clause without another verb.
    fn is_finite(self) -> bool {
        !matches!(self, VerbForm::Auxiliary | VerbForm::Infinitive)
    }

    fn is_past(self) -> bool {
        matches!(self, VerbForm::Past { .. } | VerbForm::Be { past: true })
    }
}

pub struct SlovakMissingComma<T: Dictionary> {
    dictionary: T,
    clause_word: ClauseWord,
    language: MessageLanguage,
}

impl<T: Dictionary> SlovakMissingComma<T> {
    /// The comma before `že`.
    pub fn before_ze(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            clause_word: ClauseWord::Ze,
            language,
        }
    }

    /// The comma before `ktorý`, `ktorá`, `ktoré`, `ktorí` and `ktorú`.
    pub fn before_ktory(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            clause_word: ClauseWord::Ktory,
            language,
        }
    }

    /// The comma before a preposition with `ktorý`: `mesto, v ktorom` (sk-spell/harper-sk#45).
    pub fn before_preposition_ktory(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            clause_word: ClauseWord::PrepositionKtory,
            language,
        }
    }

    /// The comma before `aby`, `lebo`, `pretože`, `keďže`, `hoci`, `ak`, `kým`, `keď`, `kde`,
    /// `prečo`, `keby`, `pokiaľ` and `akonáhle`, and before `či` where it means "whether".
    pub fn before_subordinator(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            clause_word: ClauseWord::Subordinator,
            language,
        }
    }

    /// Does the clause start at `tokens[i]`? Returns the words to name in the message.
    fn clause_at(&self, document: &Document, tokens: &[&Token], i: usize) -> Option<String> {
        let word = text(document, &tokens[i].span);
        match self.clause_word {
            ClauseWord::Ze => (word == "že").then_some(word),
            ClauseWord::Ktory => KTORY.contains(&word.as_str()).then_some(word),
            ClauseWord::Subordinator => {
                (SUBORDINATORS.contains(&word.as_str()) || word == "či").then_some(word)
            }
            ClauseWord::PrepositionKtory => {
                let next = tokens.get(i + 1)?;
                let pronoun = text(document, &next.span);
                (PREPOSITIONS.contains(&word.as_str()) && KTORY_ALL.contains(&pronoun.as_str()))
                    .then(|| format!("{word} {pronoun}"))
            }
        }
    }

    /// The form of `word`, when it can only be a verb.
    fn verb_form(&self, word: &str) -> Option<VerbForm> {
        if SINGULAR_AUXILIARIES.contains(&word) || PLURAL_AUXILIARIES.contains(&word) {
            return Some(VerbForm::Auxiliary);
        }
        let positive = word.strip_prefix("ne").unwrap_or(word);
        if BE_PRESENT.contains(&positive) || BE_FUTURE.contains(&positive) {
            return Some(VerbForm::Be { past: false });
        }
        if BE_PAST.contains(&positive) {
            return Some(VerbForm::Be { past: true });
        }

        let chars: Vec<char> = word.chars().collect();
        let metadata = self.dictionary.get_word_metadata(&chars)?;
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
        if !verb || other {
            return None;
        }
        if word.ends_with('ť') {
            return Some(VerbForm::Infinitive);
        }
        let modal = MAT.contains(&word) || MODAL_STEMS.iter().any(|s| positive.starts_with(s));
        let has_person = (0..3).any(|person| m.verb.has_person(person));
        let past = !has_person && ["l", "la", "lo", "li"].iter().any(|e| word.ends_with(e));
        Some(if past {
            VerbForm::Past { modal }
        } else {
            VerbForm::Personal { modal }
        })
    }

    /// Can `word` be a verb? A word the dictionary does not know can.
    fn may_be_verb(&self, word: &str) -> bool {
        let chars: Vec<char> = word.chars().collect();
        self.dictionary
            .get_word_metadata(&chars)
            .is_none_or(|m| m.verb.is_some() || !crate::morphology::of(&m).verb.is_empty())
    }

    /// Does `kde` or `prečo` at `tokens[i]` open no subordinate clause, so that no comma goes
    /// before it? A clause of its own needs a predicate of its own (Pravidlá slovenského
    /// pravopisu, VIII.2.4.1, item 10a), and the word has none when:
    ///
    /// - it stands alone after the main clause: `Nepýtaj sa prečo.` (note 1),
    /// - it goes with `mať`, `byť` or `niet` and an infinitive: `Niet kde spať.` (note 2),
    /// - it asks inside the only clause of a question: `Ty si prečo neprišiel?`
    ///   (sk-spell/harper-sk#126).
    fn opens_no_clause(&self, document: &Document, tokens: &[&Token], i: usize) -> bool {
        let is_word = |t: &&&Token| matches!(t.kind, TokenKind::Word(_));
        // The words of the same clause before `tokens[i]`, the nearest first.
        let before: Vec<String> = tokens[..i]
            .iter()
            .rev()
            .take_while(is_word)
            .map(|t| lower(document, &t.span))
            .take_while(|w| !matches!(w.as_str(), "a" | "ale" | "no"))
            .collect();
        let previous = before.first().map_or("", String::as_str);
        if MAT.contains(&previous) {
            return true;
        }

        let after: Vec<String> = tokens[i + 1..]
            .iter()
            .take_while(is_word)
            .map(|t| lower(document, &t.span))
            .collect();
        if after.is_empty() {
            return tokens.get(i + 1).is_none_or(|t| ends_clause(&t.kind));
        }
        let forms_after: Vec<VerbForm> = after.iter().filter_map(|w| self.verb_form(w)).collect();
        let finite_after = forms_after.iter().any(|form| form.is_finite());

        if !finite_after
            && forms_after.contains(&VerbForm::Infinitive)
            && before
                .iter()
                .find(|w| !AFTER_EXISTS.contains(&w.as_str()))
                .is_some_and(|w| MAT.contains(&w.as_str()) || EXISTS.contains(&w.as_str()))
        {
            return true;
        }

        if !is_question(tokens) {
            return false;
        }
        let may_have_verb_after = after.iter().any(|w| self.may_be_verb(w));
        if DESCRIBED.iter().any(|stem| previous.starts_with(stem))
            || DESCRIBED_ADVERBS.contains(&previous)
        {
            return !may_have_verb_after;
        }

        // Does the clause before the word have a predicate that nothing after the word belongs to?
        let mut own_predicate = false;
        for (n, word) in before.iter().enumerate() {
            own_predicate |= match self.verb_form(word) {
                None => false,
                // `Nevieš kde býva?`, `Chceš vedieť prečo?`
                Some(
                    VerbForm::Infinitive
                    | VerbForm::Past { modal: false }
                    | VerbForm::Personal { modal: false },
                ) => may_have_verb_after,
                // `Je jasné prečo neprišiel?`, but `To je kde?`, `Môžem kde zaparkovať?`
                Some(
                    VerbForm::Be { .. }
                    | VerbForm::Past { modal: true }
                    | VerbForm::Personal { modal: true },
                ) => finite_after,
                // `Vy ste kde boli?` is one predicate, `Ste si istí kde býva?` two. Past the
                // start of the clause `si` is mostly the pronoun (`Peter si prečo kupuje auto?`).
                Some(VerbForm::Auxiliary) => {
                    let endings: &[&str] = if PLURAL_AUXILIARIES.contains(&word.as_str()) {
                        &["li"]
                    } else {
                        &["l", "la", "lo"]
                    };
                    let joins = after.iter().any(|w| {
                        self.verb_form(w).is_some_and(VerbForm::is_past)
                            && endings.iter().any(|e| w.ends_with(e))
                    });
                    finite_after && !joins && (word != "si" || n + 1 == before.len())
                }
            };
        }
        if own_predicate {
            return false;
        }

        // `Dom kde bývaš patrí komu?`: two predicates after the word, so one is the main clause's.
        after
            .iter()
            .take_while(|w| {
                !CONJUNCTIONS.contains(&w.as_str()) && !CLAUSE_WORDS.contains(&w.as_str())
            })
            .filter(|w| self.verb_form(w).is_some_and(VerbForm::is_finite))
            .count()
            < 2
    }

    /// Does `či` at `tokens[i]` open a clause ("whether") rather than mean "or"
    /// (sk-spell/harper-sk#136)?
    fn opens_whether_clause(&self, document: &Document, tokens: &[&Token], i: usize) -> bool {
        let is_word = |t: &&&Token| matches!(t.kind, TokenKind::Word(_));
        // The words of the same clause before `či`, the nearest first.
        let before: Vec<String> = tokens[..i]
            .iter()
            .rev()
            .take_while(is_word)
            .map(|t| lower(document, &t.span))
            .collect();
        // Those after it. A number or a quotation mark does not end the clause.
        let after: Vec<String> = tokens[i + 1..]
            .iter()
            .take_while(|t| {
                matches!(
                    t.kind,
                    TokenKind::Word(_)
                        | TokenKind::Number(_)
                        | TokenKind::Punctuation(Punctuation::Quote(_))
                )
            })
            .filter(is_word)
            .map(|t| lower(document, &t.span))
            .collect();
        let (Some(previous), Some(next)) = (before.first(), after.first()) else {
            return false;
        };
        // `Vieš to či nie?` is "or not".
        if next == "nie" && after.len() == 1 {
            return false;
        }
        // `známe` is also a form of a verb ("we know"), but not in `známe či menej známe`.
        let finite_after = after
            .iter()
            .any(|w| !WHETHER_ADJECTIVES.contains(&w.as_str()) && self.may_be_finite(w));

        // `na to, či príde`, `To, či príde`, but `v tom či onom`.
        if WHETHER_TO.contains(&previous.as_str()) {
            let after_preposition = before
                .get(1)
                .is_some_and(|w| PREPOSITIONS.contains(&w.as_str()));
            let starts_sentence = previous == "to" && i == 1;
            if after_preposition || starts_sentence {
                return finite_after
                    && !next.starts_with("on")
                    && !WHETHER_TO.contains(&next.as_str());
            }
        }

        // `nie je jasné, či príde`, but `farby jasné či tmavé`, `o jedno či dve`.
        if WHETHER_ADJECTIVES.contains(&previous.as_str()) {
            let same = previous.starts_with("ist")
                && before
                    .get(1)
                    .is_some_and(|w| DEMONSTRATIVES.contains(&w.as_str()));
            let linked = before.iter().any(|w| {
                matches!(
                    self.verb_form(w),
                    Some(VerbForm::Be { .. } | VerbForm::Auxiliary)
                ) || LINKING_STEMS.iter().any(|stem| w.starts_with(stem))
            });
            return finite_after && linked && !same;
        }

        let Some(verb) = before.iter().find(|w| !CLITICS.contains(&w.as_str())) else {
            return false;
        };
        self.asks_whether(verb)
            .is_some_and(|form| !self.joins_verbs(verb, form, &after))
    }

    /// The form of `word`, when it is a verb of knowing, asking, finding out or deciding.
    fn asks_whether(&self, word: &str) -> Option<VerbForm> {
        const PERSONAL: VerbForm = VerbForm::Personal { modal: false };
        let positive = word.strip_prefix("ne").unwrap_or(word);
        let know = WHETHER_KNOW.contains(&positive);
        if !know && !WHETHER_STEMS.iter().any(|stem| positive.starts_with(stem)) {
            return None;
        }
        if let Some(form) = self.verb_form(word) {
            return Some(form);
        }
        if know {
            return Some(PERSONAL);
        }
        // `rozhodne` is also an adverb, and `zisti` has no word class in the dictionary.
        let chars: Vec<char> = word.chars().collect();
        let metadata = self.dictionary.get_word_metadata(&chars)?;
        let m = crate::morphology::of(&metadata);
        let noun = metadata.noun.is_some() || !m.noun.is_empty();
        let adjective = metadata.adjective.is_some() || !m.adjective.is_empty();
        let other = noun || adjective || metadata.adverb.is_some();
        (!m.verb.is_empty() && !noun || !other).then_some(PERSONAL)
    }

    /// Can `word` be the predicate of a clause? Unlike [`Self::verb_form`], this takes a word that
    /// can also be something else (`pustí`, `chutí`).
    fn may_be_finite(&self, word: &str) -> bool {
        if let Some(form) = self.verb_form(word) {
            return form.is_finite();
        }
        let chars: Vec<char> = word.chars().collect();
        GO.contains(&word)
            || !word.ends_with('ť')
                && self
                    .dictionary
                    .get_word_metadata(&chars)
                    .is_some_and(|m| !crate::morphology::of(&m).verb.is_empty())
    }

    /// Does `či` between `verb` and the words `after` it join two verbs: `potvrdiť či vyvrátiť`,
    /// `nevie či nechce`, `vie či nevie`? Two positive forms (`skúmajú či vyvíjajú lieky`) look
    /// the same as a clause (`pýta sa, či príde`), so they are not told apart.
    fn joins_verbs(&self, verb: &str, form: VerbForm, after: &[String]) -> bool {
        if form == VerbForm::Infinitive {
            return after.iter().find_map(|w| self.verb_form(w)) == Some(VerbForm::Infinitive);
        }
        // `Neviem, či to nestihnem`: a short word after `či` belongs to a clause of its own.
        let Some(other) = after.first() else {
            return false;
        };
        match (verb.strip_prefix("ne"), other.strip_prefix("ne")) {
            (None, Some(positive)) => positive == verb,
            (Some(positive), None) => positive == other,
            (Some(_), Some(_)) => match self.verb_form(other) {
                Some(VerbForm::Past { .. }) => matches!(form, VerbForm::Past { .. }),
                Some(VerbForm::Personal { .. }) => {
                    let (a, b) = (self.persons(verb), self.persons(other));
                    (0..3).any(|person| a[person] && b[person])
                }
                _ => false,
            },
            (None, None) => false,
        }
    }

    /// The persons the verb form `word` can be in.
    fn persons(&self, word: &str) -> [bool; 3] {
        let chars: Vec<char> = word.chars().collect();
        let verb = self
            .dictionary
            .get_word_metadata(&chars)
            .map(|m| crate::morphology::of(&m).verb)
            .unwrap_or_default();
        [0, 1, 2].map(|person| verb.has_person(person))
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

/// Does this token close the clause before it?
fn ends_clause(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Punctuation(
            Punctuation::Period
                | Punctuation::Question
                | Punctuation::Bang
                | Punctuation::Ellipsis
                | Punctuation::Comma
                | Punctuation::Semicolon
                | Punctuation::Colon
                | Punctuation::CloseRound
        )
    )
}

/// Does the sentence end with a question mark, on its own or in `?!`, `?“`, `?)`?
fn is_question(tokens: &[&Token]) -> bool {
    tokens
        .iter()
        .rev()
        .take_while(|t| matches!(t.kind, TokenKind::Punctuation(_)))
        .any(|t| matches!(t.kind, TokenKind::Punctuation(Punctuation::Question)))
}

impl<T: Dictionary> Linter for SlovakMissingComma<T> {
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
                    let Some(word) = self.clause_at(document, &tokens, i) else {
                        continue;
                    };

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
                            if BEFORE_ZE.contains(&previous.as_str())
                                || CLAUSE_WORDS.contains(&previous.as_str())
                            {
                                continue;
                            }
                            if tokens.get(i + 1).is_some_and(|next| {
                                AFTER_ZE.contains(&lower(document, &next.span).as_str())
                            }) {
                                continue;
                            }
                        }
                        ClauseWord::Subordinator if word == "či" => {
                            if !self.opens_whether_clause(document, &tokens, i) {
                                continue;
                            }
                        }
                        ClauseWord::Subordinator => {
                            if BEFORE_ZE.contains(&previous.as_str())
                                || BEFORE_SUBORDINATOR.contains(&previous.as_str())
                                || CLAUSE_WORDS.contains(&previous.as_str())
                            {
                                continue;
                            }
                            // `pokiaľ možno` ("if possible") is a fixed phrase, not a clause.
                            if word == "pokiaľ"
                                && tokens
                                    .get(i + 1)
                                    .is_some_and(|next| lower(document, &next.span) == "možno")
                            {
                                continue;
                            }
                            if matches!(word.as_str(), "kde" | "prečo")
                                && self.opens_no_clause(document, &tokens, i)
                            {
                                continue;
                            }
                            if word == "hoci"
                                && tokens.get(i + 1).is_some_and(|next| {
                                    AFTER_HOCI.contains(&lower(document, &next.span).as_str())
                                })
                            {
                                continue;
                            }
                        }
                        ClauseWord::Ktory | ClauseWord::PrepositionKtory => {
                            // `Spadá pod ktorý typ?`: in a question the pronoun asks.
                            if self.clause_word == ClauseWord::PrepositionKtory
                                && tokens.last().is_some_and(|t| {
                                    matches!(t.kind, TokenKind::Punctuation(Punctuation::Question))
                                })
                            {
                                continue;
                            }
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
            ClauseWord::Ze => self.language.pick(
            "Hľadá chýbajúcu čiarku pred spojkou že.",
            "Checks for a missing comma before the conjunction že",
        ),
            ClauseWord::Ktory => self.language.pick(
            "Hľadá chýbajúcu čiarku pred vzťažným zámenom ktorý.",
            "Checks for a missing comma before the relative pronoun ktorý",
        ),
            ClauseWord::PrepositionKtory => {
                self.language.pick(
            "Hľadá chýbajúcu čiarku pred predložkou so vzťažným zámenom ktorý.",
            "Checks for a missing comma before a preposition with the relative pronoun ktorý",
        )
            }
            ClauseWord::Subordinator => {
                self.language.pick(
            "Hľadá chýbajúcu čiarku pred spojkami aby, lebo, pretože, keďže, hoci, ak, kým a či.",
            "Checks for a missing comma before the conjunctions aby, lebo, pretože, keďže, hoci, ak, kým and či",
        )
            }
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
    fn flagged(rule: &mut impl Linter, text: &str) -> Vec<String> {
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
            &mut SlovakMissingComma::before_ze(slovak_dictionary(), MessageLanguage::Slovak),
            text,
        )
    }

    fn ktory(text: &str) -> Vec<String> {
        flagged(
            &mut SlovakMissingComma::before_ktory(slovak_dictionary(), MessageLanguage::Slovak),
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

    fn prep_ktory(text: &str) -> Vec<String> {
        flagged(
            &mut SlovakMissingComma::before_preposition_ktory(
                slovak_dictionary(),
                MessageLanguage::Slovak,
            ),
            text,
        )
    }

    fn subordinator(text: &str) -> Vec<String> {
        flagged(
            &mut SlovakMissingComma::before_subordinator(
                slovak_dictionary(),
                MessageLanguage::Slovak,
            ),
            text,
        )
    }

    #[test]
    fn no_comma_between_two_clause_words() {
        // Pravidlá slovenského pravopisu, VIII.2.4.1, item 10c: when a clause starts right after
        // another clause word, no comma goes between them.
        for text in [
            "To je pes, ktorý ak zbadá mačku, začne štekať.",
            "Napísal mu, aby ak bude mať čas, zavolal.",
            "Ukázal miesto, kde ak sa zotmie, môžeme prespať.",
            "Zostal doma, pretože keby odišiel, nikto by nepomohol.",
        ] {
            assert!(
                subordinator(text).is_empty(),
                "{text}: {:?}",
                subordinator(text)
            );
            assert!(ze(text).is_empty(), "{text}: {:?}", ze(text));
        }
        // A missing comma before the first clause word is still flagged.
        assert_eq!(
            subordinator("Napísal mu aby ak bude mať čas, zavolal."),
            ["mu"]
        );
    }

    #[test]
    fn a_missing_comma_before_a_preposition_with_ktory_is_flagged() {
        assert_eq!(prep_ktory("Je to mesto v ktorom bývam."), vec!["mesto"]);
        assert_eq!(
            prep_ktory("Samica kladie vajcia na ktorých sedí."),
            vec!["vajcia"]
        );
        assert_eq!(
            prep_ktory("Pozdravil ženu s ktorou sa stretol."),
            vec!["ženu"]
        );
    }

    #[test]
    fn a_preposition_with_ktory_that_has_its_comma_or_stands_inside_a_phrase_is_left_alone() {
        for text in [
            "Je to mesto, v ktorom bývam.",
            "V ktorom meste bývaš?",
            "Uložil zákaz v ktoromkoľvek subjekte.",
            "Získali trofej, v boji o ktorú zvíťazili.",
            "Bolo to v tej v ktorej bývam.",
            "Neviem, v ktorom meste býva.",
            "Ako zistíme, ktorý výrok spadá pod ktorý typ?",
            "Košťany sú ďaleko na ktorej planéte?",
        ] {
            assert_eq!(prep_ktory(text), Vec::<String>::new(), "{text}");
        }
    }

    #[test]
    fn a_missing_comma_before_a_subordinator_is_flagged() {
        assert_eq!(subordinator("Prosil ho aby prišiel."), vec!["ho"]);
        assert_eq!(subordinator("Neprišiel lebo bol chorý."), vec!["Neprišiel"]);
        assert_eq!(subordinator("Zavolaj mi ak budeš mať čas."), vec!["mi"]);
        assert_eq!(subordinator("Počkaj tu kým prídem."), vec!["tu"]);
        assert_eq!(subordinator("Išiel von hoci pršalo."), vec!["von"]);
        assert_eq!(subordinator("Daj vedieť keď prídeš."), vec!["vedieť"]);
        assert_eq!(subordinator("Je lepšie keď prší."), vec!["lepšie"]);
        assert_eq!(subordinator("Neviem kde je."), vec!["Neviem"]);
        assert_eq!(subordinator("Bolo by dobré keby prišiel."), vec!["dobré"]);
        assert_eq!(
            subordinator("Je nenáročná pokiaľ ide o vodu."),
            vec!["nenáročná"]
        );
        assert_eq!(subordinator("Je to dôvod prečo prišiel."), vec!["dôvod"]);
    }

    #[test]
    fn a_subordinator_with_its_comma_or_after_a_tied_word_is_left_alone() {
        for text in [
            "Prosil ho, aby prišiel.",
            "Čo ak nepríde?",
            "Pochybujem, že ak prišli, tak preto.",
            "Lenže ak nepríde, máme problém.",
            "Hroziť môže hoci aj 50 rokov.",
            "Prišiel a aby nezmeškal, bežal.",
            "Len ak bude pršať, zostaneme doma.",
            "Zvlášť ak ide o deti, treba byť opatrný.",
            "Jedine ak príde, zostaneme.",
            "Čiže aby sme sa tomu vyhli, vstaneme skoro.",
            "Miesto aby pomohol, odišiel.",
            "Obavam sa, ze ak ho nebudeme presadzovat, prehra.",
            "Aby to stihol, vstal skoro.",
            "Daj vedieť, keď prídeš.",
            "Keď prídeš, zavolaj.",
            "Prídem, aj keď prší.",
            "Ozvi sa až keď budeš doma.",
            "Pomôže len keď ho poprosíš.",
            "Takže keď prídeš, zavolaj.",
            "Napríklad keď prší, zostaneme doma.",
            "Nemajú kde spať.",
            "Nemáš prečo sa báť.",
            "Mali by pokiaľ možno zostať doma.",
            "Ved keby nebolo dažďa, išli by sme.",
            "Najlepší film, aký som kedy videl.",
            "Veď prečo nie?",
            "Kde je?",
        ] {
            assert_eq!(subordinator(text), Vec::<String>::new(), "{text}");
        }
    }

    #[test]
    fn a_question_word_of_the_only_clause_takes_no_comma() {
        // sk-spell/harper-sk#126
        for text in [
            "Ty si prečo neprišiel?",
            "Vy ste kde boli včera?",
            "Peter prečo neprišiel?",
            "Peter si prečo kupuje auto?",
            "My sme kde skončili?!",
            "Zajtra budeš kde spať?",
            "Auto môžem kde nechať?",
            "Auto je kde zaparkované?",
            "On je prečo smutný?",
            "Ty bývaš kde v Martine?",
            "Podľa teba prečo asi?",
            "Keď sme prišli, ty si kde bol?",
            "Prišli sme domov a ty si kde bol?",
        ] {
            assert_eq!(subordinator(text), Vec::<String>::new(), "{text}");
        }
    }

    #[test]
    fn a_question_with_a_subordinate_clause_is_still_flagged() {
        for (text, before) in [
            ("Nevieš prečo neprišiel?", "Nevieš"),
            ("Ty vieš kde je?", "vieš"),
            ("Vieš kde zaparkovať?", "Vieš"),
            ("Chceš vedieť prečo neprišiel?", "vedieť"),
            ("Povedal ti prečo neprišiel?", "ti"),
            ("Je jasné prečo neprišiel?", "jasné"),
            ("Si si istý kde býva?", "istý"),
            ("Ste si istí prečo neprišiel?", "istí"),
            ("Nejaký dôvod prečo neprišiel?", "dôvod"),
            ("Tam kde býva?", "Tam"),
            ("Firma kde robíš platí dobre?", "Firma"),
        ] {
            assert_eq!(subordinator(text), vec![before], "{text}");
        }
        assert_eq!(subordinator("Neviem prečo neprišiel."), vec!["Neviem"]);
        assert_eq!(subordinator("Dom kde bývam je starý."), vec!["Dom"]);
    }

    #[test]
    fn a_clause_word_without_a_clause_takes_no_comma() {
        // Pravidlá slovenského pravopisu, VIII.2.4.1, item 10, notes 1 and 2.
        for text in [
            "Hneval sa a nevedel prečo.",
            "Niekde to je, len neviem kde.",
            "Netuším prečo, ale funguje to.",
            "Povedal ti prečo?",
            "Kľúče sú neviem kde",
            "V tme nebolo kde zaparkovať.",
            "Nemali sme kde prespať.",
            "Nemáme kde „spať“.",
            "Niet prečo smútiť.",
        ] {
            assert_eq!(subordinator(text), Vec::<String>::new(), "{text}");
        }
        assert_eq!(subordinator("Jasné je kde býva."), vec!["je"]);
    }

    #[test]
    fn a_missing_comma_before_ci_that_means_whether_is_flagged() {
        // sk-spell/harper-sk#136
        for (text, before) in [
            ("Neviem či prídem.", "Neviem"),
            ("Nevieme či bude pršať.", "Nevieme"),
            ("Nevedel či má ísť domov.", "Nevedel"),
            ("Neviem či mám čas.", "Neviem"),
            ("Vieš či príde?", "Vieš"),
            ("Ktovie či to stihneme.", "Ktovie"),
            ("Musíme zistiť či motor funguje.", "zistiť"),
            ("Uvidíme či sa počasie zlepší.", "Uvidíme"),
            ("Spýtaj sa či prídu.", "sa"),
            ("Opýtal som sa ho či má čas.", "ho"),
            ("Nevedel som či mám ostať.", "som"),
            ("Nie je jasné či vlak príde.", "jasné"),
            ("Nie som si istý či je to pravda.", "istý"),
            ("Je mi jedno či prší.", "jedno"),
            ("Zostáva otázne či to stačí.", "otázne"),
            ("Prídem bez ohľadu na to či bude pršať.", "to"),
            ("Záleží na tom či máme čas.", "tom"),
            ("To či príde, je jedno.", "To"),
            ("Neviem či nepríde sestra.", "Neviem"),
            ("Neviem či to nestihnem skôr.", "Neviem"),
            ("Nie je jasné či ide o chybu.", "jasné"),
            ("Som zvedavá či pustí deti von.", "zvedavá"),
            ("Mesto rozhodne či cestu opraví.", "rozhodne"),
            ("Zisti či sú doma.", "Zisti"),
            ("Neviem či 10 eur stačí.", "Neviem"),
            ("Pýta sa či „nový“ znamená lepší.", "sa"),
        ] {
            assert_eq!(subordinator(text), vec![before], "{text}");
        }
    }

    #[test]
    fn ci_that_means_or_or_has_its_comma_is_left_alone() {
        for text in [
            "Neviem, či prídem.",
            "Spýtaj sa, či prídu.",
            "Príde dnes či zajtra.",
            "Dáš si kávu či čaj?",
            "Rozhodné či nerozhodné výsledky sú tu.",
            "Kontrola či pokuta ho neminie.",
            "Príde určite či pravdepodobne neskôr.",
            "Je to otázka či problém.",
            "Prijal rozhodnutie či stanovisko.",
            "Správu treba potvrdiť či vyvrátiť.",
            "Úlohou je kontrolovať či priamo riadiť výrobu.",
            "Nevie či nechce odpovedať.",
            "Nevedel či nechcel odpovedať.",
            "Vie či nevie, musí ísť.",
            "Vieš to či nie?",
            "Rozhodneš sa či nie?",
            "Zostalo jedno či dve miesta.",
            "Vzrástlo to o jedno či dve percentá.",
            "Kúpila jasné či tmavé farby.",
            "Meno je známe či menej známe.",
            "Je to isté či podobné riešenie, aké máme my.",
            "V tom či onom meste prší.",
            "Na to či ono sa zabudlo.",
        ] {
            assert_eq!(subordinator(text), Vec::<String>::new(), "{text}");
        }
    }

    #[test]
    fn the_message_names_the_clause_word() {
        let dictionary = slovak_dictionary();
        let document = Document::new("Dúfam že príde.", &PlainSlovak, &*dictionary);
        for (language, expected) in [
            (MessageLanguage::Slovak, "Pred „že“ chýba čiarka."),
            (MessageLanguage::English, "A comma is missing before “že”."),
        ] {
            let mut rule = SlovakMissingComma::before_ze(slovak_dictionary(), language);
            let messages: Vec<String> = rule
                .lint(&document)
                .into_iter()
                .map(|l| l.message)
                .collect();
            assert_eq!(messages, vec![expected.to_owned()]);
        }
    }
}
