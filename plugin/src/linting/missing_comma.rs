//! A missing comma before a word that opens a subordinate clause: `Dúfam že príde` for
//! `Dúfam, že príde` (sk-spell/harper-sk#43) and `Ľudia ktorí odišli` for `Ľudia, ktorí odišli`
//! (sk-spell/harper-sk#44).
//!
//! Both rules need no grammatical case. They flag the clause word when the word right before it
//! carries no comma, except where Slovak writes none: after a preposition (the comma then goes
//! before the preposition: `s ktorým`), after a coordinating conjunction or a particle tied to
//! the clause word (`a že`, `len že`, `nielen že`, `a ktorý`), and in a few fixed phrases.

use harper_core::linting::{Lint, LintKind, Linter, Suggestion};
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
/// open a clause too (`Neviem, kde je`, `dôvod, prečo prišiel`), except after `mať` with an
/// infinitive (`nemajú kde spať`, see [`MAT`]). `keby`, `pokiaľ` (not in `pokiaľ možno`) and
/// `akonáhle` open a clause as well.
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

/// Words after `hoci` that make it the particle "even": `hoci aj 50 rokov`.
const AFTER_HOCI: &[&str] = &["aj", "len", "i", "už"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClauseWord {
    Ze,
    Ktory,
    PrepositionKtory,
    Subordinator,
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

    /// The comma before a preposition with `ktorý`: `mesto, v ktorom` (sk-spell/harper-sk#45).
    pub fn before_preposition_ktory(language: MessageLanguage) -> Self {
        Self {
            clause_word: ClauseWord::PrepositionKtory,
            language,
        }
    }

    /// The comma before `aby`, `lebo`, `pretože`, `keďže`, `hoci`, `ak`, `kým`, `keď`, `kde`,
    /// `prečo`, `keby`, `pokiaľ` and `akonáhle`.
    pub fn before_subordinator(language: MessageLanguage) -> Self {
        Self {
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
            ClauseWord::Subordinator => SUBORDINATORS.contains(&word.as_str()).then_some(word),
            ClauseWord::PrepositionKtory => {
                let next = tokens.get(i + 1)?;
                let pronoun = text(document, &next.span);
                (PREPOSITIONS.contains(&word.as_str()) && KTORY_ALL.contains(&pronoun.as_str()))
                    .then(|| format!("{word} {pronoun}"))
            }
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
                                && MAT.contains(&previous.as_str())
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
            "Hľadá chýbajúcu čiarku pred spojkami aby, lebo, pretože, keďže, hoci, ak a kým.",
            "Checks for a missing comma before the conjunctions aby, lebo, pretože, keďže, hoci, ak and kým",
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

    fn prep_ktory(text: &str) -> Vec<String> {
        flagged(
            &mut SlovakMissingComma::before_preposition_ktory(MessageLanguage::Slovak),
            text,
        )
    }

    fn subordinator(text: &str) -> Vec<String> {
        flagged(
            &mut SlovakMissingComma::before_subordinator(MessageLanguage::Slovak),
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
