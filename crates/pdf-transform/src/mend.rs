//! What had to be mended to read a source, said by every verb (ADR 11065).
//!
//! `pdf_syntax` reads a damaged file as far as it can and keeps a list of every repair
//! ([`Document::repairs`]). A viewer may leave that list to whoever asks. A verb writes a *new*
//! file, in which nothing is left of the damage but what is missing, so it says what was mended
//! and what is gone, each as a [`Warning`], and the run ends with [`crate::Exit::Warnings`].
//!
//! **Asked once, after the verb has run** ([`crate::apply`]), because objects are read when they
//! are asked for and a repair is known when it is made: a page the verb did not touch, in a file
//! whose structure is sound, is not judged.
//!
//! **One warning for each class of repair**, however many places it was made at, and only the
//! classes `pdf_syntax` declares: they are about the file. The font and page readers above it log
//! departures too, and the drawing verbs report those in the interpreter's own words.
//!
//! **A file cut short gets two more sentences**, because "a table was rebuilt" does not tell a
//! person what they lost: that the file seems to end early, and which pages name something that is
//! incomplete or not there. The second needs a walk over what each page reaches, which is made
//! only for a file whose table was rebuilt.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use pdf_model::Pages;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::{Document, Location, Repair, Site, repair};

use crate::Warning;

/// How many places or pages one sentence lists before it counts the rest.
const LISTED: usize = 5;

/// How many objects the walk for [`losses`] visits before it stops asking. A damaged file is
/// where a hostile one is likeliest, and one shared object is visited once for each page.
const MOST_VISITS: usize = 1_000_000;

/// How deep one object's direct values are followed.
const MAX_DEPTH: usize = 64;

/// §7.5.5's end-of-file marker is looked for in the file's last bytes, as `startxref` is.
const TAIL: usize = 1024;

/// What `document`, the plan's `source`, had to have mended, one warning a sentence.
pub fn warnings(document: &Document, source: usize) -> Vec<Warning> {
    let rebuilt = document.xref().recovered_by_scan();
    let gone = if rebuilt {
        losses(document)
    } else {
        Vec::new()
    };
    let mut said = Vec::new();
    if rebuilt && !ends_with_a_marker(document) {
        said.push(format!(
            "the file seems to be cut short after {} bytes: §7.5.5 has a PDF file end with %%EOF, \
             and this one does not",
            document.bytes().len()
        ));
    }
    said.extend(gone);
    let headers = Headers::of(document);
    // Read after the walk, which reads objects and so may add to the list.
    let mut classes: BTreeMap<&'static str, Vec<Repair>> = BTreeMap::new();
    for made in document.repairs() {
        let of_the_file = repair::CLASSES
            .iter()
            .any(|class| class.name == made.class.name);
        if of_the_file {
            classes.entry(made.class.name).or_default().push(made);
        }
    }
    // The table first: it is what the rest follows from.
    let table = classes.remove(repair::XREF_REBUILT.name);
    for made in table.into_iter().chain(classes.into_values()) {
        said.extend(sentence(document, &headers, &made));
    }
    said.into_iter()
        .map(|detail| Warning {
            source,
            page: None,
            detail,
        })
        .collect()
}

/// One class of repair and the places it was made at.
fn sentence(document: &Document, headers: &Headers, made: &[Repair]) -> Option<String> {
    let class = made.first()?.class;
    // In the file's order, so one object's places stand together.
    let mut places: Vec<String> = made
        .iter()
        .filter_map(|made| place(headers, made))
        .collect();
    places.dedup();
    let beyond = usize::try_from(document.repairs_beyond_the_log(class.name)).unwrap_or(usize::MAX);
    let mut out = format!(
        "the file had to be mended: {} ({})",
        class.read_instead, class.clause
    );
    if !places.is_empty() {
        out.push_str(": ");
        out.push_str(&listed(places, beyond));
    }
    Some(out)
}

/// Where one repair was made, or `None` for the file as a whole.
fn place(headers: &Headers, made: &Repair) -> Option<String> {
    let named = |number: u32| format!("object {number}");
    match made.at {
        Site::WholeFile | Site::Content(None) => None,
        // A table or a trailer lies behind the last object and in none.
        Site::Offset(offset) if made.class.clause.contains("§7.5.") => {
            Some(format!("at byte {offset}"))
        }
        Site::Offset(offset) => Some(
            headers
                .before(offset)
                .map_or_else(|| format!("at byte {offset}"), named),
        ),
        Site::Object(id) | Site::Within(id, _) | Site::Content(Some(id)) => Some(named(id.number)),
    }
}

/// `items`, the first [`LISTED`] of them and how many more there are.
fn listed(mut items: Vec<String>, beyond: usize) -> String {
    let more = items.len().saturating_sub(LISTED).saturating_add(beyond);
    items.truncate(LISTED);
    let mut out = items.join(", ");
    if more > 0 {
        let _ = write!(out, " and {more} more");
    }
    out
}

/// Where each object written in the file by itself starts, in the file's order.
struct Headers(Vec<(usize, u32)>);

impl Headers {
    /// The starts the document's table states.
    fn of(document: &Document) -> Self {
        let xref = document.xref();
        let mut starts: Vec<(usize, u32)> = xref
            .object_numbers()
            .filter_map(|number| match xref.location(number) {
                Some(Location::Offset(at)) => Some((at, number)),
                _ => None,
            })
            .collect();
        starts.sort_unstable();
        Self(starts)
    }

    /// The object whose bytes hold this offset: the one that starts last at or before it.
    fn before(&self, offset: usize) -> Option<u32> {
        let after = self.0.partition_point(|(at, _)| *at <= offset);
        self.0.get(after.checked_sub(1)?).map(|(_, number)| *number)
    }
}

/// Whether §7.5.5's marker is among the file's last bytes.
fn ends_with_a_marker(document: &Document) -> bool {
    let bytes = document.bytes();
    let tail = bytes.read(bytes.len().saturating_sub(TAIL)..bytes.len());
    tail.windows(5).any(|window| window == b"%%EOF")
}

/// What the pages name that is incomplete or not in the file.
///
/// §7.3.10 has a reference to an undefined object read as null, which a conforming file may
/// state on purpose; in a file whose table had to be rebuilt it is what a cut leaves behind.
fn losses(document: &Document) -> Vec<String> {
    // The one object a cut goes through is a stream whose data runs to the end of the file, so it
    // is the one that starts last; read here, because the verb may have had no use for it.
    let headers = Headers::of(document);
    if let Some((_, last)) = headers.0.last() {
        let _ = document.get(document.defined_id(*last));
    }
    let incomplete: BTreeSet<u32> = document
        .repairs()
        .iter()
        .filter(|made| made.class.name == repair::ENDSTREAM_MISSING.name)
        .filter_map(|made| match made.at {
            Site::Offset(offset) => headers.before(offset),
            Site::Object(id) | Site::Within(id, _) | Site::Content(Some(id)) => Some(id.number),
            Site::WholeFile | Site::Content(None) => None,
        })
        .collect();
    let pages = Pages::new(document);
    let mut walk = Walk {
        document,
        incomplete: &incomplete,
        visits: 0,
        seen: BTreeSet::new(),
        found: BTreeMap::new(),
    };
    for index in 0..pages.len() {
        let Some(page) = pages.get(index) else {
            continue;
        };
        walk.seen.clear();
        if let Some(id) = page.id {
            walk.seen.insert(id);
        }
        let at = index.saturating_add(1);
        walk.value(&Object::Dictionary(page.dict.clone()), at, "", 0);
        // §7.7.3.4: they may be an ancestor's.
        walk.value(
            &Object::Dictionary(page.resources.as_ref().clone()),
            at,
            "Resources",
            0,
        );
    }
    let stopped = walk.visits >= MOST_VISITS;
    let mut out: Vec<String> = walk
        .found
        .into_iter()
        .map(|((kind, how), (objects, pages))| {
            format!(
                "{} {} {how} (page{} {})",
                objects.len(),
                match (kind, objects.len()) {
                    (_, 1) => format!("{kind} is"),
                    ("part of a page's content", _) => "parts of pages' content are".to_owned(),
                    _ => format!("{kind}s are"),
                },
                if pages.len() == 1 { "" } else { "s" },
                listed(pages.iter().map(usize::to_string).collect(), 0)
            )
        })
        .collect();
    if stopped {
        out.push(format!(
            "what is missing was looked for in the first {MOST_VISITS} objects the pages name, \
             and there are more"
        ));
    }
    out
}

/// The objects something is wrong with, and the pages that name them.
type Found = (BTreeSet<ObjectId>, BTreeSet<usize>);

/// The walk over what each page reaches.
struct Walk<'a> {
    /// The source.
    document: &'a Document,
    /// The streams whose data the file ends in.
    incomplete: &'a BTreeSet<u32>,
    /// How many objects were read, over every page.
    visits: usize,
    /// The objects this page has reached already.
    seen: BTreeSet<ObjectId>,
    /// Each kind of thing and what is wrong with it: which objects, and on which pages.
    found: BTreeMap<(&'static str, &'static str), Found>,
}

impl Walk<'_> {
    /// Follows one value, which stands under the dictionary key `under`.
    fn value(&mut self, value: &Object, page: usize, under: &str, depth: usize) {
        if depth >= MAX_DEPTH {
            return;
        }
        let next = depth.saturating_add(1);
        match value {
            Object::Reference(id) => self.object(*id, page, under),
            Object::Array(items) => {
                for item in items.iter() {
                    self.value(item, page, under, next);
                }
            }
            Object::Dictionary(dict) => self.entries(dict, page, under, next),
            Object::Stream(stream) => self.entries(&stream.dict, page, under, next),
            _ => {}
        }
    }

    /// Follows a dictionary's entries. One of §7.8.3's resource dictionaries is keyed by names of
    /// the producer's own, so what it holds is told by the category's key.
    fn entries(&mut self, dict: &Dictionary, page: usize, under: &str, depth: usize) {
        let category = matches!(under, "Font" | "XObject") && dict.get("Type").is_none();
        for (key, value) in dict.iter() {
            let Ok(key) = std::str::from_utf8(key.as_bytes()) else {
                continue;
            };
            // Out of the page: to the tree it hangs in, and by an article's chain to other pages.
            if matches!(key, "Parent" | "P" | "B" | "StructParent" | "Dest") {
                continue;
            }
            self.value(value, page, if category { under } else { key }, depth);
        }
    }

    /// Follows one object, and says so where it is not whole.
    fn object(&mut self, id: ObjectId, page: usize, under: &str) {
        if self.visits >= MOST_VISITS || !self.seen.insert(id) {
            return;
        }
        self.visits = self.visits.saturating_add(1);
        let value = self.document.get(id);
        let how = if value.is_null() {
            "not in the file"
        } else if self.incomplete.contains(&id.number) {
            "incomplete"
        } else {
            let kind = value
                .as_dict()
                .and_then(|dict| dict.get("Type"))
                .and_then(Object::as_name);
            if !matches!(kind.map(Name::as_bytes), Some(b"Page" | b"Pages")) {
                self.value(&value, page, under, 0);
            }
            return;
        };
        let kind = match under {
            "Font" | "FontDescriptor" | "DescendantFonts" | "FontFile" | "FontFile2"
            | "FontFile3" => "font",
            "XObject" | "SMask" | "Mask" => "picture",
            "Contents" => "part of a page's content",
            "Annots" => "annotation",
            _ => "object",
        };
        let (objects, pages) = self.found.entry((kind, how)).or_default();
        objects.insert(id);
        pages.insert(page);
    }
}
