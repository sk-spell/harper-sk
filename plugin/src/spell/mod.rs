//! The Slovak dictionary and suggestion hints.

pub mod automaton_dict;
mod expand;
pub mod frequency;

use std::borrow::Cow;
use std::sync::{Arc, LazyLock};

use harper_core::spell::SuggestionHints;
use harper_core::spell::rune::{AttributeList, parse_word_list};

use automaton_dict::{AutomatonDictionary, PackBuilder};
use expand::expand_in_blocks;

/// The word list (`dictionary.dict`) the plugin is built with.
pub const WORD_LIST: &str = include_str!(env!("SK_DICT_FILE"));
/// The affixes, properties and suggestion hints (`annotations.json`).
pub const ANNOTATIONS: &str = include_str!(env!("SK_ANNOTATIONS_FILE"));
/// The dictionary pack baked in by `build.rs`, or empty.
static PACK: &[u8] = include_bytes!(env!("SK_PACK_FILE"));
/// Known while compiling, so that a module with a pack carries neither the word list nor the
/// code that expands it.
const HAS_PACK: bool = !include_bytes!(env!("SK_PACK_FILE")).is_empty();

/// What a pack must have been built from to be used: the data and the code that lays it out
/// (computed by `build.rs`).
pub fn pack_stamp() -> u64 {
    env!("SK_PACK_STAMP").parse().unwrap()
}

/// The affixes and properties, with the morphology turned into language bits.
pub fn attributes() -> AttributeList {
    let annotations = crate::morphology::prepare(ANNOTATIONS)
        .unwrap_or_else(|e| panic!("Failed to read the Slovak morphology: {e}"));
    AttributeList::parse(&annotations).expect("Failed to parse the Slovak annotations")
}

/// The word list expanded through the annotations, written as a pack (see `just bake-pack`).
pub fn bake_pack() -> Vec<u8> {
    let words = parse_word_list(WORD_LIST).expect("Failed to parse the Slovak word list");
    let mut pack = PackBuilder::default();
    expand_in_blocks(&attributes(), &words, |entry| pack.push(entry));
    pack.finish(pack_stamp())
}

static DICTIONARY: LazyLock<Arc<AutomatonDictionary>> = LazyLock::new(|| {
    let pack = if HAS_PACK {
        Cow::Borrowed(PACK)
    } else {
        Cow::Owned(bake_pack())
    };
    Arc::new(AutomatonDictionary::from_pack(pack, pack_stamp()).expect("a pack of this build"))
});

/// The Slovak dictionary, built once.
pub fn slovak_dictionary() -> Arc<AutomatonDictionary> {
    Arc::clone(&DICTIONARY)
}

/// Whether the dictionary comes from a baked pack rather than from expanding the word list.
pub fn has_pack() -> bool {
    HAS_PACK
}

static HINTS: LazyLock<SuggestionHints> = LazyLock::new(|| {
    SuggestionHints::from_annotations_json(ANNOTATIONS)
        .unwrap_or_else(|e| panic!("Failed to read the Slovak suggestion hints: {e}"))
});

/// The suggestion hints (REP, MAP, KEY, TRY) imported from `sk_SK.aff` into the `suggestions`
/// section of `annotations.json`.
pub fn slovak_suggestion_hints() -> &'static SuggestionHints {
    &HINTS
}
