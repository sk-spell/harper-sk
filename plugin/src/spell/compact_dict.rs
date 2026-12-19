//! Copied from Dronakurl/harper-german (`src/spell/compact_dict.rs` at 2bb4c08, Apache-2.0). Since
//! then this copy reads its pack in place (format 4, the spellings as UTF-8: [`CompactDictionary::from_static_pack`], the
//! lookup table that ignores case probed by `folded_key`, the canonical one built on demand)
//! and its tests use Slovak words. The numbers below are German; for Slovak see the plugin
//! README.
//!
//! A memory-lean dictionary for the expanded German word list.
//!
//! Affix expansion turns 245 000 lines into about 700 000 word forms. Held in a
//! [`MutableDictionary`](harper_core::spell::MutableDictionary) that is one 168-byte
//! entry per form in a hash table that rounds up to a power of two, and
//! [`FstDictionary`](harper_core::spell::FstDictionary) then keeps that beside an FST:
//! about 240 MB resident and twice that while building. German has a few
//! thousand *distinct* metadata values and short words, so almost all of that
//! is repetition.
//!
//! This stores
//!
//! - every spelling in one `char` array, with offsets;
//! - the metadata once per distinct value, and a `u32` per word pointing at it;
//! - an open-addressed table from [`CaseFoldedWordId`] to words, for the lookups
//!   that ignore case;
//! - one from [`CanonicalWordId`] to word, for the lemma a form records;
//! - an FST from spelling to word, for fuzzy matching.
//!
//! Spellings that differ only in case are separate words, as in the core's
//! [`WordMap`]: *Essen* and *essen*. A lookup that ignores case merges their
//! metadata, which is what [`Dictionary::get_word_metadata`] promises and what
//! the German rules were written against when the two were still one entry.
//!
//! It answers the [`Dictionary`] trait the way `FstDictionary` does; a test
//! compares every word and its metadata against the expansion it was built from.

use std::borrow::Cow;
use std::sync::{Mutex, OnceLock};

use fst::{IntoStreamer, Map as FstMap};
use hashbrown::HashMap;

use harper_core::spell::fst_dictionary::{build_dfa, merge_best_distances, stream_distances_vec};
use harper_core::spell::rune::{AttributeList, word_list::AnnotatedWord};
use harper_core::spell::word_map::{WordMap, WordMapEntry};
use harper_core::spell::{
    CanonicalWordId, CaseFoldedWordId, Dictionary, FuzzyMatchResult, MutableDictionary,
};
use harper_core::{CharString, CharStringExt, DictWordMetadata};

const EMPTY: u32 = u32::MAX;

/// The id that every capitalization of `word` shares.
fn case_folded_id(word: &[char]) -> u64 {
    CaseFoldedWordId::from_word_chars(word).0.hash
}

/// What the lookup table that ignores case is probed by: `word` folded the way
/// [`CaseFoldedWordId`] folds it, hashed the same on every platform. The core's
/// ids are not: they hash a `usize` length, so a table baked on a 64-bit machine
/// would not be found again in the 32-bit WebAssembly module.
fn folded_key(word: &[char]) -> u64 {
    let normalized = word.normalized();
    let lower = normalized.to_lower();
    fnv(lower.iter().copied())
}

/// [`folded_key`] of a spelling stored as text, without decoding it into a
/// buffer: the same folding, character by character. A test holds the two
/// together over the whole dictionary.
fn folded_key_str(word: &str) -> u64 {
    // `CharExt::normalized`, which the core does not export.
    let normalized = word.chars().map(|c| match c {
        '\u{2018}' | '\u{2019}' | '\u{02BC}' | '\u{FF07}' => '\'',
        '\u{201C}' | '\u{201D}' | '\u{FF02}' => '"',
        '\u{2013}' | '\u{2014}' | '\u{2212}' | '\u{FF0D}' => '-',
        c => c,
    });
    // `CharStringExt::to_lower` leaves a word alone when every character is
    // lowercase, and lowercases each character otherwise.
    if normalized.clone().all(char::is_lowercase) {
        fnv(normalized)
    } else {
        fnv(normalized.flat_map(char::to_lowercase))
    }
}

/// FNV-1a, 64 bits, over the characters as little-endian `u32`.
fn fnv(chars: impl Iterator<Item = char>) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for c in chars {
        for byte in u32::from(c).to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// The id of exactly this spelling.
fn canonical_id(word: &[char]) -> u64 {
    CanonicalWordId::from_word_chars(word).hash
}

/// An open-addressed table of word indices, probed by the id `id_of` gives each
/// word. Half full at most, so probes stay short. Several words may share an
/// id; a lookup walks the probe sequence until the first free slot.
fn build_slots(n: usize, id_of: impl Fn(usize) -> u64) -> Vec<u32> {
    let mut slots = vec![EMPTY; (2 * n).next_power_of_two().max(2)];
    let mask = slots.len() - 1;
    for index in 0..n {
        let mut slot = id_of(index) as usize & mask;
        while slots[slot] != EMPTY {
            slot = (slot + 1) & mask;
        }
        slots[slot] = index as u32;
    }
    slots
}

/// See the [module documentation](self).
///
/// Every table is a [`Cow`]: a dictionary read from a pack compiled into the
/// module ([`Self::from_static_pack`]) borrows all of them from the pack and
/// copies nothing; one built from the word list owns them.
pub struct CompactDictionary {
    /// All spellings, concatenated, as UTF-8. Always valid UTF-8: checked when
    /// it comes from outside, trusted in a pack compiled into the module.
    text: Cow<'static, [u8]>,
    /// `offsets[i]..offsets[i + 1]` is word `i` in `text`, in bytes. One longer
    /// than the number of words.
    offsets: Cow<'static, [u32]>,
    /// The spellings that were asked for as `&[char]`, which is what the
    /// [`Dictionary`] trait hands out: decoded at the first request and kept
    /// as long as the dictionary, so the references stay valid. Entries are
    /// never removed or replaced.
    decoded: Mutex<HashMap<u32, Box<[char]>>>,
    /// Word indices, probed by `folded_key`. `EMPTY` is a free slot.
    slots: Cow<'static, [u32]>,
    /// The upper half of the `folded_key` of word `i`. A probe compares it
    /// first and recomputes the whole key from the spelling only when it
    /// matches; the lower half is what picks the slot, so it says little.
    key_tags: Cow<'static, [u32]>,
    /// Word indices, probed by canonical id, likewise without stored ids: it is
    /// only needed to resolve the lemma a form records, which the linters do
    /// not ask for, so it is built at the first [`Dictionary::get_word_from_id`].
    canonical_slots: OnceLock<Vec<u32>>,
    /// Index into `metas` for word `i`.
    meta_of: Cow<'static, [u16]>,
    /// Each distinct metadata value once, without `derived_from`.
    metas: Vec<DictWordMetadata>,
    /// The lemmas of word `i` are `bases[base_offsets[i]..base_offsets[i + 1]]`,
    /// as word indices. Kept apart from the metadata: they differ for nearly
    /// every word and would stop the rest of it from being shared.
    base_offsets: Cow<'static, [u32]>,
    bases: Cow<'static, [u32]>,
    /// Spelling to word index, for fuzzy matching. The FST wants its keys
    /// sorted; the arrays above are not, so this is the only place that is.
    fst: FstMap<Cow<'static, [u8]>>,
    /// What [`Dictionary::cached_word_hash`] answers: the stamp of the pack the
    /// dictionary was read from, if it was.
    fingerprint: Option<u64>,
}

impl CompactDictionary {
    /// Word `index` as text.
    fn spelling_str(&self, index: usize) -> &str {
        let bytes = &self.text[self.offsets[index] as usize..self.offsets[index + 1] as usize];
        // SAFETY: `text` is valid UTF-8 (see the field) and the offsets fall
        // on character boundaries: `to_pack` writes them so, `from_pack`
        // checks them, and the stamp vouches for a pack compiled in.
        unsafe { std::str::from_utf8_unchecked(bytes) }
    }

    /// Word `index` as characters, in a buffer of its own.
    fn decode(&self, index: usize) -> CharString {
        self.spelling_str(index).chars().collect()
    }

    /// Word `index` as characters, kept for as long as the dictionary.
    fn spelling(&self, index: usize) -> &[char] {
        let mut decoded = self.decoded.lock().unwrap_or_else(|e| e.into_inner());
        let chars: &[char] = decoded
            .entry(index as u32)
            .or_insert_with(|| self.spelling_str(index).chars().collect());
        let chars: *const [char] = chars;
        drop(decoded);
        // SAFETY: the box is never removed or replaced while `self` lives, and
        // a box's contents do not move when the map grows.
        unsafe { &*chars }
    }

    /// Whether word `index` is spelled exactly `word`.
    fn spelled(&self, index: usize, word: &[char]) -> bool {
        self.spelling_str(index).chars().eq(word.iter().copied())
    }

    fn bases_of(&self, index: usize) -> &[u32] {
        &self.bases[self.base_offsets[index] as usize..self.base_offsets[index + 1] as usize]
    }

    fn metadata(&self, index: usize) -> Cow<'_, DictWordMetadata> {
        let shared = &self.metas[self.meta_of[index] as usize];
        let bases = self.bases_of(index);
        if bases.is_empty() {
            return Cow::Borrowed(shared);
        }
        let mut metadata = shared.clone();
        metadata.derived_from = Default::default();
        metadata.derived_from.extend(
            bases
                .iter()
                .map(|&base| CanonicalWordId::from_word_chars(self.spelling(base as usize))),
        );
        Cow::Owned(metadata)
    }

    /// Every word that is `word` in some capitalization, in probe order.
    fn indices_of(&self, word: &[char]) -> Vec<usize> {
        let id = folded_key(word);
        let mask = self.slots.len() - 1;
        let mut slot = id as usize & mask;
        let mut found = Vec::new();
        loop {
            match self.slots[slot] {
                EMPTY => return found,
                index => {
                    if self.key_tags[index as usize] == (id >> 32) as u32
                        && folded_key_str(self.spelling_str(index as usize)) == id
                    {
                        found.push(index as usize);
                    }
                    slot = (slot + 1) & mask;
                }
            }
        }
    }

    /// The word spelled exactly `word`.
    fn exact_index_of(&self, word: &[char]) -> Option<usize> {
        self.indices_of(word)
            .into_iter()
            .find(|&index| self.spelled(index, word))
    }

    fn canonical_slots(&self) -> &[u32] {
        self.canonical_slots
            .get_or_init(|| build_slots(self.len(), |i| canonical_id(&self.decode(i))))
    }

    fn index_of_canonical(&self, id: u64) -> Option<usize> {
        let canonical_slots = self.canonical_slots();
        let mask = canonical_slots.len() - 1;
        let mut slot = id as usize & mask;
        loop {
            match canonical_slots[slot] {
                EMPTY => return None,
                index if canonical_id(&self.decode(index as usize)) == id => {
                    return Some(index as usize);
                }
                _ => slot = (slot + 1) & mask,
            }
        }
    }

    /// The metadata of every capitalization of `word`, merged.
    fn merged_metadata(&self, word: &[char]) -> Option<Cow<'_, DictWordMetadata>> {
        let mut indices = self.indices_of(word).into_iter();
        let first = self.metadata(indices.next()?);
        let rest: Vec<usize> = indices.collect();
        if rest.is_empty() {
            return Some(first);
        }
        let mut merged = first.into_owned();
        for index in rest {
            merged.merge(&self.metadata(index));
        }
        Some(Cow::Owned(merged))
    }

    /// Every word with its metadata.
    pub fn iter(&self) -> impl Iterator<Item = (&[char], Cow<'_, DictWordMetadata>)> {
        (0..self.len()).map(|i| (self.spelling(i), self.metadata(i)))
    }

    /// The spellings of the words at the indices in `range`, in the dictionary's order; a range
    /// that runs past the end is cut short. For listing the dictionary page by page without
    /// walking it from the start each time.
    pub fn spellings(&self, range: std::ops::Range<usize>) -> impl Iterator<Item = &str> + '_ {
        let end = range.end.min(self.len());
        (range.start.min(end)..end).map(|i| self.spelling_str(i))
    }

    /// The number of words.
    pub fn len(&self) -> usize {
        self.meta_of.len()
    }

    pub fn is_empty(&self) -> bool {
        self.meta_of.is_empty()
    }

    /// The number of distinct metadata values the words share.
    pub fn distinct_metadata(&self) -> usize {
        self.metas.len()
    }
}

/// Collects finished words into a [`CompactDictionary`].
///
/// Expanding the whole word list into one [`WordMap`] needs 190 MB at once, and
/// the expansion cannot simply be cut into independent pieces: two headwords can
/// produce the same form, and which one wins the spelling depends on the code
/// path that got there. [`expand_in_blocks`] therefore keeps the one map the
/// expansion needs, but hands each word over to this builder as soon as no later
/// block can touch it.
#[derive(Default)]
pub struct CompactBuilder {
    chars: Vec<char>,
    offsets: Vec<u32>,
    meta_of: Vec<u16>,
    /// The canonical ids of each word's lemmas, resolved to word indices in
    /// [`Self::finish`], when every word is known.
    base_offsets: Vec<u32>,
    base_ids: Vec<u64>,
    metas: Vec<DictWordMetadata>,
    interned: HashMap<DictWordMetadata, u32>,
}

impl CompactBuilder {
    pub fn new() -> Self {
        Self {
            offsets: vec![0],
            base_offsets: vec![0],
            ..Self::default()
        }
    }

    fn intern(&mut self, metadata: DictWordMetadata) -> u32 {
        if let Some(&index) = self.interned.get(&metadata) {
            return index;
        }
        let index = self.metas.len() as u32;
        self.metas.push(metadata.clone());
        self.interned.insert(metadata, index);
        index
    }

    /// Add a finished word. Every spelling must be added once only.
    pub fn push(&mut self, entry: WordMapEntry) {
        let mut metadata = entry.metadata;
        self.base_ids.extend(
            std::mem::take(&mut metadata.derived_from)
                .into_iter()
                .map(u64::from),
        );
        self.base_offsets.push(self.base_ids.len() as u32);
        let meta = self.intern(metadata);
        self.chars.extend_from_slice(&entry.canonical_spelling);
        self.offsets.push(self.chars.len() as u32);
        self.meta_of
            .push(u16::try_from(meta).expect("fewer than 65 536 distinct metadata values"));
    }

    /// Build the lookup structures.
    pub fn finish(self) -> CompactDictionary {
        let Self {
            mut chars,
            mut offsets,
            mut meta_of,
            metas,
            base_offsets: id_offsets,
            base_ids,
            ..
        } = self;
        chars.shrink_to_fit();
        offsets.shrink_to_fit();
        meta_of.shrink_to_fit();
        let n = meta_of.len();
        let spelling = |i: usize| &chars[offsets[i] as usize..offsets[i + 1] as usize];

        // The FST needs its keys in order. That order is all the sorting there is.
        let mut order: Vec<u32> = (0..n as u32).collect();
        order.sort_unstable_by(|&a, &b| spelling(a as usize).cmp(spelling(b as usize)));
        let mut fst_builder = fst::MapBuilder::memory();
        let mut key = String::new();
        for &index in &order {
            key.clear();
            key.extend(spelling(index as usize));
            fst_builder
                .insert(key.as_bytes(), index as u64)
                .expect("German words are inserted in sorted order, without repeats");
        }
        drop(order);

        let slots = build_slots(n, |i| folded_key(spelling(i)));
        let key_tags: Vec<u32> = (0..n)
            .map(|i| (folded_key(spelling(i)) >> 32) as u32)
            .collect();
        let canonical_slots = build_slots(n, |i| canonical_id(spelling(i)));

        // The spellings as UTF-8, with byte offsets.
        let mut text = String::with_capacity(chars.len());
        let mut byte_offsets = Vec::with_capacity(n + 1);
        byte_offsets.push(0);
        for i in 0..n {
            text.extend(spelling(i));
            byte_offsets.push(u32::try_from(text.len()).expect("the spellings fit in 4 GB"));
        }
        drop(chars);
        drop(offsets);

        // A lemma that is not a word of its own, such as a bare stem, has
        // nothing to point at and is dropped.
        let mut dictionary = CompactDictionary {
            text: Cow::Owned(text.into_bytes()),
            offsets: Cow::Owned(byte_offsets),
            decoded: Mutex::default(),
            slots: Cow::Owned(slots),
            key_tags: Cow::Owned(key_tags),
            canonical_slots: OnceLock::from(canonical_slots),
            meta_of: Cow::Owned(meta_of),
            metas,
            base_offsets: Cow::Owned(Vec::new()),
            bases: Cow::Owned(Vec::new()),
            fst: FstMap::new(Cow::Owned(
                fst_builder.into_inner().expect("in-memory FST build"),
            ))
            .expect("Unable to build FST map."),
            fingerprint: None,
        };
        let mut base_offsets = Vec::with_capacity(n + 1);
        let mut bases = Vec::new();
        base_offsets.push(0);
        for word in id_offsets.windows(2) {
            let mut resolved: Vec<u32> = base_ids[word[0] as usize..word[1] as usize]
                .iter()
                .filter_map(|&id| dictionary.index_of_canonical(id))
                .map(|index| index as u32)
                .collect();
            resolved.sort_unstable();
            resolved.dedup();
            bases.extend(resolved);
            base_offsets.push(bases.len() as u32);
        }
        bases.shrink_to_fit();
        dictionary.base_offsets = Cow::Owned(base_offsets);
        dictionary.bases = Cow::Owned(bases);
        dictionary
    }
}

/// Why a pack could not be read. Any of these means "expand the word list instead".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackError(pub &'static str);

impl std::fmt::Display for PackError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "unusable dictionary pack: {}", self.0)
    }
}

impl std::error::Error for PackError {}

const PACK_MAGIC: &[u8; 4] = b"HDPK";
/// 3: the tables the dictionary needs to answer the linters are in the pack, each at an offset that is
/// a multiple of eight, so that a pack compiled into the module is read in
/// place ([`CompactDictionary::from_static_pack`]).
/// 4: the spellings are UTF-8 (in 3 they were UTF-32), and the upper half of
/// each word's lookup key is stored.
/// 2: spellings that differ only in case are separate words, and a word may
/// have several lemmas, stored as word indices.
const PACK_FORMAT: u32 = 4;
/// Every section of a pack starts at a multiple of this, counted from the start
/// of the pack.
const PACK_ALIGN: usize = 8;

/// Cuts a byte slice into the pieces a pack is made of, without ever reading past its end.
struct PackReader<'a> {
    rest: &'a [u8],
    /// How far into the pack `rest` starts.
    at: usize,
}

impl<'a> PackReader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], PackError> {
        if len > self.rest.len() {
            return Err(PackError("the file is shorter than its header says"));
        }
        let (head, tail) = self.rest.split_at(len);
        self.rest = tail;
        self.at += len;
        Ok(head)
    }

    fn take_array<const N: usize>(&mut self) -> Result<[u8; N], PackError> {
        Ok(self.take(N)?.try_into().expect("take returns N bytes"))
    }

    fn length(&mut self) -> Result<usize, PackError> {
        usize::try_from(u64::from_le_bytes(self.take_array()?))
            .map_err(|_| PackError("a length does not fit in memory"))
    }

    /// The next section, `count` items of `size` bytes, after the padding that
    /// puts it at a multiple of [`PACK_ALIGN`].
    fn section(&mut self, count: usize, size: usize) -> Result<&'a [u8], PackError> {
        self.take(self.at.next_multiple_of(PACK_ALIGN) - self.at)?;
        let len = count
            .checked_mul(size)
            .ok_or(PackError("a length overflows"))?;
        self.take(len)
    }
}

/// A table of plain numbers in a pack, as a slice of `T`.
trait PackNumber: Copy + 'static {
    const SIZE: usize;
    fn read_le(bytes: &[u8]) -> Self;
    fn write_le(self, out: &mut Vec<u8>);
}

macro_rules! pack_number {
    ($($t:ty),*) => {$(
        impl PackNumber for $t {
            const SIZE: usize = std::mem::size_of::<$t>();
            fn read_le(bytes: &[u8]) -> Self {
                <$t>::from_le_bytes(bytes.try_into().expect("SIZE bytes"))
            }
            fn write_le(self, out: &mut Vec<u8>) {
                out.extend(self.to_le_bytes());
            }
        }
    )*};
}
pack_number!(u16, u32);

/// `bytes` as a slice of `T`, borrowed when the pack lies in memory as the
/// numbers would (little-endian and aligned), else copied out.
fn numbers<T: PackNumber>(bytes: &'static [u8]) -> Cow<'static, [T]> {
    if cfg!(target_endian = "little") {
        // SAFETY: `u16` and `u32` have no invalid bit patterns, and `align_to`
        // only puts into the middle what is aligned for `T`.
        let (head, middle, tail) = unsafe { bytes.align_to::<T>() };
        if head.is_empty() && tail.is_empty() {
            return Cow::Borrowed(middle);
        }
    }
    Cow::Owned(copied(bytes))
}

fn copied<T: PackNumber>(bytes: &[u8]) -> Vec<T> {
    bytes.chunks_exact(T::SIZE).map(T::read_le).collect()
}

/// The sections of a pack, checked against each other but not yet turned into tables.
struct PackParts<'a> {
    n: usize,
    metas: Vec<DictWordMetadata>,
    fst: &'a [u8],
    offsets: &'a [u8],
    meta_of: &'a [u8],
    base_offsets: &'a [u8],
    bases: &'a [u8],
    slots: &'a [u8],
    key_tags: &'a [u8],
    text: &'a [u8],
}

fn parse_pack(bytes: &[u8], stamp: u64) -> Result<PackParts<'_>, PackError> {
    let mut reader = PackReader { rest: bytes, at: 0 };
    if &reader.take_array::<4>()? != PACK_MAGIC {
        return Err(PackError("not a dictionary pack"));
    }
    if u32::from_le_bytes(reader.take_array()?) != PACK_FORMAT {
        return Err(PackError("written in another format"));
    }
    if u64::from_le_bytes(reader.take_array()?) != stamp {
        return Err(PackError("built from another word list or another version"));
    }
    let n = reader.length()?;
    let text_len = reader.length()?;
    let fst_len = reader.length()?;
    let metas_len = reader.length()?;
    let base_count = reader.length()?;
    let slot_count = reader.length()?;
    if !slot_count.is_power_of_two() || slot_count <= n {
        return Err(PackError("the lookup tables have the wrong size"));
    }

    let metas: Vec<DictWordMetadata> = serde_json::from_slice(reader.section(metas_len, 1)?)
        .map_err(|_| PackError("the metadata does not parse"))?;
    let parts = PackParts {
        n,
        fst: reader.section(fst_len, 1)?,
        offsets: reader.section(n + 1, 4)?,
        meta_of: reader.section(n, 2)?,
        base_offsets: reader.section(n + 1, 4)?,
        bases: reader.section(base_count, 4)?,
        slots: reader.section(slot_count, 4)?,
        key_tags: reader.section(n, 4)?,
        text: reader.section(text_len, 1)?,
        metas,
    };
    if !reader.rest.is_empty() {
        return Err(PackError("the file is longer than its header says"));
    }
    Ok(parts)
}

impl CompactDictionary {
    /// The dictionary as bytes that [`Self::from_pack`] and
    /// [`Self::from_static_pack`] read back without expanding anything.
    ///
    /// `stamp` identifies what the dictionary was built from. A pack is only
    /// read back by a caller that presents the same stamp, so a pack that no
    /// longer matches the word list or the code is never used.
    pub fn to_pack(&self, stamp: u64) -> Vec<u8> {
        let metas = serde_json::to_vec(&self.metas).expect("metadata serializes");
        let fst = self.fst.as_fst().as_bytes();
        let mut out = Vec::new();
        out.extend(PACK_MAGIC);
        out.extend(PACK_FORMAT.to_le_bytes());
        out.extend(stamp.to_le_bytes());
        for len in [
            self.len(),
            self.text.len(),
            fst.len(),
            metas.len(),
            self.bases.len(),
            self.slots.len(),
        ] {
            out.extend((len as u64).to_le_bytes());
        }
        let pad = |out: &mut Vec<u8>| out.resize(out.len().next_multiple_of(PACK_ALIGN), 0);
        let numbers = |out: &mut Vec<u8>, values: &[u32]| {
            pad(out);
            values.iter().for_each(|v| v.write_le(out));
        };
        pad(&mut out);
        out.extend(&metas);
        pad(&mut out);
        out.extend(fst);
        numbers(&mut out, &self.offsets);
        pad(&mut out);
        self.meta_of.iter().for_each(|v| v.write_le(&mut out));
        numbers(&mut out, &self.base_offsets);
        numbers(&mut out, &self.bases);
        numbers(&mut out, &self.slots);
        numbers(&mut out, &self.key_tags);
        pad(&mut out);
        out.extend(self.text.iter());
        out
    }

    /// Read what [`Self::to_pack`] wrote, from bytes that may come from
    /// anywhere: everything is checked and copied.
    pub fn from_pack(bytes: &[u8], stamp: u64) -> Result<Self, PackError> {
        let parts = parse_pack(bytes, stamp)?;
        let text = std::str::from_utf8(parts.text)
            .map_err(|_| PackError("the spellings are not UTF-8"))?;
        let dictionary = Self {
            text: Cow::Owned(parts.text.to_vec()),
            offsets: Cow::Owned(copied(parts.offsets)),
            decoded: Mutex::default(),
            slots: Cow::Owned(copied(parts.slots)),
            key_tags: Cow::Owned(copied(parts.key_tags)),
            canonical_slots: OnceLock::new(),
            meta_of: Cow::Owned(copied(parts.meta_of)),
            base_offsets: Cow::Owned(copied(parts.base_offsets)),
            bases: Cow::Owned(copied(parts.bases)),
            fst: FstMap::new(Cow::Owned(parts.fst.to_vec()))
                .map_err(|_| PackError("the FST is damaged"))?,
            metas: parts.metas,
            fingerprint: Some(stamp),
        };
        dictionary.check(parts.n)?;
        if !dictionary
            .offsets
            .iter()
            .all(|&o| text.is_char_boundary(o as usize))
        {
            return Err(PackError("an offset splits a character"));
        }
        Ok(dictionary)
    }

    /// Read a pack that is compiled into the module, in place: the tables are
    /// slices of `bytes`, and only the few thousand metadata values are
    /// decoded. Nothing is built, and the pages of the pack that no lookup
    /// touches are never read.
    ///
    /// `bytes` must start at a multiple of eight (see `PACK_ALIGN`), or the
    /// tables are copied after all. The pack is trusted to be what
    /// [`Self::to_pack`] wrote for `stamp`: its sizes are checked, its contents
    /// are not walked, which would read every page of it. That trust covers
    /// the spellings being UTF-8 with every offset on a character boundary.
    pub fn from_static_pack(bytes: &'static [u8], stamp: u64) -> Result<Self, PackError> {
        let parts = parse_pack(bytes, stamp)?;
        let offsets: Cow<'static, [u32]> = numbers(parts.offsets);
        if offsets.first() != Some(&0)
            || offsets.last().map(|&o| o as usize) != Some(parts.text.len())
        {
            return Err(PackError("the offsets are inconsistent"));
        }
        let base_offsets: Cow<'static, [u32]> = numbers(parts.base_offsets);
        let bases: Cow<'static, [u32]> = numbers(parts.bases);
        if base_offsets.first() != Some(&0)
            || base_offsets.last().map(|&o| o as usize) != Some(bases.len())
        {
            return Err(PackError("the lemmas are inconsistent"));
        }
        let fst =
            FstMap::new(Cow::Borrowed(parts.fst)).map_err(|_| PackError("the FST is damaged"))?;
        if fst.len() != parts.n {
            return Err(PackError("the FST and the word count disagree"));
        }
        Ok(Self {
            text: Cow::Borrowed(parts.text),
            offsets,
            decoded: Mutex::default(),
            slots: numbers(parts.slots),
            key_tags: numbers(parts.key_tags),
            canonical_slots: OnceLock::new(),
            meta_of: numbers(parts.meta_of),
            base_offsets,
            bases,
            fst,
            metas: parts.metas,
            fingerprint: Some(stamp),
        })
    }

    /// Everything [`Self::from_pack`] must know before it trusts a pack.
    fn check(&self, n: usize) -> Result<(), PackError> {
        let in_order = |o: &[u32]| o.windows(2).all(|w| w[0] <= w[1]);
        if self.fst.len() != n {
            return Err(PackError("the FST and the word count disagree"));
        }
        if self.offsets.first() != Some(&0)
            || self.offsets.last().map(|&o| o as usize) != Some(self.text.len())
            || !in_order(&self.offsets)
        {
            return Err(PackError("the offsets are inconsistent"));
        }
        if self.meta_of.iter().any(|&m| m as usize >= self.metas.len()) {
            return Err(PackError("a word points at metadata that is not there"));
        }
        if self.base_offsets.first() != Some(&0)
            || self.base_offsets.last().map(|&o| o as usize) != Some(self.bases.len())
            || !in_order(&self.base_offsets)
            || self.bases.iter().any(|&b| b as usize >= n)
        {
            return Err(PackError("the lemmas are inconsistent"));
        }
        let in_range = |slots: &[u32]| slots.iter().all(|&s| s == EMPTY || (s as usize) < n);
        if !in_range(&self.slots) {
            return Err(PackError("a lookup table points past the words"));
        }
        if !self.slots.contains(&EMPTY) {
            return Err(PackError("a lookup table has no free slot"));
        }
        Ok(())
    }
}

/// How many headwords are expanded between two hand-overs to the builder.
const BLOCK: usize = 8192;

/// How many guesses [`expand_in_blocks`] makes at where a form sits in its sorted list.
const INTERPOLATION_STEPS: usize = 8;

/// Expand `word_list` through `attr_list` and build the dictionary, with the
/// same result as expanding it into one [`WordMap`] and a fraction of the memory.
///
/// A first pass expands each block into a map of its own, on as many threads as
/// there are, only to learn the last block that produces each form. The second
/// pass expands the blocks in order into one working map, and after each block
/// moves every form that no later block produces into the builder. What stays in
/// the working map is exactly what a later block can still change.
pub fn expand_in_blocks(
    attr_list: &AttributeList,
    word_list: &[AnnotatedWord],
) -> CompactDictionary {
    let blocks: Vec<&[AnnotatedWord]> = word_list.chunks(BLOCK).collect();

    // Every form each block produces or looks up, with the block's number. A
    // bare stem is looked up but never stored, so the headwords count too.
    let forms_of_blocks = |range: std::ops::Range<usize>| {
        let mut seen = Vec::<(u64, u32)>::new();
        for index in range {
            let mut map = WordMap::default();
            attr_list.expand_annotated_words(blocks[index].iter().cloned(), &mut map);
            seen.extend(
                map.iter()
                    .map(|entry| (case_folded_id(&entry.canonical_spelling), index as u32)),
            );
            seen.extend(
                blocks[index]
                    .iter()
                    .map(|word| (case_folded_id(&word.letters), index as u32)),
            );
        }
        seen
    };
    let threads = if cfg!(target_arch = "wasm32") {
        1
    } else {
        std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(blocks.len().max(1))
    };
    let per_thread = blocks.len().div_ceil(threads.max(1)).max(1);
    let ranges: Vec<_> = (0..blocks.len())
        .step_by(per_thread)
        .map(|start| start..(start + per_thread).min(blocks.len()))
        .collect();
    let parts: Vec<Vec<(u64, u32)>> = if ranges.len() <= 1 {
        ranges.into_iter().map(forms_of_blocks).collect()
    } else {
        std::thread::scope(|scope| {
            let handles: Vec<_> = ranges
                .into_iter()
                .map(|range| scope.spawn(|| forms_of_blocks(range)))
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("German dictionary pre-pass panicked"))
                .collect()
        })
    };
    // Sorted by id, and by block within an id, so the last of each id is the
    // block that matters.
    let mut seen: Vec<(u64, u32)> = Vec::with_capacity(parts.iter().map(Vec::len).sum());
    for part in parts {
        seen.extend(part);
    }
    seen.sort_unstable();
    seen.dedup_by(|later, earlier| {
        // `dedup_by` calls this with the later element first, and drops it when
        // told to; the earlier one stays and takes over the later block number.
        if later.0 == earlier.0 {
            earlier.1 = later.1;
            true
        } else {
            false
        }
    });
    seen.shrink_to_fit();
    // Ids are hashes, so they are spread evenly over the `u64` range, and a
    // guess at the position by interpolation lands within a few entries of the
    // answer. A plain binary search over a million entries misses the cache at
    // every step, and this runs once per form.
    let last_block = |id: u64| {
        let (mut low, mut high) = (0, seen.len() - 1);
        for _ in 0..INTERPOLATION_STEPS {
            let (first, last) = (seen[low].0, seen[high].0);
            if first == last {
                break;
            }
            let guess = low
                + ((id - first) as u128 * (high - low) as u128 / (last - first) as u128) as usize;
            match seen[guess].0.cmp(&id) {
                std::cmp::Ordering::Equal => return seen[guess].1 as usize,
                std::cmp::Ordering::Less => low = guess + 1,
                std::cmp::Ordering::Greater => high = guess - 1,
            }
        }
        // Ids that are not spread evenly fall back to the search that always works.
        let at = low + seen[low..=high].partition_point(|&(other, _)| other < id);
        seen[at].1 as usize
    };

    let mut builder = CompactBuilder::new();
    let mut working = WordMap::default();
    for (index, block) in blocks.iter().enumerate() {
        attr_list.expand_annotated_words(block.iter().cloned(), &mut working);
        // The map iterates in an order that changes from run to run; the
        // dictionary should not inherit that.
        let mut finished = Vec::new();
        for entry in std::mem::take(&mut working) {
            let id = case_folded_id(&entry.canonical_spelling);
            if last_block(id) == index {
                finished.push((id, entry));
            } else {
                working.insert(entry);
            }
        }
        // *Essen* and *essen* share an id; the spelling decides between them.
        finished.sort_unstable_by(|(a, x), (b, y)| {
            a.cmp(b)
                .then_with(|| x.canonical_spelling.cmp(&y.canonical_spelling))
        });
        for (_, entry) in finished {
            builder.push(entry);
        }
    }
    builder.finish()
}

impl Dictionary for CompactDictionary {
    fn contains_word(&self, word: &[char]) -> bool {
        !self.indices_of(word).is_empty()
    }

    fn contains_word_str(&self, word: &str) -> bool {
        let chars: CharString = word.chars().collect();
        self.contains_word(&chars)
    }

    fn get_word_metadata(&self, word: &[char]) -> Option<Cow<'_, DictWordMetadata>> {
        self.merged_metadata(word)
    }

    /// The metadata of exactly this spelling, without its lemmas: they are
    /// stored apart and cannot be lent out with it.
    fn get_word_metadata_exact(&self, word: &[char]) -> Option<&DictWordMetadata> {
        self.exact_index_of(word)
            .map(|index| &self.metas[self.meta_of[index] as usize])
    }

    fn get_word_metadata_str(&self, word: &str) -> Option<Cow<'_, DictWordMetadata>> {
        let chars: CharString = word.chars().collect();
        self.get_word_metadata(&chars)
    }

    fn fuzzy_match(
        &'_ self,
        word: &[char],
        max_distance: u8,
        max_results: usize,
    ) -> Vec<FuzzyMatchResult<'_>> {
        let misspelled_word_charslice = word.normalized();
        let misspelled_word_string = misspelled_word_charslice.to_string();
        let misspelled_lower = misspelled_word_string.to_lowercase();
        let is_already_lower = misspelled_lower == misspelled_word_string;

        let mut best_distances = HashMap::<u64, u8>::new();

        let dfa = build_dfa(max_distance, &misspelled_word_string);
        let mut stream = self.fst.search_with_state(&dfa).into_stream();
        merge_best_distances(&mut best_distances, stream_distances_vec(&mut stream, &dfa));

        if !is_already_lower {
            let dfa_lowercase = build_dfa(max_distance, &misspelled_lower);
            let mut stream = self.fst.search_with_state(&dfa_lowercase).into_stream();
            merge_best_distances(
                &mut best_distances,
                stream_distances_vec(&mut stream, &dfa_lowercase),
            );
        }

        // Ranked and cut before anything is decoded: UTF-8 sorts in the order of
        // its characters, so this is the order of `&[char]`.
        let mut ranked: Vec<(usize, u8)> = best_distances
            .into_iter()
            .filter(|&(_, edit_distance)| edit_distance > 0)
            .map(|(index, edit_distance)| (index as usize, edit_distance))
            .collect();
        ranked.sort_unstable_by(|&(a, da), &(b, db)| {
            da.cmp(&db)
                .then_with(|| self.spelling_str(a).cmp(self.spelling_str(b)))
        });
        ranked.truncate(max_results);

        ranked
            .into_iter()
            .map(|(index, edit_distance)| FuzzyMatchResult {
                word: self.spelling(index),
                edit_distance,
                metadata: self.metadata(index),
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
            word.chars().collect::<Vec<_>>().as_slice(),
            max_distance,
            max_results,
        )
    }

    fn words_iter(&self) -> Box<dyn Iterator<Item = &'_ [char]> + Send + '_> {
        Box::new((0..self.len()).map(|i| self.spelling(i)))
    }

    fn word_count(&self) -> usize {
        self.len()
    }

    /// [`MergedDictionary`](harper_core::spell::MergedDictionary) fingerprints
    /// each dictionary it is given, by hashing every word unless the dictionary
    /// answers here; for 900 000 words that walk reads the whole pack and is
    /// half the time the module needs for its first word. A pack's stamp
    /// identifies the data and the code it was baked from, so it changes
    /// exactly when the words do, which is all the fingerprint is compared for
    /// (equality of merged dictionaries). It is not the value `word_hash`
    /// would give, as the trait asks: that value depends on the platform
    /// (foldhash), so it cannot be baked on one machine for the WebAssembly
    /// module.
    fn cached_word_hash(&self) -> Option<u64> {
        self.fingerprint
    }

    fn contains_exact_word(&self, word: &[char]) -> bool {
        let normalized = word.normalized();

        self.exact_index_of(normalized.as_ref()).is_some()
    }

    fn contains_exact_word_str(&self, word: &str) -> bool {
        let word: CharString = word.chars().collect();
        self.contains_exact_word(word.as_ref())
    }

    fn get_correct_capitalization_of(&self, word: &[char]) -> Option<&'_ [char]> {
        match self.indices_of(word).as_slice() {
            [index] => Some(self.spelling(*index)),
            _ => None,
        }
    }

    fn get_correct_capitalizations_of(
        &self,
        word: &[char],
    ) -> Box<dyn Iterator<Item = &[char]> + Send + '_> {
        Box::new(
            self.indices_of(word)
                .into_iter()
                .map(|index| self.spelling(index)),
        )
    }

    fn get_word_from_id(&self, id: &CanonicalWordId) -> Option<&[char]> {
        self.index_of_canonical(id.hash)
            .map(|index| self.spelling(index))
    }

    fn find_words_with_prefix(&self, prefix: &[char]) -> Vec<Cow<'_, [char]>> {
        (0..self.len())
            .map(|i| self.spelling_str(i))
            .filter(|item| {
                let mut chars = item.chars();
                prefix.iter().all(|&c| chars.next() == Some(c))
            })
            .map(|item| Cow::Owned(item.chars().collect()))
            .collect()
    }

    fn find_words_with_common_prefix(&self, word: &[char]) -> Vec<Cow<'_, [char]>> {
        (0..self.len())
            .map(|i| self.spelling_str(i))
            .filter(|item| {
                let mut rest = word.iter();
                item.chars().all(|c| rest.next() == Some(&c))
            })
            .map(|item| Cow::Owned(item.chars().collect()))
            .collect()
    }
}

impl From<MutableDictionary> for CompactDictionary {
    fn from(dict: MutableDictionary) -> Self {
        let mut map = WordMap::default();
        for (word, metadata) in dict.iter() {
            map.insert(WordMapEntry::new(word.clone()).with_md(metadata.clone()));
        }
        let mut builder = CompactBuilder::new();
        for entry in map {
            builder.push(entry);
        }
        builder.finish()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, LazyLock};

    use super::*;
    use crate::spell::{WORD_LIST, attributes, expand_dictionary};
    use harper_core::spell::FstDictionary;
    use harper_core::spell::rune::parse_word_list;

    /// Expanding the word list takes seconds; the tests share one dictionary.
    static DICT: LazyLock<Arc<CompactDictionary>> = LazyLock::new(|| Arc::new(expand_dictionary()));

    fn dictionary() -> Arc<CompactDictionary> {
        Arc::clone(&DICT)
    }

    /// The word list expanded into a single map, which is what the dictionary
    /// was built from before it was built a block at a time.
    fn one_shot_expansion() -> WordMap {
        let attr_list = attributes();
        let mut map = WordMap::default();
        attr_list.expand_annotated_words(parse_word_list(WORD_LIST).unwrap(), &mut map);
        map
    }

    #[test]
    fn blockwise_build_matches_one_shot_expansion() {
        let expected = one_shot_expansion();
        let compact = dictionary();

        assert_eq!(compact.len(), expected.len());
        let mut differing = Vec::new();
        for entry in expected.iter() {
            let Some(index) = compact.exact_index_of(&entry.canonical_spelling) else {
                differing.push(format!("missing {:?}", entry.canonical_spelling));
                continue;
            };
            let metadata = compact.metadata(index);
            // A lemma that is no word of its own (a bare stem) is dropped.
            let mut want = entry.metadata.clone();
            want.derived_from = Default::default();
            want.derived_from.extend(
                entry
                    .metadata
                    .derived_from
                    .iter()
                    .filter(|id| compact.get_word_from_id(id).is_some()),
            );
            if *metadata != want {
                differing.push(format!(
                    "META {}",
                    entry.canonical_spelling.iter().collect::<String>()
                ));
            }
        }
        assert!(
            differing.is_empty(),
            "{} of {} words differ, e.g. {:?}",
            differing.len(),
            expected.len(),
            &differing[..differing.len().min(8)]
        );
    }

    /// *šťastní* (happy) and *Šťastní* (a form of the surname Šťastný) are two words.
    #[test]
    fn a_lookup_ignoring_case_finds_both_capitalizations() {
        let compact = dictionary();
        let lower: Vec<char> = "šťastní".chars().collect();
        let upper: Vec<char> = "Šťastní".chars().collect();
        assert!(compact.contains_exact_word(&lower));
        assert!(compact.contains_exact_word(&upper));
        assert_eq!(compact.get_correct_capitalization_of(&lower), None);
        let mut spellings: Vec<String> = compact
            .get_correct_capitalizations_of(&lower)
            .map(|w| w.iter().collect())
            .collect();
        spellings.sort();
        assert_eq!(spellings, ["Šťastní", "šťastní"]);
    }

    #[test]
    fn fuzzy_matching_agrees_with_the_fst_dictionary() {
        let expected = FstDictionary::new(
            one_shot_expansion()
                .into_iter()
                .map(|entry| (entry.canonical_spelling, entry.metadata))
                .collect(),
        );
        let compact = dictionary();

        for word in [
            "dom",
            "Dom",
            "domm",
            "ťo",
            "chranit",
            "stastni",
            "nezavisle",
            "Bratislva",
            "späť",
            "pomaďarčeného",
            "dĺžeň",
            "veľký",
            "velky",
            "x",
            "Qwertz",
        ] {
            let summary = |dict: &dyn Dictionary| {
                dict.fuzzy_match_str(word, 2, 12)
                    .into_iter()
                    .map(|m| (m.word.iter().collect::<String>(), m.edit_distance))
                    .collect::<Vec<_>>()
            };
            assert_eq!(summary(compact.as_ref()), summary(&expected), "{word}");
            assert_eq!(
                compact.contains_word_str(word),
                expected.contains_word_str(word),
                "{word}"
            );
            assert_eq!(
                compact.get_word_metadata_str(word),
                expected.get_word_metadata_str(word),
                "{word}"
            );
        }
        assert_eq!(compact.word_count(), expected.word_count());
    }

    #[test]
    fn a_pack_reads_back_as_the_dictionary_it_was_written_from() {
        let dict = dictionary();
        let pack = dict.to_pack(7);
        let back = CompactDictionary::from_pack(&pack, 7).ok().unwrap();

        assert_eq!(back.len(), dict.len());
        for index in 0..dict.len() {
            assert_eq!(back.spelling(index), dict.spelling(index));
            assert_eq!(back.metadata(index), dict.metadata(index));
        }
        for word in ["dom", "domy", "šťastní", "Bratislava", "tomu", "xyzzy"] {
            assert_eq!(back.contains_word_str(word), dict.contains_word_str(word));
            assert_eq!(
                back.get_word_metadata_str(word),
                dict.get_word_metadata_str(word)
            );
        }
        let (a, b) = (
            back.fuzzy_match_str("domm", 2, 20),
            dict.fuzzy_match_str("domm", 2, 20),
        );
        assert_eq!(a.len(), b.len());
    }

    /// `bytes` copied to memory that starts at a multiple of eight and lives as
    /// long as the test binary, as a pack compiled into the module does.
    fn leaked_aligned(bytes: &[u8]) -> &'static [u8] {
        let words: &'static mut [u64] = Box::leak(vec![0u64; bytes.len().div_ceil(8)].into());
        // SAFETY: the `u64`s are plain memory at least `bytes.len()` long.
        let all: &'static mut [u8] = unsafe {
            std::slice::from_raw_parts_mut(words.as_mut_ptr().cast::<u8>(), words.len() * 8)
        };
        all[..bytes.len()].copy_from_slice(bytes);
        &all[..bytes.len()]
    }

    #[test]
    fn a_static_pack_is_read_in_place_and_answers_like_the_dictionary() {
        let dict = dictionary();
        let pack = leaked_aligned(&dict.to_pack(7));
        let back = CompactDictionary::from_static_pack(pack, 7).ok().unwrap();

        assert!(matches!(back.text, Cow::Borrowed(_)));
        assert!(matches!(back.slots, Cow::Borrowed(_)));
        assert!(matches!(back.meta_of, Cow::Borrowed(_)));
        assert!(matches!(back.fst.as_fst().as_inner(), Cow::Borrowed(_)));
        assert_eq!(back.cached_word_hash(), Some(7));
        assert_eq!(dict.cached_word_hash(), None);
        assert_eq!(back.len(), dict.len());
        for index in 0..dict.len() {
            assert_eq!(back.spelling(index), dict.spelling(index));
            assert_eq!(back.metadata(index), dict.metadata(index));
        }
        for word in [
            "dom",
            "Dom",
            "domy",
            "šťastní",
            "Šťastní",
            "tomu",
            "xyzzy",
            "usa",
        ] {
            assert_eq!(back.contains_word_str(word), dict.contains_word_str(word));
            assert_eq!(
                back.get_word_metadata_str(word),
                dict.get_word_metadata_str(word)
            );
            let chars: Vec<char> = word.chars().collect();
            let caps = |d: &CompactDictionary| {
                let mut v: Vec<String> = d
                    .get_correct_capitalizations_of(&chars)
                    .map(|w| w.iter().collect())
                    .collect();
                v.sort();
                v
            };
            assert_eq!(caps(&back), caps(&dict), "{word}");
        }
        let summary = |d: &CompactDictionary| {
            d.fuzzy_match_str("domm", 2, 20)
                .into_iter()
                .map(|m| (m.word.iter().collect::<String>(), m.edit_distance))
                .collect::<Vec<_>>()
        };
        assert_eq!(summary(&back), summary(&dict));

        // The same bytes one byte off alignment are copied, with the same answers.
        let shifted = leaked_aligned(&[&[0u8][..], &dict.to_pack(7)].concat());
        let copied = CompactDictionary::from_static_pack(&shifted[1..], 7)
            .ok()
            .unwrap();
        assert!(matches!(copied.offsets, Cow::Owned(_)));
        assert_eq!(summary(&copied), summary(&dict));
    }

    #[test]
    fn a_pack_that_does_not_fit_is_refused_and_never_read_past_its_end() {
        let pack = dictionary().to_pack(7);
        let refused = |bytes: &[u8], stamp| CompactDictionary::from_pack(bytes, stamp).is_err();

        assert!(refused(&pack, 8), "another stamp");
        assert!(refused(b"", 7));
        assert!(refused(b"not a pack at all", 7));
        let mut other_format = pack.clone();
        other_format[4] ^= 1;
        assert!(refused(&other_format, 7));
        for cut in [3, 20, 60, 5_000, pack.len() / 2, pack.len() - 1] {
            assert!(refused(&pack[..cut], 7), "cut at {cut}");
        }
        let mut longer = pack.clone();
        longer.extend([0; 8]);
        assert!(refused(&longer, 7), "longer than the header says");
    }

    #[test]
    fn prefix_searches_agree_with_the_spellings_and_decoded_words_stay_put() {
        let dict = dictionary();
        let chars = |w: &str| w.chars().collect::<Vec<char>>();
        let found = |v: Vec<Cow<'_, [char]>>| {
            let mut v: Vec<String> = v.iter().map(|w| w.iter().collect()).collect();
            v.sort();
            v
        };
        let prefix = chars("nezávisl");
        let mut want: Vec<String> = (0..dict.len())
            .map(|i| dict.spelling_str(i).to_owned())
            .filter(|w| w.starts_with("nezávisl"))
            .collect();
        want.sort();
        assert!(want.len() > 5);
        assert_eq!(found(dict.find_words_with_prefix(&prefix)), want);
        let word: Vec<char> = chars("nezávislejšie");
        let mut want: Vec<String> = (1..=word.len())
            .map(|end| word[..end].iter().collect::<String>())
            .filter(|w| dict.contains_exact_word_str(w))
            .collect();
        assert!(want.len() >= 4);
        want.sort();
        assert_eq!(
            found(dict.find_words_with_common_prefix(&chars("nezávislejšie"))),
            want
        );

        // A spelling handed out stays where it is while many more are decoded.
        let first = dict.spelling(0);
        let (ptr, copy) = (first.as_ptr(), first.to_vec());
        for i in 0..20_000 {
            dict.spelling(i);
        }
        assert_eq!(dict.spelling(0).as_ptr(), ptr);
        assert_eq!(first, &copy[..]);
    }

    #[test]
    fn the_folded_key_of_text_matches_the_one_of_characters() {
        let dict = dictionary();
        for i in 0..dict.len() {
            let text = dict.spelling_str(i);
            let chars: Vec<char> = text.chars().collect();
            assert_eq!(folded_key_str(text), folded_key(&chars), "{text}");
        }
        for word in [
            "Don\u{2019}t",
            "A\u{2013}B",
            "\u{201C}X\u{201D}",
            "ẞ",
            "İstanbul",
            "ǅ",
            "ΣΑΣ",
            "1a",
        ] {
            let chars: Vec<char> = word.chars().collect();
            assert_eq!(folded_key_str(word), folded_key(&chars), "{word}");
        }
    }

    /// The lookup table is baked on one machine and read on another (the
    /// WebAssembly module is 32-bit), so its key must not depend on the platform.
    #[test]
    fn the_folded_key_is_the_same_on_every_platform() {
        let key = |w: &str| folded_key(&w.chars().collect::<Vec<_>>());
        assert_eq!(key("Šťastní"), key("šťastní"));
        assert_eq!(key("šťastní"), 7_108_510_656_572_132_096);
    }

    #[test]
    fn metadata_is_shared_between_words() {
        let compact = dictionary();
        assert!(
            compact.distinct_metadata() * 20 < compact.len(),
            "{} distinct values for {} words",
            compact.distinct_metadata(),
            compact.len()
        );
    }
}
