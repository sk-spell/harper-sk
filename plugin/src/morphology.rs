//! The inflectional features of Slovak words: case, gender, number, animacy, person and the
//! imperative (sk-spell/harper-sk#31).
//!
//! `annotations.json` (built with `--morphology full`) describes them readably:
//!
//! ```json
//! "metadata": { "morphology": { "noun": { "case": "Vocative", "number": "Singular" } } }
//! ```
//!
//! The harper-core of the plugin branch has no Slavic morphology. It keeps 128 opaque bits per
//! entry ([`LanguageBits`]), merges two entries with a bitwise OR, and skips keys it does not
//! know without a word. So [`prepare`] rewrites every `"morphology"` object into its
//! `"language_bits"` before the core reads the file, and anything it cannot read is an error
//! rather than a feature that silently goes missing. The approach follows the German plugin
//! (Dronakurl/harper-german, `src/morphology`).
//!
//! Every reading a form can have gets a bit of its own, so the OR of two entries is the union
//! of their readings. The first word of the bits holds three agreements of 18 bits and the mood:
//!
//! | bits  | content                                                                     |
//! |-------|-----------------------------------------------------------------------------|
//! | 0–17  | noun: case 0–6, gender 7–9, number 10–11, animacy 12–14, person 15–17       |
//! | 18–35 | adjective, same layout                                                      |
//! | 36–53 | verb, same layout                                                           |
//! | 54    | imperative                                                                  |
//!
//! The second word is unused.

use harper_core::DictWordMetadata;
use serde_json::{Map, Value};

/// The values of each axis, in the order of their bits.
const CASES: &[&str] = &[
    "Nominative",
    "Genitive",
    "Dative",
    "Accusative",
    "Vocative",
    "Locative",
    "Instrumental",
];
const GENDERS: &[&str] = &["Masculine", "Feminine", "Neuter"];
const NUMBERS: &[&str] = &["Singular", "Plural"];
const ANIMACIES: &[&str] = &["Personal", "Animate", "Inanimate"];
const PERSONS: &[&str] = &["First", "Second", "Third"];

/// Each axis: its key in `annotations.json`, its values and its first bit in an agreement.
const AXES: &[(&str, &[&str], u32)] = &[
    ("case", CASES, 0),
    ("gender", GENDERS, 7),
    ("number", NUMBERS, 10),
    ("animacy", ANIMACIES, 12),
    ("person", PERSONS, 15),
];
const AGREEMENT_BITS: u32 = 18;

/// The parts of speech that carry an agreement, and the first bit of each.
const SLOTS: &[(&str, u32)] = &[("noun", 0), ("adjective", 18), ("verb", 36)];
const IMPERATIVE: u32 = 54;

pub const NOMINATIVE: usize = 0;
pub const GENITIVE: usize = 1;
pub const VOCATIVE: usize = 4;
pub const SINGULAR: usize = 0;
pub const PLURAL: usize = 1;
pub const SECOND: usize = 1;
pub const FEMININE: usize = 1;
pub const NEUTER: usize = 2;

/// The readings of one part of speech: a bit per value on every axis. An axis with no bit set
/// is unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Agreement(u32);

impl Agreement {
    fn axis(self, name: &str) -> u32 {
        let (_, values, at) = AXES.iter().find(|(n, ..)| *n == name).unwrap();
        self.0 >> at & ((1 << values.len()) - 1)
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Whether the form can be in the case with this index in [`CASES`].
    pub fn has_case(self, case: usize) -> bool {
        self.axis("case") & 1 << case != 0
    }

    /// Whether the form can be of the gender with this index in [`GENDERS`].
    pub fn has_gender(self, gender: usize) -> bool {
        self.axis("gender") & 1 << gender != 0
    }

    pub fn has_number(self, number: usize) -> bool {
        self.axis("number") & 1 << number != 0
    }

    pub fn has_person(self, person: usize) -> bool {
        self.axis("person") & 1 << person != 0
    }

    /// The only person the form can have, when it is known.
    pub fn only_person(self, person: usize) -> bool {
        self.axis("person") == 1 << person
    }

    /// Whether the form names a person (`animacy: Personal`, masculine nouns only).
    pub fn is_personal(self) -> bool {
        self.axis("animacy") & 1 != 0
    }
}

/// The morphology of a word: every reading its forms have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Morphology {
    pub noun: Agreement,
    pub adjective: Agreement,
    pub verb: Agreement,
    pub imperative: bool,
}

/// What the bits of `metadata` say.
pub fn of(metadata: &DictWordMetadata) -> Morphology {
    let word = metadata.language_bits.0[0];
    let slot = |at: u32| Agreement((word >> at & ((1 << AGREEMENT_BITS) - 1)) as u32);
    Morphology {
        noun: slot(0),
        adjective: slot(18),
        verb: slot(36),
        imperative: word & 1 << IMPERATIVE != 0,
    }
}

/// `annotations` with every `"morphology"` object replaced by its `"language_bits"`.
pub fn prepare(annotations: &str) -> Result<String, String> {
    let mut value: Value = serde_json::from_str(annotations).map_err(|e| e.to_string())?;
    rewrite(&mut value)?;
    Ok(value.to_string())
}

fn rewrite(value: &mut Value) -> Result<(), String> {
    match value {
        Value::Object(object) => {
            if let Some(morphology) = object.remove("morphology") {
                replace(object, &morphology)?;
            }
            object.values_mut().try_for_each(rewrite)
        }
        Value::Array(items) => items.iter_mut().try_for_each(rewrite),
        _ => Ok(()),
    }
}

fn replace(object: &mut Map<String, Value>, morphology: &Value) -> Result<(), String> {
    let bits = encode(morphology).map_err(|e| format!("morphology {morphology}: {e}"))?;
    if bits == 0 {
        return Err(format!("morphology {morphology} says nothing"));
    }
    if object.contains_key("language_bits") {
        return Err(format!("morphology {morphology} next to language_bits"));
    }
    object.insert("language_bits".to_owned(), Value::from(vec![bits, 0]));
    Ok(())
}

/// One `"morphology"` object as the first word of its bits.
fn encode(morphology: &Value) -> Result<u64, String> {
    let object = morphology.as_object().ok_or("not an object")?;
    let mut word = 0u64;
    for (key, value) in object {
        if key == "mood" {
            match value.as_str() {
                Some("Imperative") => word |= 1 << IMPERATIVE,
                _ => return Err(format!("unknown mood {value}")),
            }
            continue;
        }
        let (_, at) = SLOTS
            .iter()
            .find(|(slot, _)| slot == key)
            .ok_or_else(|| format!("unknown part of speech {key}"))?;
        let features = value
            .as_object()
            .ok_or_else(|| format!("{key} is not an object"))?;
        for (axis, value) in features {
            let (_, values, bit) = AXES
                .iter()
                .find(|(name, ..)| name == axis)
                .ok_or_else(|| format!("unknown axis {axis}"))?;
            let names: Vec<&Value> = match value {
                Value::Array(list) => list.iter().collect(),
                one => vec![one],
            };
            for name in names {
                let index = values
                    .iter()
                    .position(|v| Some(*v) == name.as_str())
                    .ok_or_else(|| format!("unknown {axis} {name}"))?;
                word |= 1 << (at + bit + index as u32);
            }
        }
    }
    Ok(word)
}

#[cfg(test)]
mod tests {
    use harper_core::spell::Dictionary;

    use super::*;
    use crate::spell::{ANNOTATIONS, slovak_dictionary};

    fn bits(json: &str) -> u64 {
        encode(&serde_json::from_str(json).unwrap()).unwrap()
    }

    #[test]
    fn a_morphology_object_becomes_bits_harper_reads() {
        let json = prepare(r#"{"noun":{},"morphology":{"noun":{"case":"Vocative"}}}"#).unwrap();
        assert!(!json.contains("morphology"), "{json}");
        let metadata: DictWordMetadata = serde_json::from_str(&json).unwrap();
        assert!(metadata.noun.is_some());
        let morphology = of(&metadata);
        assert!(morphology.noun.has_case(VOCATIVE));
        assert!(!morphology.noun.has_case(NOMINATIVE));
        assert!(morphology.verb.is_empty());
    }

    #[test]
    fn every_axis_and_slot_has_its_own_bits() {
        assert_eq!(bits(r#"{"noun":{"case":"Nominative"}}"#), 1);
        assert_eq!(bits(r#"{"adjective":{"case":"Nominative"}}"#), 1 << 18);
        assert_eq!(bits(r#"{"verb":{"person":"Third"}}"#), 1 << (36 + 15 + 2));
        assert_eq!(bits(r#"{"mood":"Imperative"}"#), 1 << 54);
        assert_eq!(
            bits(r#"{"noun":{"case":["Genitive","Accusative"]}}"#),
            0b1010
        );
        // The last bit of the verb slot ends below the imperative.
        assert!(
            bits(
                r#"{"verb":{"case":"Instrumental","gender":"Neuter","number":"Plural","animacy":"Inanimate","person":"Third"}}"#
            ) < 1 << 54
        );
    }

    /// The core would skip what it cannot read, so this must not.
    #[test]
    fn what_cannot_be_read_is_an_error() {
        assert!(prepare(r#"{"morphology":{"pronoun":{}}}"#).is_err());
        assert!(prepare(r#"{"morphology":{"noun":{"degree":"Comparative"}}}"#).is_err());
        assert!(prepare(r#"{"morphology":{"noun":{"case":"Ablative"}}}"#).is_err());
        assert!(prepare(r#"{"morphology":{"mood":"Conditional"}}"#).is_err());
        assert!(prepare(r#"{"morphology":{}}"#).is_err());
    }

    /// Every `"morphology"` in the real file is understood.
    #[test]
    fn the_slovak_annotations_are_all_rewritten() {
        let json = prepare(ANNOTATIONS).unwrap();
        assert!(!json.contains("\"morphology\""));
        assert!(json.contains("language_bits"));
    }

    /// The dictionary carries the readings (the pack is built from the prepared annotations).
    #[test]
    fn the_dictionary_knows_person_mood_and_case() {
        let dictionary = slovak_dictionary();
        let get = |w: &str| {
            let w: Vec<char> = w.chars().collect();
            of(&dictionary.get_word_metadata(&w).unwrap())
        };
        assert!(get("máš").verb.only_person(SECOND), "{:?}", get("máš"));
        assert!(get("prídeš").verb.only_person(SECOND));
        assert!(get("príde").verb.has_person(2));
        assert!(!get("príde").verb.has_person(SECOND));
        assert!(get("rob").imperative, "{:?}", get("rob"));
        assert!(!get("robíš").imperative);
        // A name: the vocative of most Slovak names is written like the nominative.
        assert!(get("Peter").noun.has_case(NOMINATIVE));
        assert!(get("ženu").noun.has_case(3));
    }
}
