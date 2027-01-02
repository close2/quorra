//! A document that is a folder of files, and what is said when files leave it (ADR 11617).
//!
//! ISO 32000-2 §12.3.5.1: a catalog with a `/Collection` is presented as a portable collection, its files
//! in front and its own pages a cover that "needs to contain information that helps the user understand
//! what is contained in the collection". ISO 19005 forbids none of it, and where its rules for embedded
//! files take a file out, the rows for those say what became of each one. Two things are left, which are
//! this module's.
//!
//! - **The folder is named**, in the report and in the file's history: a person who reads that two
//!   attachments went learns here that they were the document and its pages the cover. What the folder said
//!   of a file that left it is named with it: its place among the folders (§12.3.5.2) and the fields of its
//!   collection item (§7.11.6), since both stood in the specification or the key that went.
//! - **A folder with no file left is no folder.** Its `/Collection` goes with the last one, so that a viewer
//!   opens the pages instead of an empty list.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use pdf_model::collection::{self, Collection, Folder};
use pdf_syntax::Document;
use pdf_syntax::object::{Object, ObjectId};
use pdf_syntax::tree;

use super::report::{AttachmentAnswer, AttachmentOutcome};

/// The most files that left the folder whose place and fields are named; the rest are counted.
const MOST_DESCRIBED: usize = 1024;

/// The longest value of a field that is named whole.
const LONGEST_VALUE: usize = 1024;

/// The files of the catalog's `/EmbeddedFiles`: each key, and the specification where it is an object.
fn files(document: &Document) -> Vec<(String, Option<ObjectId>, Object)> {
    let Ok(catalog) = document.catalog() else {
        return Vec::new();
    };
    let names = document.get_key(&catalog, "Names");
    let files = names.as_dict().map_or(Object::Null, |names| {
        document.get_key(names, "EmbeddedFiles")
    });
    let Some(files) = files.as_dict() else {
        return Vec::new();
    };
    let resolve = |object: &Object| document.resolve(object);
    tree::name_entries_within(files, &resolve, tree::MAX_TREE_PAIRS)
        .pairs
        .into_iter()
        .map(|(key, value)| {
            let at = value.as_reference();
            (pdf_syntax::text_string(&key), at, resolve(&value))
        })
        .collect()
}

/// The specifications the catalog's `/EmbeddedFiles` names that are objects.
pub(super) fn specifications(document: &Document) -> BTreeSet<ObjectId> {
    files(document)
        .into_iter()
        .filter_map(|(_, at, _)| at)
        .collect()
}

/// Whether the document is a folder and taking `removed` out leaves no file in it.
pub(super) fn is_emptied_by(document: &Document, removed: &BTreeSet<ObjectId>) -> bool {
    if removed.is_empty() || Collection::read(document).is_none() {
        return false;
    }
    let files = files(document);
    !files.is_empty()
        && files
            .iter()
            .all(|(_, at, _)| at.is_some_and(|at| removed.contains(&at)))
}

/// What is said of a document that is a folder of files: how many it holds, what became of them, and what
/// the folder said of each that left. `None` for a document that is no folder, or a folder of nothing.
pub(super) fn said(
    document: &Document,
    removed: &BTreeSet<ObjectId>,
    outcomes: &[AttachmentOutcome],
    stays_a_folder: bool,
) -> Option<String> {
    let folder = Collection::read(document)?;
    let files = files(document);
    if files.is_empty() {
        return None;
    }
    let as_pages: BTreeSet<ObjectId> = outcomes
        .iter()
        .filter(|outcome| matches!(outcome.answer, AttachmentAnswer::AppendedAsPages(_)))
        .map(|outcome| outcome.object)
        .collect();
    let left: Vec<_> = files
        .iter()
        .filter_map(|(key, at, file)| {
            at.filter(|at| removed.contains(at))
                .map(|at| (key, at, file))
        })
        .collect();
    let paged = left
        .iter()
        .filter(|(_, at, _)| as_pages.contains(at))
        .count();
    let mut out = format!(
        "the document is a collection, a folder of {} file(s) whose own pages are its cover (ISO 32000-2 \
         \u{a7}12.3.5): {} stay files in it, {paged} are set as appended pages and {} are not in this archive",
        files.len(),
        files.len().saturating_sub(left.len()),
        left.len().saturating_sub(paged),
    );
    let places = places(folder.folders.as_ref());
    let described: Vec<String> = left
        .iter()
        .filter_map(|(key, _, file)| described(document, &folder, &places, key, file))
        .collect();
    if !described.is_empty() {
        out.push_str("; of the files that left it the folder said: ");
        out.push_str(
            &described
                .iter()
                .take(MOST_DESCRIBED)
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join("; "),
        );
        let more = described.len().saturating_sub(MOST_DESCRIBED);
        if more > 0 {
            let _ = write!(out, "; and of {more} more, which are not listed");
        }
    }
    if !stays_a_folder {
        out.push_str(
            "; no file is left in it, so its Collection entry goes and the document opens as its pages",
        );
    }
    Some(out)
}

/// The path of every folder by its number, from the root's name down.
fn places(root: Option<&Folder>) -> BTreeMap<u32, String> {
    let mut out = BTreeMap::new();
    let mut queue: Vec<(&Folder, String)> = root
        .map(|root| (root, root.name.clone()))
        .into_iter()
        .collect();
    while let Some((folder, path)) = queue.pop() {
        for child in &folder.children {
            queue.push((child, format!("{path}/{}", child.name)));
        }
        out.entry(folder.id).or_insert(path);
    }
    out
}

/// What the folder said of one file: where it stood and its fields, `None` where it said nothing.
fn described(
    document: &Document,
    folder: &Collection,
    places: &BTreeMap<u32, String>,
    key: &str,
    file: &Object,
) -> Option<String> {
    let (place, name) =
        collection::folder_of(key).map_or((None, key), |(id, name)| (places.get(&id), name));
    let mut facts = Vec::new();
    if let Some(place) = place {
        facts.push(format!("in the folder {place}"));
    }
    let item = file
        .as_dict()
        .map_or_default(|file| collection::item(document, file));
    for (field, value) in &item.values {
        let label = folder
            .schema
            .get(field)
            .map_or(field.as_str(), |field| field.name.as_str());
        let text = match &value.data {
            Object::String(text) => pdf_syntax::text_string(text),
            other => {
                let mut written = Vec::new();
                if pdf_syntax::write::object(other, &mut written).is_err() {
                    continue;
                }
                String::from_utf8_lossy(&written).into_owned()
            }
        };
        let text = if text.chars().count() > LONGEST_VALUE {
            let kept: String = text.chars().take(LONGEST_VALUE).collect();
            format!("{kept}… (cut here)")
        } else {
            text
        };
        facts.push(format!(
            "{label}: {}{text}",
            value.prefix.as_deref().unwrap_or_default()
        ));
    }
    (!facts.is_empty()).then(|| format!("{name} ({})", facts.join(", ")))
}
