//! Every file a document carries, wherever it is carried — ISO 32000-2 §7.11.4 and §14.13 — in one
//! list, for a caller that was asked to go through the document (ADR 11625): `quorra-transform
//! attachments`, and a window whose list of attached files a person opened (ADR 11687).

use std::collections::HashSet;
use std::sync::Arc;

use pdf_syntax::{Document, Stream};

use super::linked::{self, Carrier};
use super::{Attachment, attachments, of_annotation};
use crate::Pages;

/// Most files listed from one document's pages and structure elements, beside the reader's own
/// bound on the tree's: a page a producer fills with a thousand attachment icons is one making a
/// reader work.
pub const MOST: usize = 4096;

/// What of the document carries a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Home {
    /// §7.7.4's tree, the catalog's `/AF` or a document part's.
    Document,
    /// §12.5.6.15's file attachment annotation, by its `/FS`.
    FileAttachment,
    /// The `/AF` of a page or of something on it.
    On(Carrier),
    /// The `/AF` of a structure element.
    StructureElement,
}

/// One embedded file, and where it was found.
#[derive(Debug)]
pub struct Found {
    /// The file.
    pub attachment: Attachment,
    /// What carries it.
    pub home: Home,
    /// The page of the home, counted from 1, where it has one.
    pub page: Option<usize>,
}

/// Every embedded file [`everywhere`] found, each once, and why there may be more.
#[derive(Debug, Default)]
struct Inventory {
    all: Vec<Found>,
    /// The streams of `all`. It holds every one of them, so each pointer stays the address of a
    /// live stream for as long as the set is asked about it.
    seen: HashSet<*const Stream>,
    outside_the_catalog: usize,
    cut: Option<Cut>,
}

/// Where [`everywhere`] stopped short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    /// The pages and elements carry more than [`MOST`] files; the first
    /// not listed is on this page, counted from 1, where it is on one.
    TooMany(Option<usize>),
    /// A part of the document was not looked through: content nested deeper than this program
    /// draws, or structure elements past the bound of the tree's walk.
    Unread(&'static str),
}

impl Cut {
    /// Why the list may not be whole, in words.
    #[must_use]
    pub fn said(self) -> String {
        match self {
            Self::TooMany(page) => {
                let from = page.map_or_else(
                    || "the structure tree's files".to_owned(),
                    |page| format!("the files from page {page} on"),
                );
                format!(
                    "the document's pages and structure elements carry more than {MOST} embedded \
                     files; the first {MOST} are the ones answered, and {from} beyond them are not"
                )
            }
            Self::Unread(why) => format!("there may be more embedded files: {why}"),
        }
    }
}

impl Inventory {
    /// Takes `attachment` in, unless its stream is listed already. `false` where it is one more
    /// than the bound, and nothing more is to be asked.
    ///
    /// The identities are kept in a set, so each candidate costs one lookup rather than a pass
    /// over every file found so far (review 2500-W17).
    fn take(&mut self, attachment: Attachment, home: Home, page: Option<usize>) -> bool {
        let stream = Arc::as_ptr(&attachment.stream);
        if self.seen.contains(&stream) {
            return true;
        }
        if home != Home::Document {
            if self.outside_the_catalog >= MOST {
                self.cut = Some(Cut::TooMany(page));
                return false;
            }
            self.outside_the_catalog = self.outside_the_catalog.saturating_add(1);
        }
        self.seen.insert(stream);
        self.all.push(Found {
            attachment,
            home,
            page,
        });
        true
    }
}

/// Every embedded file of a document, and where the search stopped if it did.
#[derive(Debug, Default)]
pub struct Everywhere {
    /// Each file once, under the home that comes first.
    pub files: Vec<Found>,
    /// Why there may be more.
    pub cut: Option<Cut>,
}

/// Every embedded file in every home, each stream once, with the page where the home has one: the
/// catalog's and the document parts', then page by page, then the structure tree's.
///
/// One payload filed in two homes is one file, and the home that comes first is the one kept: the
/// streams share an `Arc` because the document caches resolved objects by identity, the
/// argument [`attachments`] already rests on.
///
/// It enters every page and every structure element, so nothing on the launch path asks it.
#[must_use]
pub fn everywhere(document: &Document) -> Everywhere {
    // not a repair: every page is wanted, so there is always an answer.
    while_wanted(document, &|| true).unwrap_or_default()
}

/// [`everywhere`] for a caller that may stop wanting it: `wanted` is asked before each page and
/// before the structure tree, and `None` is the answer once it said no.
#[must_use]
pub fn while_wanted(document: &Document, wanted: &dyn Fn() -> bool) -> Option<Everywhere> {
    let mut inventory = Inventory::default();
    for attachment in attachments(document) {
        inventory.take(attachment, Home::Document, None);
    }
    gather(document, &mut inventory, wanted)?;
    Some(Everywhere {
        files: inventory.all,
        cut: inventory.cut,
    })
}

/// The files [`everywhere`] finds outside the catalog, or `None` where they were no longer wanted.
fn gather(document: &Document, inventory: &mut Inventory, wanted: &dyn Fn() -> bool) -> Option<()> {
    let pages = Pages::new(document);
    let mut carried = linked::PageFiles::of(document);
    for index in 0..pages.len() {
        if !wanted() {
            return None;
        }
        let Some(page) = pages.get(index) else {
            continue;
        };
        let number = Some(index.saturating_add(1));
        for annotation in crate::retrieval::annotations(document, &page) {
            let subtype = document.get_key(&annotation, "Subtype");
            if subtype.as_name().and_then(|name| name.as_str()) != Some("FileAttachment") {
                continue;
            }
            if let Some(attachment) = of_annotation(document, &annotation)
                && !inventory.take(attachment, Home::FileAttachment, number)
            {
                return Some(());
            }
        }
        for (attachment, carrier) in carried.on(&page) {
            if !inventory.take(attachment, Home::On(carrier), number) {
                return Some(());
            }
        }
    }
    if carried.truncated() {
        inventory.cut = Some(Cut::Unread(
            "forms nested deeper than this program draws were not searched",
        ));
    }
    if !wanted() {
        return None;
    }
    let structure = linked::of_the_structure(document);
    if structure.truncated {
        inventory.cut = Some(Cut::Unread(
            "the structure tree has more elements than this program reads",
        ));
    }
    // The page tree is walked for its indices only where an element names a page.
    let mut indices = None;
    for (attachment, page) in structure.files {
        let page = page.and_then(|page| {
            let indices = indices.get_or_insert_with(|| pages.indices());
            crate::page::index_in(document, indices, page)
        });
        let page = page.map(|index| index.saturating_add(1));
        if !inventory.take(attachment, Home::StructureElement, page) {
            return Some(());
        }
    }
    Some(())
}
