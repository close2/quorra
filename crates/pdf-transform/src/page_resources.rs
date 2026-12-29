//! Which of a shared resource dictionary's entries one page of a piece uses (ADR 11140).
//!
//! ISO 32000-2 §7.8.3 has a content stream name its fonts, pictures and patterns through the
//! page's `/Resources`, and §7.7.3.4 lets a page inherit that dictionary, so a producer may write
//! one dictionary for a whole document. A split that copied it would put every font and picture of
//! the document into every page's file. So where a page left behind has the same dictionary, or
//! the same dictionary of fonts or pictures, the piece's page is given the entries it uses.
//!
//! **An entry is left out only where the content shows it is not used**, and what is not known
//! keeps all of them. An entry is used where any name of the page's content is its key, whatever
//! operator the name stands under: names are cheap to read and hard to misread. Everything is kept
//! where:
//!
//! - the content does not decode whole, or holds an inline image, whose samples are no tokens;
//! - something the page draws has no resources of its own and so looks its names up in the
//!   page's: a form `XObject` (Table 93), a Type 3 font (Table 110), a tiling pattern, or an
//!   annotation's appearance stream, at any depth below the entries kept;
//! - looking for one of those passes [`MOST_VISITS`] objects.
//!
//! `/DefaultGray`, `/DefaultRGB` and `/DefaultCMYK` are used without being named (§8.6.5.6) and are
//! always kept, and so is a category Table 34 does not list.

use std::collections::{BTreeMap, BTreeSet};

use pdf_model::{Page, Pages};
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::{Document, Lexer, Token};

/// How many objects are looked through below one page's resources before all of them are kept.
const MOST_VISITS: usize = 20_000;

/// How deep one object's direct values are followed.
const MAX_DEPTH: usize = 64;

/// The categories an entry is left out of. `/Properties` is named by marked content alone, which
/// decides what is shown (§8.11.3.2), and weighs nothing.
const PRUNED: [&[u8]; 6] = [
    b"ExtGState",
    b"ColorSpace",
    b"Pattern",
    b"Shading",
    b"XObject",
    b"Font",
];

/// The names a content stream states, or `None` where it holds an inline image, whose samples
/// are not tokens: a byte of them that opens a string would hide the names behind it.
pub(crate) fn names_stated(content: &[u8]) -> Option<BTreeSet<Vec<u8>>> {
    let mut names = BTreeSet::new();
    let mut lexer = Lexer::new(content);
    while let Some(token) = lexer.next_token() {
        match token {
            Token::Name(name) => {
                names.insert(name);
            }
            Token::Keyword(b"BI") => return None,
            _ => {}
        }
    }
    Some(names)
}

/// Which pages of a document state each resource dictionary, read once for a whole split.
#[derive(Debug, Default)]
pub(crate) struct Shared {
    /// Each object that is a page's `/Resources`, or one of the dictionaries in it, with the
    /// pages it serves, in order.
    pages: BTreeMap<ObjectId, Vec<usize>>,
    /// The pages that inherit their resources from the page tree.
    inherit: Vec<usize>,
}

impl Shared {
    /// Reads every page's dictionary.
    pub(crate) fn of(document: &Document, pages: &[Option<ObjectId>]) -> Self {
        let mut shared = Self::default();
        for (index, id) in pages.iter().enumerate() {
            let Some(id) = id else {
                continue;
            };
            let Some(stated) = stated(document, *id) else {
                shared.inherit.push(index);
                continue;
            };
            for id in objects_of(document, &stated) {
                shared.pages.entry(id).or_default().push(index);
            }
        }
        shared
    }

    /// Whether a page the piece leaves behind has part of the resources of the page `index`.
    fn beyond(
        &self,
        document: &Document,
        stated: Option<&Object>,
        index: usize,
        held: &[usize],
    ) -> bool {
        let left = |pages: &Vec<usize>| pages.iter().any(|page| !held.contains(page));
        match stated {
            Some(stated) => objects_of(document, stated)
                .iter()
                .any(|id| self.pages.get(id).is_some_and(left)),
            None => self.inherit.contains(&index) && left(&self.inherit),
        }
    }
}

/// A page dictionary's own `/Resources`, or `None` where the page inherits them.
pub(crate) fn stated(document: &Document, page: ObjectId) -> Option<Object> {
    // An entry that is null is an absent one (§7.3.7).
    document
        .stated_key_of(page, "Resources")
        .filter(|value| *value != Object::Null)
}

/// The objects one `/Resources` value is written in: its own, and each category's.
fn objects_of(document: &Document, stated: &Object) -> Vec<ObjectId> {
    let place = |value: &Object| value.as_reference().map(|id| document.place_of(id).0);
    let mut objects: Vec<ObjectId> = place(stated).into_iter().collect();
    if let Some(resources) = document.resolve(stated).as_dict() {
        objects.extend(
            resources
                .iter()
                .filter(|(category, _)| PRUNED.contains(&category.as_bytes()))
                .filter_map(|(_, entries)| place(entries)),
        );
    }
    objects
}

/// The resources the page `index` is to be written with, or `None` where it keeps the ones it has.
///
/// `stated` is the page dictionary's own `/Resources`, where it states one.
pub(crate) fn used(
    document: &Document,
    pages: &Pages<'_>,
    shared: &Shared,
    stated: Option<&Object>,
    index: usize,
    held: &[usize],
) -> Option<Dictionary> {
    if !shared.beyond(document, stated, index, held) {
        return None;
    }
    let page = pages.get(index)?;
    let (content, issues) = page.content_with_report(document);
    if !issues.is_empty() {
        return None;
    }
    let names = names_stated(&content)?;
    naming(document, &page, &names)
}

/// The page's resources less the entries none of `names` is the key of, or `None` where all are
/// named or something the page draws could look up one that is not.
pub(crate) fn naming(
    document: &Document,
    page: &Page,
    names: &BTreeSet<Vec<u8>>,
) -> Option<Dictionary> {
    let mut out = Dictionary::new();
    let mut left_out = false;
    for (category, entries) in page.resources.iter() {
        let resolved = document.resolve(entries);
        let Some(all) = resolved
            .as_dict()
            .filter(|_| PRUNED.contains(&category.as_bytes()))
        else {
            out.insert(category.clone(), entries.clone());
            continue;
        };
        let mut kept = Dictionary::new();
        for (name, value) in all.iter() {
            if names.contains(name.as_bytes()) || name.as_bytes().starts_with(b"Default") {
                kept.insert(name.clone(), value.clone());
            } else {
                left_out = true;
            }
        }
        out.insert(category.clone(), Object::Dictionary(kept));
    }
    if !left_out {
        return None;
    }
    let mut search = Search {
        document,
        seen: BTreeSet::new(),
    };
    let borrows = search.borrows(&Object::Dictionary(out.clone()), 0)
        || page
            .dict
            .get("Annots")
            .is_some_and(|annotations| search.appearances_borrow(annotations));
    (!borrows).then_some(out)
}

/// The search for something that looks its names up in the page's resources.
struct Search<'a> {
    /// The document.
    document: &'a Document,
    /// The objects looked at.
    seen: BTreeSet<ObjectId>,
}

impl Search<'_> {
    /// Whether anything below `value` draws with resources that are not its own.
    fn borrows(&mut self, value: &Object, depth: usize) -> bool {
        if depth >= MAX_DEPTH || self.seen.len() >= MOST_VISITS {
            return true;
        }
        let next = depth.saturating_add(1);
        match value {
            Object::Reference(id) => {
                self.seen.insert(*id) && {
                    let value = self.document.get(*id);
                    self.borrows(&value, next)
                }
            }
            Object::Array(items) => items.iter().any(|item| self.borrows(item, next)),
            Object::Dictionary(dict) => {
                let draws = self.is(dict, "Subtype", b"Type3");
                (draws && !self.has_its_own(dict)) || self.entries_borrow(dict, next)
            }
            Object::Stream(stream) => {
                let draws = self.is(&stream.dict, "Subtype", b"Form")
                    || self.document.integer_key(&stream.dict, "PatternType") == Some(1);
                (draws && !self.has_its_own(&stream.dict))
                    || self.entries_borrow(&stream.dict, next)
            }
            _ => false,
        }
    }

    /// The same of a dictionary's entries.
    fn entries_borrow(&mut self, dict: &Dictionary, depth: usize) -> bool {
        dict.iter().any(|(key, value)| {
            // Up the page tree or the structure tree, which no drawing follows.
            !matches!(key.as_bytes(), b"Parent" | b"P" | b"Pg" | b"PieceInfo")
                && self.borrows(value, depth)
        })
    }

    /// Whether any of a page's annotations has an appearance stream that borrows.
    fn appearances_borrow(&mut self, annotations: &Object) -> bool {
        let annotations = self.document.resolve(annotations);
        annotations
            .as_array()
            .unwrap_or_default()
            .iter()
            .any(|annotation| {
                let annotation = self.document.resolve(annotation);
                let Some(annotation) = annotation.as_dict() else {
                    return false;
                };
                let appearances = self.document.get_key(annotation, "AP");
                let Some(appearances) = appearances.as_dict() else {
                    return false;
                };
                appearances.iter().any(|(_, appearance)| {
                    let streams = match self.document.resolve(appearance) {
                        Object::Dictionary(states) => {
                            states.iter().map(|(_, state)| state.clone()).collect()
                        }
                        _ => vec![appearance.clone()],
                    };
                    // An appearance stream is a form whether or not it says so (§12.5.5).
                    streams.iter().any(|stream| {
                        let resolved = self.document.resolve(stream);
                        matches!(&resolved, Object::Stream(held) if !self.has_its_own(&held.dict))
                            || self.borrows(stream, 0)
                    })
                })
            })
    }

    /// Whether an entry is this name.
    fn is(&self, dict: &Dictionary, key: &str, name: &[u8]) -> bool {
        self.document
            .get_key(dict, key)
            .as_name()
            .map(Name::as_bytes)
            == Some(name)
    }

    /// Whether a drawing states resources of its own.
    fn has_its_own(&self, dict: &Dictionary) -> bool {
        self.document.get_key(dict, "Resources").as_dict().is_some()
    }
}
