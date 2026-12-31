//! Expands the word list through the annotations.
//!
//! Copied from Dronakurl/harper-german (`src/spell/compact_dict.rs` at 2bb4c08, Apache-2.0),
//! where it fills another kind of dictionary; here the forms are handed to the caller.

use harper_core::spell::CaseFoldedWordId;
use harper_core::spell::rune::{AttributeList, word_list::AnnotatedWord};
use harper_core::spell::word_map::{WordMap, WordMapEntry};

/// The id that every capitalization of `word` shares.
fn case_folded_id(word: &[char]) -> u64 {
    CaseFoldedWordId::from_word_chars(word).0.hash
}

/// How many headwords are expanded between two hand-overs.
const BLOCK: usize = 8192;

/// How many guesses [`expand_in_blocks`] makes at where a form sits in its sorted list.
const INTERPOLATION_STEPS: usize = 8;

/// Expand `word_list` through `attr_list` and hand every form over to `finished`, with the same
/// result as expanding it into one [`WordMap`] and a fraction of the memory.
///
/// The expansion cannot simply be cut into independent pieces: two headwords can produce the
/// same form, and which one wins the spelling depends on the code path that got there. A first
/// pass therefore expands each block into a map of its own, on as many threads as there are,
/// only to learn the last block that produces each form. The second pass expands the blocks in
/// order into one working map, and after each block hands over every form that no later block
/// produces. What stays in the working map is exactly what a later block can still change.
pub fn expand_in_blocks(
    attr_list: &AttributeList,
    word_list: &[AnnotatedWord],
    mut finished: impl FnMut(WordMapEntry),
) {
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
                .map(|h| h.join().expect("the dictionary pre-pass panicked"))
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

    let mut working = WordMap::default();
    for (index, block) in blocks.iter().enumerate() {
        attr_list.expand_annotated_words(block.iter().cloned(), &mut working);
        // The map iterates in an order that changes from run to run; the
        // dictionary should not inherit that.
        let mut done = Vec::new();
        for entry in std::mem::take(&mut working) {
            if last_block(case_folded_id(&entry.canonical_spelling)) == index {
                done.push(entry);
            } else {
                working.insert(entry);
            }
        }
        done.sort_unstable_by(|a, b| a.canonical_spelling.cmp(&b.canonical_spelling));
        done.into_iter().for_each(&mut finished);
    }
}
