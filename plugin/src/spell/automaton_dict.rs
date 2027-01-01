//! The expanded dictionary as one automaton.
//!
//! An FST maps every spelling in lowercase to a number, and the number stands for an *entry*:
//! the capitalizations the word is written in, each with its metadata. The Slovak word list has
//! hundreds of thousands of forms and about a thousand distinct entries, and the forms share
//! their stems and endings in the automaton, so nothing is stored per word: no text, no offsets
//! and no hash table.
//!
//! The dictionary is always read from a pack ([`PackBuilder`]), which is either compiled into
//! the module and then read where it is, or made from the word list at first use.
//!
//! Spellings that differ only in case are separate words, as in the core's
//! [`WordMap`](harper_core::spell::word_map::WordMap): *Šťastní* (a surname) and *šťastní*
//! (happy). It answers the [`Dictionary`] trait the way
//! [`FstDictionary`](harper_core::spell::FstDictionary) does, except that the metadata do not
//! say which lemma a form comes from (`derived_from`).

use std::borrow::Cow;
use std::ops::Range;
use std::sync::Mutex;

use fst::{IntoStreamer, Map as FstMap, Streamer};
use hashbrown::{HashMap, HashSet};

use harper_core::spell::fst_dictionary::build_dfa;
use harper_core::spell::word_map::WordMapEntry;
use harper_core::spell::{CanonicalWordId, Dictionary, FuzzyMatchResult};
use harper_core::{CharString, CharStringExt, DictWordMetadata};

/// One way of writing a word.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
struct Variant {
    /// Bit `i` is set when character `i` is a capital.
    capitals: u64,
    /// Index into the metadata.
    meta: u16,
}

/// The key of `word` in the automaton: folded the way the core folds a word for a lookup that
/// ignores case ([`CaseFoldedWordId`](harper_core::spell::CaseFoldedWordId)).
fn key_of(word: &[char]) -> String {
    word.normalized().to_lower().iter().collect()
}

/// `key` with the characters in `capitals` as capitals.
fn spell(key: &str, capitals: u64) -> CharString {
    key.chars()
        .enumerate()
        .map(|(i, c)| {
            if i < u64::BITS as usize && capitals >> i & 1 == 1 {
                c.to_uppercase().next().unwrap_or(c)
            } else {
                c
            }
        })
        .collect()
}

fn as_str(key: &[u8]) -> &str {
    std::str::from_utf8(key).expect("the keys are UTF-8")
}

/// See the [module documentation](self).
pub struct AutomatonDictionary {
    /// From a spelling in lowercase to its entry in `entries`.
    fst: FstMap<Cow<'static, [u8]>>,
    /// The variants of a word, in the order of their spellings.
    entries: Vec<Vec<Variant>>,
    /// Each distinct metadata value once.
    metas: Vec<DictWordMetadata>,
    /// The number of words, each capitalization counted.
    len: usize,
    /// Every [`SAMPLE`]th key with the number of words before it, to find a word by its place.
    samples: Vec<(usize, Box<[u8]>)>,
    /// The spellings that were asked for as `&[char]`, which is what the [`Dictionary`] trait
    /// hands out. Entries are never removed, so the references stay valid.
    lent: Mutex<HashSet<Box<[char]>>>,
    /// What [`Dictionary::cached_word_hash`] answers: the stamp of the pack.
    stamp: u64,
}

impl AutomatonDictionary {
    /// The variants of the word with this key, none if there is no such word.
    fn variants(&self, key: &str) -> &[Variant] {
        self.fst
            .get(key)
            .map_or(&[], |entry| &self.entries[entry as usize])
    }

    /// The variant spelled exactly `word`.
    fn exact(&self, word: &[char]) -> Option<&Variant> {
        let key = key_of(word);
        self.variants(&key)
            .iter()
            .find(|variant| spell(&key, variant.capitals)[..] == *word)
    }

    fn metadata(&self, variant: &Variant) -> &DictWordMetadata {
        &self.metas[variant.meta as usize]
    }

    /// `spelling`, kept for as long as the dictionary.
    fn lend(&self, spelling: &[char]) -> &[char] {
        let mut lent = self.lent.lock().unwrap_or_else(|e| e.into_inner());
        let chars: &[char] = lent.get_or_insert_with(spelling, |s: &[char]| s.into());
        let chars: *const [char] = chars;
        drop(lent);
        // SAFETY: the box is never removed while `self` lives, and a box's contents do not
        // move when the set grows.
        unsafe { &*chars }
    }

    /// Calls `visit` with the key and the variant of each word from the place `start` on, in
    /// the dictionary's order, until it answers `false`.
    fn walk(&self, start: usize, mut visit: impl FnMut(&str, &Variant) -> bool) {
        let after = self.samples.partition_point(|(place, _)| *place <= start);
        let Some((place, key)) = after.checked_sub(1).map(|i| &self.samples[i]) else {
            return;
        };
        let mut place = *place;
        let mut stream = self.fst.range().ge(key).into_stream();
        while let Some((key, entry)) = stream.next() {
            for variant in &self.entries[entry as usize] {
                if place >= start && !visit(as_str(key), variant) {
                    return;
                }
                place += 1;
            }
        }
    }

    /// The spellings of the words at the places in `range`, in the dictionary's order (that of
    /// the lowercase spellings); a range that runs past the end is cut short. For listing the
    /// dictionary page by page without walking it from the start each time.
    pub fn spellings(&self, range: Range<usize>) -> Vec<String> {
        let count = range.end.min(self.len).saturating_sub(range.start);
        let mut found = Vec::with_capacity(count);
        if count > 0 {
            self.walk(range.start, |key, variant| {
                found.push(spell(key, variant.capitals).iter().collect());
                found.len() < count
            });
        }
        found
    }

    /// The number of words.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Whether the dictionary has a word with the letters of `word`, whatever their diacritics
    /// and case: "dakujem" finds "ďakujem". `letter` gives a character without its diacritic,
    /// in lower case. One walk through the dictionary's index, no suggestions are worked out.
    pub fn has_word_but_for_diacritics(&self, word: &[char], letter: fn(char) -> char) -> bool {
        let word: Vec<char> = word.iter().map(|c| letter(*c)).collect();
        let automaton = SameLetters {
            word: &word,
            letter,
        };
        self.fst.search(automaton).into_stream().next().is_some()
    }
}

/// Accepts the spellings that have the letters of `word`, whatever their diacritics and case.
struct SameLetters<'a> {
    /// The word as [`letter`](Self::letter)s.
    word: &'a [char],
    letter: fn(char) -> char,
}

/// How far into the word a spelling has got, and the bytes of its character being read.
#[derive(Clone)]
struct LettersRead {
    letters: usize,
    partial: [u8; 4],
    len: usize,
    differs: bool,
}

impl fst::Automaton for SameLetters<'_> {
    type State = LettersRead;

    fn start(&self) -> LettersRead {
        LettersRead {
            letters: 0,
            partial: [0; 4],
            len: 0,
            differs: false,
        }
    }

    fn is_match(&self, state: &LettersRead) -> bool {
        !state.differs && state.len == 0 && state.letters == self.word.len()
    }

    fn can_match(&self, state: &LettersRead) -> bool {
        !state.differs
    }

    fn accept(&self, state: &LettersRead, byte: u8) -> LettersRead {
        let mut next = state.clone();
        if next.differs || next.len == 4 {
            next.differs = true;
            return next;
        }
        next.partial[next.len] = byte;
        next.len += 1;
        // A character is complete once its bytes are valid UTF-8.
        if let Ok(read) = std::str::from_utf8(&next.partial[..next.len]) {
            let c = read.chars().next().unwrap();
            if self.word.get(next.letters) == Some(&(self.letter)(c)) {
                next.letters += 1;
                next.len = 0;
            } else {
                next.differs = true;
            }
        }
        next
    }
}

impl Dictionary for AutomatonDictionary {
    fn contains_word(&self, word: &[char]) -> bool {
        self.fst.contains_key(key_of(word))
    }

    fn contains_word_str(&self, word: &str) -> bool {
        self.contains_word(&word.chars().collect::<CharString>())
    }

    fn contains_exact_word(&self, word: &[char]) -> bool {
        self.exact(&word.normalized()).is_some()
    }

    fn contains_exact_word_str(&self, word: &str) -> bool {
        self.contains_exact_word(&word.chars().collect::<CharString>())
    }

    /// The metadata of every capitalization of `word`, merged.
    fn get_word_metadata(&self, word: &[char]) -> Option<Cow<'_, DictWordMetadata>> {
        let (first, rest) = self.variants(&key_of(word)).split_first()?;
        let mut metadata = Cow::Borrowed(self.metadata(first));
        for variant in rest {
            metadata.to_mut().merge(self.metadata(variant));
        }
        Some(metadata)
    }

    fn get_word_metadata_str(&self, word: &str) -> Option<Cow<'_, DictWordMetadata>> {
        self.get_word_metadata(&word.chars().collect::<CharString>())
    }

    fn get_word_metadata_exact(&self, word: &[char]) -> Option<&DictWordMetadata> {
        self.exact(word).map(|variant| self.metadata(variant))
    }

    /// The distance of a word is the smaller one of those to `word` and to `word` in lowercase.
    ///
    /// The automaton is searched for `word` in lowercase. That misses nothing: two words that
    /// are near enough are still so when both are put in lowercase. A key without capitals is
    /// the word itself and its distance is known; for the others it is worked out.
    fn fuzzy_match(
        &'_ self,
        word: &[char],
        max_distance: u8,
        max_results: usize,
    ) -> Vec<FuzzyMatchResult<'_>> {
        let typed = word.normalized().to_string();
        let lower = typed.to_lowercase();
        let lower_dfa = build_dfa(max_distance, &lower);
        let typed_dfa = (typed != lower).then(|| build_dfa(max_distance, &typed));

        let mut found: Vec<(u8, CharString, &Variant)> = Vec::new();
        let mut stream = self.fst.search_with_state(&lower_dfa).into_stream();
        while let Some((key, entry, state)) = stream.next() {
            let key = as_str(key);
            for variant in &self.entries[entry as usize] {
                let spelling = spell(key, variant.capitals);
                let mut distance = lower_dfa.distance(state).to_u8();
                if variant.capitals != 0 {
                    let text = spelling.to_string();
                    distance = lower_dfa.eval(&text).to_u8();
                    if let Some(dfa) = &typed_dfa {
                        distance = distance.min(dfa.eval(&text).to_u8());
                    }
                }
                if (1..=max_distance).contains(&distance) {
                    found.push((distance, spelling, variant));
                }
            }
        }
        found.sort_unstable_by(|(a, x, _), (b, y, _)| a.cmp(b).then_with(|| x.cmp(y)));
        found.truncate(max_results);
        found
            .into_iter()
            .map(|(edit_distance, spelling, variant)| FuzzyMatchResult {
                word: self.lend(&spelling),
                edit_distance,
                metadata: Cow::Borrowed(self.metadata(variant)),
            })
            .collect()
    }

    fn fuzzy_match_str(
        &'_ self,
        word: &str,
        max_distance: u8,
        max_results: usize,
    ) -> Vec<FuzzyMatchResult<'_>> {
        self.fuzzy_match(
            &word.chars().collect::<CharString>(),
            max_distance,
            max_results,
        )
    }

    /// Decodes and keeps every word. Neither the module nor the core asks for it: a merged
    /// dictionary takes its fingerprint from [`Self::cached_word_hash`].
    fn words_iter(&self) -> Box<dyn Iterator<Item = &'_ [char]> + Send + '_> {
        let mut words = Vec::with_capacity(self.len);
        self.walk(0, |key, variant| {
            words.push(self.lend(&spell(key, variant.capitals)));
            true
        });
        Box::new(words.into_iter())
    }

    fn word_count(&self) -> usize {
        self.len
    }

    fn cached_word_hash(&self) -> Option<u64> {
        Some(self.stamp)
    }

    fn get_correct_capitalization_of(&self, word: &[char]) -> Option<&'_ [char]> {
        let key = key_of(word);
        match self.variants(&key) {
            [variant] => Some(self.lend(&spell(&key, variant.capitals))),
            _ => None,
        }
    }

    fn get_correct_capitalizations_of(
        &self,
        word: &[char],
    ) -> Box<dyn Iterator<Item = &[char]> + Send + '_> {
        let key = key_of(word);
        Box::new(
            self.variants(&key)
                .iter()
                .map(move |variant| self.lend(&spell(&key, variant.capitals))),
        )
    }

    /// Walks the whole dictionary: the ids of the words are not stored, because they are only
    /// good for looking up a lemma, and the metadata do not name any.
    fn get_word_from_id(&self, id: &CanonicalWordId) -> Option<&[char]> {
        let mut found = None;
        self.walk(0, |key, variant| {
            let spelling = spell(key, variant.capitals);
            if CanonicalWordId::from_word_chars(&spelling[..]) == *id {
                found = Some(self.lend(&spelling));
            }
            found.is_none()
        });
        found
    }

    fn find_words_with_prefix(&self, prefix: &[char]) -> Vec<Cow<'_, [char]>> {
        let start: String = prefix.iter().flat_map(|c| c.to_lowercase()).collect();
        let mut found = Vec::new();
        let mut stream = self.fst.range().ge(&start).into_stream();
        while let Some((key, entry)) = stream.next() {
            if !key.starts_with(start.as_bytes()) {
                break;
            }
            for variant in &self.entries[entry as usize] {
                let spelling = spell(as_str(key), variant.capitals);
                if spelling.starts_with(prefix) {
                    found.push(Cow::Owned(spelling.to_vec()));
                }
            }
        }
        found
    }

    fn find_words_with_common_prefix(&self, word: &[char]) -> Vec<Cow<'_, [char]>> {
        (1..=word.len())
            .map(|end| &word[..end])
            .filter(|start| self.exact(start).is_some())
            .map(|start| Cow::Owned(start.to_vec()))
            .collect()
    }
}

const PACK_MAGIC: &[u8; 4] = b"HSKA";
const PACK_FORMAT: u32 = 1;
/// How many keys lie between two of the places written down in a pack.
const SAMPLE: usize = 1024;

/// Collects the words of a dictionary and writes them as a pack.
#[derive(Default)]
pub struct PackBuilder {
    /// The key of each word and how it is written.
    words: Vec<(String, Variant)>,
    metas: Vec<DictWordMetadata>,
    meta_numbers: HashMap<DictWordMetadata, u16>,
}

impl PackBuilder {
    /// Add a word. Every spelling must be added once only.
    pub fn push(&mut self, entry: WordMapEntry) {
        let spelling = &entry.canonical_spelling[..];
        let key = key_of(spelling);
        let mut capitals = 0;
        for (i, _) in spelling
            .iter()
            .enumerate()
            .filter(|(_, c)| c.is_uppercase())
        {
            assert!(
                i < u64::BITS as usize,
                "a capital after the 64th character: {key}"
            );
            capitals |= 1 << i;
        }
        assert_eq!(
            spell(&key, capitals)[..],
            *spelling,
            "a spelling that does not come back from its key"
        );

        let mut metadata = entry.metadata;
        metadata.derived_from = Default::default();
        let meta = match self.meta_numbers.get(&metadata) {
            Some(&number) => number,
            None => {
                let number = u16::try_from(self.metas.len()).expect("fewer than 65,537 values");
                self.metas.push(metadata.clone());
                self.meta_numbers.insert(metadata, number);
                number
            }
        };
        self.words.push((key, Variant { capitals, meta }));
    }

    /// The pack: a header (magic, format, `stamp`, the number of words, the lengths of the three
    /// sections), the automaton, the metadata as JSON and the entries with the sampled keys.
    /// All numbers are little-endian.
    ///
    /// `stamp` identifies what the dictionary was made from; a pack is only read back when it
    /// is asked for with the same one.
    pub fn finish(self, stamp: u64) -> Vec<u8> {
        let Self {
            mut words, metas, ..
        } = self;
        let len = words.len();
        words.sort_unstable();
        let mut keys: Vec<(String, Vec<Variant>)> = Vec::new();
        for (key, variant) in words {
            match keys.last_mut() {
                Some((last, variants)) if *last == key => variants.push(variant),
                _ => keys.push((key, vec![variant])),
            }
        }
        for (key, variants) in &mut keys {
            variants.sort_by_cached_key(|variant| spell(key, variant.capitals));
        }

        // The commonest entries get the smallest numbers, which take the least room in the FST.
        let mut counts: HashMap<&[Variant], usize> = HashMap::new();
        for (_, variants) in &keys {
            *counts.entry(variants).or_default() += 1;
        }
        let mut entries: Vec<(&[Variant], usize)> = counts.into_iter().collect();
        entries.sort_unstable_by(|(a, m), (b, n)| n.cmp(m).then_with(|| a.cmp(b)));
        let numbers: HashMap<&[Variant], u64> = entries
            .iter()
            .zip(0..)
            .map(|((variants, _), number)| (*variants, number))
            .collect();

        let mut tables = Vec::new();
        put_u32(&mut tables, entries.len());
        for (variants, _) in &entries {
            put_u32(&mut tables, variants.len());
            for variant in *variants {
                tables.extend(variant.capitals.to_le_bytes());
                tables.extend(variant.meta.to_le_bytes());
            }
        }
        put_u32(&mut tables, keys.len().div_ceil(SAMPLE));
        let mut fst = fst::MapBuilder::memory();
        let mut place = 0;
        for (i, (key, variants)) in keys.iter().enumerate() {
            fst.insert(key, numbers[&variants[..]])
                .expect("the keys are sorted and occur once");
            if i % SAMPLE == 0 {
                put_u32(&mut tables, place);
                put_u32(&mut tables, key.len());
                tables.extend(key.as_bytes());
            }
            place += variants.len();
        }
        let fst = fst.into_inner().expect("in-memory FST build");
        let metas = serde_json::to_vec(&metas).expect("metadata serializes");

        let mut out = Vec::new();
        out.extend(PACK_MAGIC);
        out.extend(PACK_FORMAT.to_le_bytes());
        out.extend(stamp.to_le_bytes());
        for number in [len, fst.len(), metas.len(), tables.len()] {
            put_u32(&mut out, number);
        }
        for section in [fst, metas, tables] {
            out.extend(section);
        }
        out
    }
}

fn put_u32(out: &mut Vec<u8>, number: usize) {
    out.extend(
        u32::try_from(number)
            .expect("fits in 32 bits")
            .to_le_bytes(),
    );
}

/// Why a pack could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackError(pub &'static str);

impl std::fmt::Display for PackError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "unusable dictionary pack: {}", self.0)
    }
}

impl std::error::Error for PackError {}

/// Cuts a byte slice into the pieces a pack is made of, without ever reading past its end.
struct PackReader<'a>(&'a [u8]);

impl<'a> PackReader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], PackError> {
        let (head, tail) = self
            .0
            .split_at_checked(len)
            .ok_or(PackError("shorter than its header says"))?;
        self.0 = tail;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], PackError> {
        Ok(self.take(N)?.try_into().expect("take returns N bytes"))
    }

    fn u32(&mut self) -> Result<usize, PackError> {
        Ok(u32::from_le_bytes(self.array()?) as usize)
    }
}

impl AutomatonDictionary {
    /// Read a pack that [`PackBuilder::finish`] wrote for `stamp`.
    ///
    /// The automaton of a borrowed pack, one that is compiled into the module, stays where it
    /// is; the metadata and the entries, a few hundred kilobytes, are decoded. The sizes and
    /// the tables are checked, the automaton is not walked.
    pub fn from_pack(pack: Cow<'static, [u8]>, stamp: u64) -> Result<Self, PackError> {
        let mut reader = PackReader(&pack);
        if &reader.array::<4>()? != PACK_MAGIC {
            return Err(PackError("not a dictionary pack"));
        }
        if u32::from_le_bytes(reader.array()?) != PACK_FORMAT {
            return Err(PackError("written in another format"));
        }
        if u64::from_le_bytes(reader.array()?) != stamp {
            return Err(PackError(
                "made from another word list or by another version",
            ));
        }
        let len = reader.u32()?;
        let fst_len = reader.u32()?;
        let metas_len = reader.u32()?;
        let tables_len = reader.u32()?;
        let fst_start = pack.len() - reader.0.len();
        reader.take(fst_len)?;
        let metas: Vec<DictWordMetadata> = serde_json::from_slice(reader.take(metas_len)?)
            .map_err(|_| PackError("the metadata do not parse"))?;
        let mut tables = PackReader(reader.take(tables_len)?);
        if !reader.0.is_empty() {
            return Err(PackError("longer than its header says"));
        }

        let mut entries = Vec::new();
        for _ in 0..tables.u32()? {
            let mut variants = Vec::new();
            for _ in 0..tables.u32()? {
                let variant = Variant {
                    capitals: u64::from_le_bytes(tables.array()?),
                    meta: u16::from_le_bytes(tables.array()?),
                };
                if variant.meta as usize >= metas.len() {
                    return Err(PackError("a word points at metadata that are not there"));
                }
                variants.push(variant);
            }
            entries.push(variants);
        }
        let mut samples = Vec::new();
        for _ in 0..tables.u32()? {
            let place = tables.u32()?;
            let key_len = tables.u32()?;
            samples.push((place, tables.take(key_len)?.into()));
        }
        if !tables.0.is_empty() {
            return Err(PackError("the tables are longer than they say"));
        }

        let fst = match pack {
            Cow::Borrowed(pack) => Cow::Borrowed(&pack[fst_start..fst_start + fst_len]),
            Cow::Owned(pack) => Cow::Owned(pack[fst_start..fst_start + fst_len].to_vec()),
        };
        Ok(Self {
            fst: FstMap::new(fst).map_err(|_| PackError("the automaton is damaged"))?,
            entries,
            metas,
            len,
            samples,
            lent: Mutex::default(),
            stamp,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::spell::{WORD_LIST, attributes, bake_pack, pack_stamp, slovak_dictionary};
    use harper_core::spell::FstDictionary;
    use harper_core::spell::rune::parse_word_list;
    use harper_core::spell::word_map::WordMap;

    fn chars(word: &str) -> Vec<char> {
        word.chars().collect()
    }

    /// The word list expanded into a single map by the core, without the lemmas.
    fn one_shot_expansion() -> Vec<(CharString, DictWordMetadata)> {
        let mut map = WordMap::default();
        attributes().expand_annotated_words(parse_word_list(WORD_LIST).unwrap(), &mut map);
        map.into_iter()
            .map(|mut entry| {
                entry.metadata.derived_from = Default::default();
                (entry.canonical_spelling, entry.metadata)
            })
            .collect()
    }

    #[test]
    fn has_the_words_and_metadata_of_the_expansion_and_no_others() {
        let expected = one_shot_expansion();
        let dictionary = slovak_dictionary();
        assert_eq!(dictionary.len(), expected.len());
        let differing: Vec<String> = expected
            .iter()
            .filter(|(word, metadata)| dictionary.get_word_metadata_exact(word) != Some(metadata))
            .map(|(word, _)| word.to_string())
            .collect();
        assert!(
            differing.is_empty(),
            "{} of {} words differ, e.g. {:?}",
            differing.len(),
            expected.len(),
            &differing[..differing.len().min(8)]
        );

        // Listed page by page, every word comes once.
        let mut listed = Vec::new();
        while listed.len() < dictionary.len() {
            let page = dictionary.spellings(listed.len()..listed.len() + 70_001);
            assert!(!page.is_empty(), "stopped at {}", listed.len());
            listed.extend(page);
        }
        listed.sort_unstable();
        let mut words: Vec<String> = expected.iter().map(|(word, _)| word.to_string()).collect();
        words.sort_unstable();
        assert!(listed == words);
    }

    #[test]
    fn answers_like_the_fst_dictionary() {
        let expected = FstDictionary::new(one_shot_expansion());
        let dictionary = slovak_dictionary();
        assert_eq!(dictionary.word_count(), expected.word_count());
        for word in [
            "dom",
            "Dom",
            "DOM",
            "domm",
            "ťo",
            "chranit",
            "stastni",
            "Stastni",
            "ŠŤASTNÍ",
            "nezavisle",
            "Bratislva",
            "bratislava",
            "BRATISLVA",
            "späť",
            "pomaďarčeného",
            "dĺžeň",
            "veľký",
            "velky",
            "usa",
            "x",
            "Qwertz",
            "don\u{2019}t",
            "",
        ] {
            let word = chars(word);
            let matches = |dictionary: &dyn Dictionary, distance, limit| {
                dictionary
                    .fuzzy_match(&word, distance, limit)
                    .into_iter()
                    .map(|m| (m.word.to_vec(), m.edit_distance, m.metadata.into_owned()))
                    .collect::<Vec<_>>()
            };
            for (distance, limit) in [(1, 200), (2, 12), (2, 200), (3, 50)] {
                assert_eq!(
                    matches(&*dictionary, distance, limit),
                    matches(&expected, distance, limit),
                    "{word:?} within {distance}"
                );
            }
            assert_eq!(
                dictionary.contains_word(&word),
                expected.contains_word(&word),
                "{word:?}"
            );
            assert_eq!(
                dictionary.contains_exact_word(&word),
                expected.contains_exact_word(&word),
                "{word:?}"
            );
            assert_eq!(
                dictionary.get_word_metadata(&word),
                expected.get_word_metadata(&word),
                "{word:?}"
            );
            assert_eq!(
                dictionary.get_correct_capitalization_of(&word),
                expected.get_correct_capitalization_of(&word),
                "{word:?}"
            );
        }
    }

    /// *šťastní* (happy) and *Šťastní* (a form of the surname Šťastný) are two words.
    #[test]
    fn a_lookup_ignoring_case_finds_both_capitalizations() {
        let dictionary = slovak_dictionary();
        let (lower, upper) = (chars("šťastní"), chars("Šťastní"));
        assert!(dictionary.contains_exact_word(&lower));
        assert!(dictionary.contains_exact_word(&upper));
        assert!(!dictionary.contains_exact_word(&chars("ŠŤastní")));
        assert_eq!(dictionary.get_correct_capitalization_of(&lower), None);
        let spellings: Vec<&[char]> = dictionary.get_correct_capitalizations_of(&lower).collect();
        assert_eq!(spellings, [&upper[..], &lower[..]]);
    }

    #[test]
    fn a_word_is_found_whatever_its_diacritics() {
        use crate::linting::slovak_spell_check::base_letter;
        let dictionary = slovak_dictionary();
        let letters = |word: &str| word.chars().map(base_letter).collect::<String>();
        let known: HashSet<String> = dictionary
            .spellings(0..usize::MAX)
            .iter()
            .map(|word| letters(word))
            .collect();
        for word in [
            "Dakujem",
            "ďakujem",
            "uz",
            "zltucky",
            "stastni",
            "BRATISLAVA",
        ] {
            assert!(dictionary.has_word_but_for_diacritics(&chars(word), base_letter));
        }
        // Every 500th word as it is written without diacritics, and with a letter missing.
        for word in dictionary.spellings(0..usize::MAX).iter().step_by(500) {
            let plain = letters(word);
            let shorter: String = plain.chars().skip(1).collect();
            for word in [plain, shorter] {
                assert_eq!(
                    dictionary.has_word_but_for_diacritics(&chars(&word), base_letter),
                    known.contains(&word),
                    "{word}"
                );
            }
        }
    }

    #[test]
    fn prefix_searches_agree_with_the_spellings() {
        let dictionary = slovak_dictionary();
        let words = dictionary.spellings(0..usize::MAX);
        let found = |mut words: Vec<Cow<'_, [char]>>| {
            words.sort();
            words
                .iter()
                .map(|word| word.iter().collect::<String>())
                .collect::<Vec<_>>()
        };
        for prefix in ["nezávisl", "Bratisl", "bratisl"] {
            let mut want: Vec<&String> = words.iter().filter(|w| w.starts_with(prefix)).collect();
            want.sort();
            assert!(want.len() > 5, "{prefix}");
            assert_eq!(
                found(dictionary.find_words_with_prefix(&chars(prefix))),
                want.into_iter().cloned().collect::<Vec<_>>()
            );
        }
        let mut want: Vec<&String> = words
            .iter()
            .filter(|w| "nezávislejšie".starts_with(w.as_str()))
            .collect();
        want.sort();
        assert!(want.len() >= 4);
        assert_eq!(
            found(dictionary.find_words_with_common_prefix(&chars("nezávislejšie"))),
            want.into_iter().cloned().collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_word_is_found_by_its_id_and_a_lent_spelling_stays_put() {
        let dictionary = slovak_dictionary();
        let word = chars("Bratislava");
        let id = CanonicalWordId::from_word_chars(&word[..]);
        let lent = dictionary.get_word_from_id(&id).unwrap();
        assert_eq!(lent, word);
        let place = lent.as_ptr();
        for spelling in dictionary.spellings(0..20_000) {
            dictionary.lend(&chars(&spelling));
        }
        assert_eq!(dictionary.lend(&word).as_ptr(), place);
        assert_eq!(lent, word);
    }

    #[test]
    fn a_pack_is_read_in_place_and_refused_when_it_does_not_fit() {
        let stamp = pack_stamp();
        let pack: &'static [u8] = bake_pack().leak();
        assert_eq!(pack, bake_pack(), "baking gives the same pack every time");
        let dictionary = AutomatonDictionary::from_pack(Cow::Borrowed(pack), stamp).unwrap();
        assert!(matches!(
            dictionary.fst.as_fst().as_inner(),
            Cow::Borrowed(_)
        ));
        assert_eq!(dictionary.cached_word_hash(), Some(stamp));

        let refused = |bytes: &[u8], stamp| {
            AutomatonDictionary::from_pack(Cow::Owned(bytes.to_vec()), stamp).is_err()
        };
        assert!(!refused(pack, stamp));
        assert!(refused(pack, stamp ^ 1), "another stamp");
        assert!(refused(b"", stamp));
        assert!(refused(b"not a pack at all", stamp));
        let mut other_format = pack.to_vec();
        other_format[4] ^= 2;
        assert!(refused(&other_format, stamp));
        for cut in [3, 20, 31, 5_000, pack.len() / 2, pack.len() - 1] {
            assert!(refused(&pack[..cut], stamp), "cut at {cut}");
        }
        assert!(refused(&[pack, &[0; 8]].concat(), stamp), "too long");
    }

    /// What makes the automaton small: the words share a few entries.
    #[test]
    fn entries_are_shared_between_words() {
        let dictionary: Arc<AutomatonDictionary> = slovak_dictionary();
        assert!(
            dictionary.entries.len() * 100 < dictionary.len(),
            "{} entries for {} words",
            dictionary.entries.len(),
            dictionary.len()
        );
    }
}
