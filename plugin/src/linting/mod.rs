//! Slovak linters.

pub mod missing_comma;
pub mod preposition_case;
pub mod relative_clause;
pub mod slovak_spell_check;
pub mod typography;
pub mod vocalization;
pub mod weir_rules;
pub mod written_forms;

use std::sync::Arc;

use harper_core::linting::LintGroup;
use harper_core::spell::Dictionary;

use missing_comma::SlovakMissingComma;
use preposition_case::SlovakPrepositionCase;
use relative_clause::SlovakCommaAfterRelativeClause;
use slovak_spell_check::SlovakSpellCheck;
use typography::{
    SlovakDash, SlovakDateSpace, SlovakDecimalComma, SlovakGreetingComma, SlovakNumberUnit,
    SlovakOrdinalSpace, SlovakQuotationMarks, SlovakSentenceStart, SlovakSpacing,
    SlovakStraightQuotes, SlovakThousandsSpace, SlovakTimePoint, SlovakVocativeComma,
};
use vocalization::SlovakVocalization;
use written_forms::{SlovakCommaBeforeListEnding, SlovakNumeralEnding};

use crate::messages::MessageLanguage;

/// Every Slovak linter, all enabled, checking words against `dictionary` and writing its
/// messages in `language`.
pub fn new_curated_slovak(
    dictionary: Arc<impl Dictionary + 'static>,
    language: MessageLanguage,
) -> LintGroup {
    let mut group = LintGroup::empty();
    group.merge_from(weir_rules::lint_group(language));
    group.add(
        "SlovakVocalization",
        SlovakVocalization::in_language(dictionary.clone(), language),
    );
    group.add(
        "SlovakPrepositionCase",
        SlovakPrepositionCase::in_language(dictionary.clone(), language),
    );
    group.add(
        "SlovakCommaBeforeZe",
        SlovakMissingComma::before_ze(dictionary.clone(), language),
    );
    group.add(
        "SlovakCommaBeforeKtory",
        SlovakMissingComma::before_ktory(dictionary.clone(), language),
    );
    group.add(
        "SlovakCommaBeforePrepositionKtory",
        SlovakMissingComma::before_preposition_ktory(dictionary.clone(), language),
    );
    group.add(
        "SlovakCommaBeforeSubordinator",
        SlovakMissingComma::before_subordinator(dictionary.clone(), language),
    );
    group.add(
        "SlovakCommaAfterRelativeClause",
        SlovakCommaAfterRelativeClause::in_language(dictionary.clone(), language),
    );
    group.add(
        "SlovakCommaBeforeListEnding",
        SlovakCommaBeforeListEnding::in_language(language),
    );
    group.add(
        "SlovakNumeralEnding",
        SlovakNumeralEnding::in_language(language),
    );
    group.add("SlovakSpacing", SlovakSpacing::in_language(language));
    group.add(
        "SlovakSentenceStart",
        SlovakSentenceStart::in_language(dictionary.clone(), language),
    );
    group.add(
        "SlovakQuotationMarks",
        SlovakQuotationMarks::in_language(dictionary.clone(), language),
    );
    group.add(
        "SlovakStraightQuotes",
        SlovakStraightQuotes::in_language(language),
    );
    group.add(
        "SlovakNumberUnit",
        SlovakNumberUnit::in_language(dictionary.clone(), language),
    );
    group.add(
        "SlovakDecimalComma",
        SlovakDecimalComma::in_language(dictionary.clone(), language),
    );
    group.add(
        "SlovakThousandsSpace",
        SlovakThousandsSpace::in_language(dictionary.clone(), language),
    );
    group.add(
        "SlovakOrdinalSpace",
        SlovakOrdinalSpace::in_language(dictionary.clone(), language),
    );
    group.add(
        "SlovakDateSpace",
        SlovakDateSpace::in_language(dictionary.clone(), language),
    );
    group.add(
        "SlovakTimePoint",
        SlovakTimePoint::in_language(dictionary.clone(), language),
    );
    group.add(
        "SlovakDash",
        SlovakDash::in_language(dictionary.clone(), language),
    );
    group.add(
        "SlovakGreetingComma",
        SlovakGreetingComma::in_language(language),
    );
    group.add(
        "SlovakVocativeComma",
        SlovakVocativeComma::in_language(dictionary.clone(), language),
    );
    group.add(
        "SlovakSpellCheck",
        SlovakSpellCheck::in_language(dictionary, language),
    );
    group.set_all_rules_to(Some(true));
    for rule in DEFAULT_OFF {
        group.config.set_rule_enabled(rule, false);
    }
    group
}

/// Rules that are off until the user switches them on: straight quotation marks are often
/// meant (code, technical text), and so are dates without spaces (forms, tables) and times with a colon.
pub const DEFAULT_OFF: &[&str] = &["SlovakStraightQuotes", "SlovakDateSpace", "SlovakTimePoint"];

/// The themes the rules are listed under in a host's settings, like the categories of the
/// English rules: `(label, description, rules)`. The labels are Slovak, the language of the
/// module, because the host asks for them before it says which language its interface uses.
pub const RULE_GROUPS: &[(&str, &str, &[&str])] = &[
    (
        "Pravopis",
        "Slová, ktoré slovník nepozná.",
        &["SlovakSpellCheck"],
    ),
    (
        "Predložky",
        "Tvar predložky podľa nasledujúceho slova (so, zo, ku, vo) a predložka s alebo z podľa pádu.",
        &["SlovakVocalization", "SlovakPrepositionCase"],
    ),
    (
        "Čiarky",
        "Chýbajúce a nadbytočné čiarky vo vete.",
        &[
            "SlovakCommaBeforeZe",
            "SlovakCommaBeforeKtory",
            "SlovakCommaBeforePrepositionKtory",
            "SlovakCommaBeforeSubordinator",
            "SlovakCommaAfterRelativeClause",
            "SlovakCommaBeforeListEnding",
            "SlovakGreetingComma",
            "SlovakVocativeComma",
        ],
    ),
    (
        "Čísla a dátumy",
        "Zápis čísel, jednotiek a dátumov.",
        &[
            "SlovakNumeralEnding",
            "SlovakNumberUnit",
            "SlovakDecimalComma",
            "SlovakThousandsSpace",
            "SlovakOrdinalSpace",
            "SlovakDateSpace",
            "SlovakTimePoint",
        ],
    ),
    (
        "Medzery a typografia",
        "Medzery medzi slovami a pri interpunkcii, úvodzovky, pomlčka.",
        &[
            "SlovakSpacing",
            "SlovakQuotationMarks",
            "SlovakStraightQuotes",
            "SlovakDash",
        ],
    ),
    (
        "Veľké písmená",
        "Veľké písmeno na začiatku vety.",
        &["SlovakSentenceStart"],
    ),
    ("Zámeny a väzby", "Nesprávne spojenia slov.", &["VDnes"]),
];

/// The names the rules are listed under in a host's settings, `(rule, label)`. Slovak, like the
/// labels of [`RULE_GROUPS`] and for the same reason.
pub const RULE_LABELS: &[(&str, &str)] = &[
    ("SlovakSpellCheck", "Preklepy"),
    ("SlovakVocalization", "Tvar predložiek s, z, k, v"),
    ("SlovakPrepositionCase", "Predložka s alebo z podľa pádu"),
    ("SlovakCommaBeforeZe", "Čiarka pred „že“"),
    ("SlovakCommaBeforeKtory", "Čiarka pred „ktorý“"),
    (
        "SlovakCommaBeforePrepositionKtory",
        "Čiarka pred predložkou s „ktorý“",
    ),
    (
        "SlovakCommaBeforeSubordinator",
        "Čiarka pred spojkou (aby, lebo, ak…)",
    ),
    (
        "SlovakCommaAfterRelativeClause",
        "Čiarka na konci vloženej vety",
    ),
    (
        "SlovakCommaBeforeListEnding",
        "Bez čiarky pred atď., a pod.",
    ),
    ("SlovakGreetingComma", "Čiarka za pozdravom pred oslovením"),
    ("SlovakVocativeComma", "Čiarka za oslovením"),
    ("SlovakNumeralEnding", "Číslovky s koncovkou (20-tich)"),
    ("SlovakNumberUnit", "Medzera pred %, °C, € a jednotkou"),
    ("SlovakDecimalComma", "Desatinná čiarka namiesto bodky"),
    ("SlovakThousandsSpace", "Medzera v tisícoch namiesto bodky"),
    ("SlovakOrdinalSpace", "Medzera za radovou číslovkou"),
    ("SlovakDateSpace", "Medzery v dátume (1. 5. 2026)"),
    ("SlovakTimePoint", "Bodka v zápise času (15.30 hod.)"),
    ("SlovakSpacing", "Medzery medzi slovami a pri interpunkcii"),
    ("SlovakQuotationMarks", "Nesprávne úvodzovky (“…”, „…”)"),
    ("SlovakStraightQuotes", "Rovné úvodzovky"),
    ("SlovakDash", "Pomlčka namiesto spojovníka"),
    ("SlovakSentenceStart", "Veľké písmeno na začiatku vety"),
    ("VDnes", "„v dnes“ namiesto „dnes“"),
];
