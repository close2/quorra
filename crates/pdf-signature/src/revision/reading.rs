//! Whether an object an update left in its place still reads as it did when it was signed.
//!
//! A cross-reference entry says where an object is filed, and what a reader takes from there may
//! rest on more of the file: on the `/Length` a stream names (ISO 32000-2 §7.3.10, EXAMPLE 3), on
//! what an object stream's dictionary refers to (§7.5.7), on the bytes that follow the signed
//! revision where a stated length reaches into them, and, where the entry is wrong, on whichever
//! header in the file names the object. An update writes all of those without touching the entry.
//! So the place is never taken for the content: both states are read, through the one reader the
//! program shows the document with, and what they answer is compared (ADR 9969).

use std::collections::BTreeSet;

use pdf_syntax::{Document, Object, repair};

use super::{NotComparable, changed_keys, same_value, steps};

/// The bytes of stream data one pair of readers may hold before the next takes over, for the
/// reason [`super::reach`] gives.
#[cfg(not(test))]
const HELD_BY_ONE_PAIR: usize = 64 * 1024 * 1024;
/// A size a test's file reaches.
#[cfg(test)]
const HELD_BY_ONE_PAIR: usize = 64 * 1024;

/// The pairs one comparison opens. Each reads the cross-reference table again, so a file of many
/// small streams that each expand to a large one would otherwise cost its table once for each.
const PAIRS: usize = 64;

/// Those of `numbers`, whose entries place them alike in both states, that do not read alike.
///
/// An object the two tables give one entry, and whose reading stays inside the bytes both states
/// hold, reads alike and is not read here: [`Document::is_read_within`] parses the current file once
/// for all the signatures that are compared with it, where reading both states would read the whole
/// file twice for each. Everything else is read in both (ADR 9958).
///
/// # Errors
///
/// [`NotComparable::NotReadOneWay`] where what either state answers is not one answer: a reference
/// cycle met while an object loads reads null from wherever it was entered, and a reader past one
/// of its bounds reads null from there on, so the two could agree here on what a page never shows
/// (ADR 9959). Also where the streams of the file lie inside one another, which is the only way
/// they hold more than the file does, and where [`PAIRS`] are spent.
pub(super) fn read_otherwise(
    signed: &Document,
    current: &Document,
    numbers: &[u32],
) -> Result<Vec<u32>, NotComparable> {
    let end = signed.bytes().len();
    let is_plain = signed.trailer().get("Encrypt").is_none();
    let numbers: Vec<u32> = numbers
        .iter()
        .copied()
        .filter(|&number| {
            steps::step();
            !(is_plain
                && signed.xref().location(number) == current.xref().location(number)
                && current.is_read_within(number, end))
        })
        .collect();
    if numbers.is_empty() {
        return Ok(Vec::new());
    }
    let reopened = || {
        steps::open();
        let again = |document: &Document| {
            Document::open_with_limits(document.bytes().clone(), document.limits())
        };
        Some((again(signed).ok()?, again(current).ok()?))
    };
    let mut readers = reopened();
    let mut pairs = 1_usize;
    let mut held = 0_usize;
    // Streams that do not lie inside one another hold no more than the file between them.
    let mut left = signed.bytes().len().saturating_add(current.bytes().len());
    let mut otherwise = Vec::new();
    for &number in &numbers {
        steps::step();
        let expanded = readers.as_ref().map_or(0, |(before, after)| {
            before
                .bytes_expanded()
                .saturating_add(after.bytes_expanded())
        });
        if held.saturating_add(expanded) > HELD_BY_ONE_PAIR {
            is_read_one_way(readers.as_ref(), signed, current)?;
            pairs = pairs.saturating_add(1);
            if pairs > PAIRS {
                return Err(NotComparable::NotReadOneWay);
            }
            readers = reopened();
            held = 0;
        }
        // A document opened with a password does not open again without it. The two at hand read
        // the same objects and only hold more of them.
        let (before, after) = readers
            .as_ref()
            .map_or((signed, current), |(before, after)| (before, after));
        let was = before.get(before.defined_id(number));
        let is = after.get(after.defined_id(number));
        for object in [&was, &is] {
            if let Object::Stream(stream) = object {
                held = held.saturating_add(stream.data.len());
                left = left
                    .checked_sub(stream.data.len())
                    .ok_or(NotComparable::NotReadOneWay)?;
                steps::steps(stream.data.len());
            }
        }
        // §7.3.10 identifies an object by its generation too: one repeated at another is not the
        // object the signed references name.
        if before.generation_of(number) != after.generation_of(number) || !same_object(&was, &is) {
            otherwise.push(number);
        }
    }
    is_read_one_way(readers.as_ref(), signed, current)?;
    Ok(otherwise)
}

/// Fails where either reader met a cycle or a bound of its own, after which what it answers
/// depends on the order it was asked in.
fn is_read_one_way(
    readers: Option<&(Document, Document)>,
    signed: &Document,
    current: &Document,
) -> Result<(), NotComparable> {
    let (before, after) = readers.map_or((signed, current), |(before, after)| (before, after));
    let is_settled = [before, after].into_iter().all(|document| {
        document.cuts().is_empty()
            && !document
                .repair_classes()
                .iter()
                .any(|class| class.name == repair::REFERENCE_CYCLE.name)
    });
    if is_settled {
        Ok(())
    } else {
        Err(NotComparable::NotReadOneWay)
    }
}

/// The objects an update states a damaged dictionary for that neither state reads otherwise.
///
/// `Document::get` is not the only reader: where it answers null, a page object and a Type 3
/// font's `/CharProcs` (ISO 32000-2 §9.6.4) are drawn from the entries of the last header in the
/// file that names the number, whatever any table says. So a header past `end`, or one whose
/// entries run past it, speaks for an object no entry was written for (ADR 9959).
pub(super) fn damaged_by_the_update(signed: &Document, current: &Document, end: usize) -> Vec<u32> {
    current
        .damaged_dictionaries()
        .iter()
        .filter(|&(&number, damaged)| {
            steps::step();
            damaged.stopped_at >= end
                && signed.xref().location(number) == current.xref().location(number)
                && matches!(current.get(current.defined_id(number)), Object::Null)
        })
        .map(|(&number, _)| number)
        .collect()
}

/// Whether two readings of one object say the same, a stream's data included.
///
/// Two streams that neither reading could decrypt are alike here: both hold no data, and nothing
/// can be shown of either.
pub(super) fn same_object(before: &Object, after: &Object) -> bool {
    match (before, after) {
        (Object::Stream(before), Object::Stream(after)) => {
            before.decryption_failed == after.decryption_failed
                && before.data == after.data
                && changed_keys(&before.dict, &after.dict).is_empty()
        }
        (Object::Stream(_), _) | (_, Object::Stream(_)) => false,
        (before, after) => same_value(Some(before), Some(after)),
    }
}

/// How many levels and how many nodes of a page tree are followed, which is as far as
/// `pdf_model::Pages` follows one: past them it finds its pages by a scan, as it does where the
/// tree leads to none.
const MAX_TREE_DEPTH: usize = 1024;
/// See [`MAX_TREE_DEPTH`].
const MAX_TREE_NODES: usize = 1 << 20;

/// Whether the page tree of `document` leads to a page: a dictionary with no `/Kids` that does not
/// call itself a node of the tree (§7.7.3.2, Table 30, has `/Kids` required of one).
///
/// Where it leads to none, a reader looks for page objects by their headers over the whole file,
/// and what an update appends decides which it finds although no table lists it.
pub(super) fn leads_to_a_page(document: &Document) -> bool {
    let Ok(catalog) = document.catalog() else {
        return false;
    };
    let mut entered = BTreeSet::new();
    let mut waiting: Vec<(Object, usize)> = catalog
        .get("Pages")
        .cloned()
        .into_iter()
        .map(|root| (root, 0))
        .collect();
    let mut visited = 0_usize;
    while let Some((node, depth)) = waiting.pop() {
        steps::step();
        visited = visited.saturating_add(1);
        if depth > MAX_TREE_DEPTH || visited > MAX_TREE_NODES {
            return false;
        }
        if let Object::Reference(id) = node
            && !entered.insert(id)
        {
            continue;
        }
        let node = document.resolve(&node);
        let Some(node) = node.as_dict() else {
            continue;
        };
        if let Object::Array(kids) = document.get_key(node, "Kids") {
            let below = depth.saturating_add(1);
            waiting.extend(kids.iter().rev().map(|kid| (kid.clone(), below)));
        } else if document
            .get_key(node, "Type")
            .as_name()
            .is_none_or(|kind| kind.as_bytes() != b"Pages")
        {
            return true;
        }
    }
    false
}
