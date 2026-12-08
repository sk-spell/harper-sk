//! Slovak linters.

pub mod missing_comma;
pub mod slovak_spell_check;
pub mod vocalization;
pub mod weir_rules;
pub mod written_forms;

use std::sync::Arc;

use harper_core::linting::LintGroup;
use harper_core::spell::Dictionary;

use missing_comma::SlovakMissingComma;
use slovak_spell_check::SlovakSpellCheck;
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
        "SlovakCommaBeforeZe",
        SlovakMissingComma::before_ze(language),
    );
    group.add(
        "SlovakCommaBeforeKtory",
        SlovakMissingComma::before_ktory(language),
    );
    group.add(
        "SlovakCommaBeforePrepositionKtory",
        SlovakMissingComma::before_preposition_ktory(language),
    );
    group.add(
        "SlovakCommaBeforeSubordinator",
        SlovakMissingComma::before_subordinator(language),
    );
    group.add(
        "SlovakCommaBeforeListEnding",
        SlovakCommaBeforeListEnding::in_language(language),
    );
    group.add(
        "SlovakNumeralEnding",
        SlovakNumeralEnding::in_language(language),
    );
    group.add(
        "SlovakSpellCheck",
        SlovakSpellCheck::in_language(dictionary, language),
    );
    group.set_all_rules_to(Some(true));
    group
}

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
        "Tvar predložky podľa nasledujúceho slova (so, zo, ku, vo).",
        &["SlovakVocalization"],
    ),
    (
        "Čiarky",
        "Chýbajúce a nadbytočné čiarky vo vete.",
        &[
            "SlovakCommaBeforeZe",
            "SlovakCommaBeforeKtory",
            "SlovakCommaBeforePrepositionKtory",
            "SlovakCommaBeforeSubordinator",
            "SlovakCommaBeforeListEnding",
        ],
    ),
    (
        "Čísla a dátumy",
        "Zápis čísel, jednotiek a dátumov.",
        &["SlovakNumeralEnding"],
    ),
    ("Zámeny a väzby", "Nesprávne spojenia slov.", &["VDnes"]),
];
