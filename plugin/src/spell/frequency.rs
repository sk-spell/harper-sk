//! How common a Slovak word form is, in four coarse classes.
//!
//! The classes come from `data/frequency/classes.tsv` (CC BY-SA 4.0, derived from the
//! OpenSubtitles frequency list; see `data/frequency/README.md`), which `build.rs` turns into
//! an FST map.

use std::sync::LazyLock;

use fst::Map;

static CLASSES: LazyLock<Map<&'static [u8]>> = LazyLock::new(|| {
    Map::new(&include_bytes!(env!("SK_FREQUENCY_FST"))[..])
        .expect("the frequency classes built by build.rs")
});

/// How common `word` is: 3 for the most frequent forms, then 2 and 1, and 0 for a form that is
/// rare or not listed. Letter case is ignored.
pub fn frequency_class(word: &[char]) -> u8 {
    let lower: String = word.iter().flat_map(|c| c.to_lowercase()).collect();
    CLASSES.get(lower).map_or(0, |class| class as u8)
}

#[cfg(test)]
mod tests {
    use super::frequency_class;

    fn class(word: &str) -> u8 {
        frequency_class(&word.chars().collect::<Vec<_>>())
    }

    #[test]
    fn common_words_outrank_rare_ones() {
        assert_eq!(class("ľudia"), 3);
        assert!(class("lúdia") < class("ľudia"));
        assert_eq!(class("Ľudia"), 3);
    }

    #[test]
    fn unknown_words_have_class_zero() {
        assert_eq!(class("qxzqxzqxzqxz"), 0);
    }
}
