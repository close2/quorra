//! A source document's object closure copied into an [`Assembly`], with edits standing in for
//! the objects they replace.
//!
//! The walk both whole-file writers of one document share: `pdf-transform`'s optimise, which
//! crosses a signed file's fields unsigned, and [`crate::write::fresh_copy`], which crosses a
//! reader's edit log (ADR 4219). An edit takes a reserved slot where its object would have been
//! copied, the walk reaches what the *edit* refers to rather than what the source stated, and
//! [`place_edits`] fills each slot once every number is known. An edit may also name an object
//! the source does not hold — §7.5.6's new objects, numbered past the source's `/Size` — and it
//! crosses the same way.
//!
//! The walk copies from the assembly's first source.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use super::{Assembly, AssemblyError};
use crate::Document;
use crate::object::{Dictionary, Object, ObjectId, Stream};

/// The deepest an object's value tree is walked for references.
///
/// One more than [`crate::Limits::DEFAULT`]'s `max_depth`, so that every object the parser
/// admitted has its references reached; the serializer's own rewrite depth is the same number
/// for the same reason.
pub const MAX_CLOSURE_DEPTH: usize = 257;

/// The edits a copy carries: the value each object crosses as, in the *source's* numbering.
pub type Edits = BTreeMap<ObjectId, Object>;

/// A pass asked before each object is copied, which may put an object of its own in its place.
pub trait Substitute {
    /// Reserves a slot for `id` where the pass replaces it, answering the slot; `None` where the
    /// walk should copy it as it is. The replacement's references are walked as a copy's are.
    ///
    /// # Errors
    ///
    /// The assembly's, where the slot cannot be reserved.
    fn take(
        &mut self,
        assembly: &mut Assembly<'_>,
        document: &Document,
        id: ObjectId,
    ) -> Result<Option<ObjectId>, AssemblyError>;
}

/// Copies `start` and everything it reaches into the assembly, answering its output number.
///
/// Breadth-first in `Dictionary`'s own key order, which is sorted, so the output's numbering is
/// a function of the source's object graph — RFC 0002 section 9's first layer.
///
/// With `prune` false the closure is still walked, and every object number the trailer's
/// `/Size` declares is copied besides. Table 15 makes `/Size` "\[t]he total number of entries in
/// the PDF file's cross-reference table", and §7.5.4 numbers those entries 0 to `/Size` − 1
/// with 0 the free head, so 1 to `/Size` − 1 is every number the file states anything about.
///
/// # Errors
///
/// The assembly's, where it cannot number an object.
pub fn copy_closure(
    assembly: &mut Assembly<'_>,
    document: &Document,
    start: ObjectId,
    prune: bool,
) -> Result<ObjectId, AssemblyError> {
    copy_closure_with(assembly, document, start, prune, None, &Edits::new())
}

/// [`copy_closure`], with `substitute` asked before each object is copied and `edits` crossing
/// in place of the objects they name. [`place_edits`] fills the edits' slots afterwards.
///
/// # Errors
///
/// The assembly's, where it cannot number an object.
pub fn copy_closure_with<'s>(
    assembly: &mut Assembly<'_>,
    document: &Document,
    start: ObjectId,
    prune: bool,
    mut substitute: Option<&mut (dyn Substitute + 's)>,
    edits: &Edits,
) -> Result<ObjectId, AssemblyError> {
    let mapped = match assembly.copied(0, start) {
        Some(already) => already,
        None if edits.contains_key(&start) => assembly.replace(0, start)?,
        None => assembly.copy(0, start)?,
    };
    let mut queue: VecDeque<ObjectId> = VecDeque::new();
    queue.push_back(start);

    if !prune {
        // not a repair: a `/Size` absent or past `u32` adds no number to the walk, which still
        // copies the closure; nothing stands in for the value.
        let size = document
            .trailer()
            .get("Size")
            .and_then(Object::as_integer)
            .unwrap_or(0);
        // not a repair: the same bound, as an object number.
        let size = u32::try_from(size).unwrap_or(0);
        // The numbers the cross-reference table names, below `/Size`: a number it does not name
        // is §7.3.10's undefined object, a null copied by no one, so walking `1..size` asked the
        // table about every number a hostile `/Size` states, and cached a null for each (review
        // 2490, N08; ADR 5806).
        let numbers = document.xref().object_numbers();
        for number in numbers.filter(|number| (1..size).contains(number)) {
            let id = document.defined_id(number);
            if document.get(id) == Object::Null {
                continue;
            }
            if assembly.copied(0, id).is_none() {
                copy_or_take(assembly, document, id, substitute.as_deref_mut(), edits)?;
                queue.push_back(id);
            }
        }
    }

    while let Some(id) = queue.pop_front() {
        // not a repair: an object the edits do not name crosses as the source states it.
        let value = edits.get(&id).cloned().unwrap_or_else(|| document.get(id));
        reach(
            assembly,
            document,
            &value,
            0,
            &mut queue,
            substitute.as_deref_mut(),
            edits,
        )?;
    }
    Ok(mapped)
}

/// Every reference in `value` copied with its closure, for a value the caller places itself —
/// a direct dictionary the trailer states, say.
///
/// # Errors
///
/// The assembly's, where it cannot number an object.
pub fn copy_references_of(
    assembly: &mut Assembly<'_>,
    document: &Document,
    value: &Object,
    edits: &Edits,
) -> Result<(), AssemblyError> {
    let mut queue: VecDeque<ObjectId> = VecDeque::new();
    reach(assembly, document, value, 0, &mut queue, None, edits)?;
    while let Some(id) = queue.pop_front() {
        // not a repair: an object the edits do not name crosses as the source states it.
        let value = edits.get(&id).cloned().unwrap_or_else(|| document.get(id));
        reach(assembly, document, &value, 0, &mut queue, None, edits)?;
    }
    Ok(())
}

/// Fills the slot each edit reserved, its references restated in the output's numbering. An
/// edit the walk never reached takes no slot, since nothing in the output refers to it; a caller
/// whose edits are a person's asks [`Assembly::copied`] about each first, as
/// [`crate::write::fresh_copy`] does.
///
/// # Errors
///
/// The assembly's, where a slot was not the reserved one the walk handed out.
pub fn place_edits(assembly: &mut Assembly<'_>, edits: &Edits) -> Result<(), AssemblyError> {
    for (id, edited) in edits {
        let Some(slot) = assembly.copied(0, *id) else {
            continue;
        };
        let renumbered = in_output_numbering(assembly, edited, 0);
        assembly.place(slot, renumbered)?;
    }
    Ok(())
}

/// One source value with every reference restated as the output's number, and §7.3.10's null
/// where the output holds no such object.
pub fn in_output_numbering(assembly: &Assembly<'_>, value: &Object, depth: usize) -> Object {
    if depth >= MAX_CLOSURE_DEPTH {
        return Object::Null;
    }
    let deeper = depth.saturating_add(1);
    let dictionary = |dict: &Dictionary| {
        let mut out = Dictionary::new();
        for (key, item) in dict.iter() {
            out.insert(key.clone(), in_output_numbering(assembly, item, deeper));
        }
        out
    };
    match value {
        Object::Reference(id) => assembly
            .copied(0, *id)
            .map_or(Object::Null, Object::Reference),
        Object::Array(items) => Object::Array(
            items
                .iter()
                .map(|item| in_output_numbering(assembly, item, deeper))
                .collect(),
        ),
        Object::Dictionary(dict) => Object::Dictionary(dictionary(dict)),
        Object::Stream(stream) => Object::Stream(Arc::new(Stream {
            dict: dictionary(&stream.dict),
            data: stream.data.clone(),
            decryption_failed: stream.decryption_failed,
        })),
        other => other.clone(),
    }
}

/// Copies one source object, or lets an edit or the substitute pass take its slot.
fn copy_or_take<'s>(
    assembly: &mut Assembly<'_>,
    document: &Document,
    id: ObjectId,
    substitute: Option<&mut (dyn Substitute + 's)>,
    edits: &Edits,
) -> Result<ObjectId, AssemblyError> {
    if edits.contains_key(&id) {
        return assembly.replace(0, id);
    }
    if let Some(substitute) = substitute
        && let Some(slot) = substitute.take(assembly, document, id)?
    {
        return Ok(slot);
    }
    assembly.copy(0, id)
}

/// Every reference in one value, copied and queued.
fn reach<'s>(
    assembly: &mut Assembly<'_>,
    document: &Document,
    value: &Object,
    depth: usize,
    queue: &mut VecDeque<ObjectId>,
    mut substitute: Option<&mut (dyn Substitute + 's)>,
    edits: &Edits,
) -> Result<(), AssemblyError> {
    if depth >= MAX_CLOSURE_DEPTH {
        return Ok(());
    }
    let deeper = depth.saturating_add(1);
    match value {
        Object::Reference(id) => {
            if assembly.copied(0, *id).is_some() {
                return Ok(());
            }
            // §7.3.10: a reference to an object the file does not hold "shall be treated as a
            // reference to the null object", and an object whose value *is* null says the same
            // thing. Neither is written, and the serializer states §7.3.10's null in place of the
            // reference and counts it. An edit is asked first, because it may be an object the
            // source never held.
            // not a repair: an object the edits do not name is the source's.
            let stated = edits.get(id).cloned().unwrap_or_else(|| document.get(*id));
            if stated == Object::Null {
                return Ok(());
            }
            copy_or_take(assembly, document, *id, substitute, edits)?;
            queue.push_back(*id);
        }
        Object::Array(items) => {
            for item in items.iter() {
                reach(
                    assembly,
                    document,
                    item,
                    deeper,
                    queue,
                    substitute.as_deref_mut(),
                    edits,
                )?;
            }
        }
        Object::Dictionary(dict) => {
            for (_, item) in dict.iter() {
                reach(
                    assembly,
                    document,
                    item,
                    deeper,
                    queue,
                    substitute.as_deref_mut(),
                    edits,
                )?;
            }
        }
        Object::Stream(stream) => {
            for (key, item) in stream.dict.iter() {
                // §7.3.8.2's `/Length` is re-derived by the writer as a direct integer, so an
                // object the source stated it in is referred to by nothing in the output. Not
                // following it is what keeps that object out — and what keeps a second run of
                // optimise from removing something the first one left.
                if key.as_bytes() == b"Length" {
                    continue;
                }
                reach(
                    assembly,
                    document,
                    item,
                    deeper,
                    queue,
                    substitute.as_deref_mut(),
                    edits,
                )?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The unpruned closure asks the document about the numbers its table names, not every
    /// number below a stated `/Size`** (review 2490, N08; ADR 5806). A three-object file stating
    /// `/Size 1000000` once asked a million numbers and cached a null for each; the plant is held
    /// at a million rather than the 2^31 the finding names, so that the failing run stays small on
    /// a shared machine.
    #[test]
    fn an_unpruned_closure_walks_the_table_not_the_stated_size() {
        let mut bytes = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for chunk in [
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
            "2 0 obj\n<< /Type /Pages /Count 1 /Kids [3 0 R] >>\nendobj\n",
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>\nendobj\n",
        ] {
            offsets.push(bytes.len());
            bytes.extend_from_slice(chunk.as_bytes());
        }
        let table = bytes.len();
        bytes.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
        for offset in offsets {
            bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        bytes.extend_from_slice(
            format!("trailer\n<< /Size 1000000 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n")
                .as_bytes(),
        );
        let Ok(document) = Document::open(bytes) else {
            panic!("the file is well formed");
        };
        let mut assembly = Assembly::new(vec![&document]);
        let copied = copy_closure_with(
            &mut assembly,
            &document,
            ObjectId::new(1, 0),
            false,
            None,
            &Edits::new(),
        );
        assert!(copied.is_ok(), "the closure is copied: {copied:?}");
        assert!(
            document.cached_objects() <= document.xref().len(),
            "{} numbers cached for a table of {}",
            document.cached_objects(),
            document.xref().len()
        );
    }
}
