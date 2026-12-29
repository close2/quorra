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
pub(crate) fn ends_with_a_marker(document: &Document) -> bool {
    let bytes = document.bytes();
    let tail = bytes.read(bytes.len().saturating_sub(TAIL)..bytes.len());
    tail.windows(5).any(|window| window == b"%%EOF")
}

/// Whether an object stands after the last of §7.5.5's markers, among the file's last bytes: what
/// §7.5.6 appends ends in a marker of its own, so it was cut before that.
pub(crate) fn goes_on_after_its_end(document: &Document) -> bool {
    let bytes = document.bytes();
    let tail = bytes.read(bytes.len().saturating_sub(TAIL)..bytes.len());
    tail.windows(5)
        .rposition(|window| window == b"%%EOF")
        .and_then(|at| tail.get(at..))
        .is_some_and(|after| after.windows(4).any(|window| window == b" obj"))
}

/// What the pages name that is incomplete or not in the file, a sentence each.
///
/// §7.3.10 has a reference to an undefined object read as null, which a conforming file may
/// state on purpose; in a file whose table had to be rebuilt it is what a cut leaves behind.
fn losses(document: &Document) -> Vec<String> {
    let broken = Broken {
        incomplete: without_an_end(document),
        unreadable: BTreeSet::new(),
        doubtful: BTreeSet::new(),
        gone: Gone::WhateverIsNamed,
    };
    let pages = Pages::new(document);
    let sheets = (0..pages.len()).filter_map(|index| {
        let page = pages.get(index)?;
        let resources = Dictionary::clone(&page.resources);
        Some((index.saturating_add(1), page.id, page.dict, resources))
    });
    let (losses, stopped) = lost_from(document, sheets, &broken);
    let mut out: Vec<String> = losses.iter().map(Loss::sentence).collect();
    if stopped {
        out.push(format!(
            "what is missing was looked for in the first {MOST_VISITS} objects the pages name, \
             and there are more"
        ));
    }
    out
}

/// The streams whose data ran on to the next thing in the file, or to its end, without §7.3.8.1's
/// `endstream`, by object number.
pub(crate) fn without_an_end(document: &Document) -> BTreeSet<u32> {
    // The one object a cut goes through is a stream whose data runs to the end of the file, so it
    // is the one that starts last; read here, because the verb may have had no use for it.
    let headers = Headers::of(document);
    if let Some((_, last)) = headers.0.last() {
        let _ = document.get(document.defined_id(*last));
    }
    document
        .repairs()
        .iter()
        .filter(|made| made.class.name == repair::ENDSTREAM_MISSING.name)
        .filter_map(|made| match made.at {
            Site::Offset(offset) => headers.before(offset),
            Site::Object(id) | Site::Within(id, _) | Site::Content(Some(id)) => Some(id.number),
            Site::WholeFile | Site::Content(None) => None,
        })
        .collect()
}

/// What is known to be wrong with a file's objects before its pages are walked.
pub(crate) struct Broken {
    /// The streams that hold less than their producer wrote, by object number.
    pub(crate) incomplete: BTreeSet<u32>,
    /// The streams nothing can be read out of, by object number.
    pub(crate) unreadable: BTreeSet<u32>,
    /// The streams whose data fails its own check, by object number.
    pub(crate) doubtful: BTreeSet<u32>,
    /// Which objects that read as null are lost ones.
    pub(crate) gone: Gone,
}

/// Which references that lead to nothing lead to something lost.
pub(crate) enum Gone {
    /// Every one: the file's table was rebuilt, so nobody can say what it named.
    WhateverIsNamed,
    /// These, by object number: the table places them and they cannot be read.
    These(BTreeSet<u32>),
}

/// One kind of thing pages name, and what is wrong with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loss {
    /// What a person calls it: a font, a picture.
    pub kind: &'static str,
    /// What is wrong: *incomplete*, *damaged past reading*, *perhaps altered*, or *not in the
    /// file*.
    pub how: &'static str,
    /// Which objects.
    pub objects: BTreeSet<u32>,
    /// The pages that name them, counted from 1; none where no page does.
    pub pages: BTreeSet<usize>,
}

/// [`Loss::how`] of a stream that holds less than its producer wrote.
pub(crate) const INCOMPLETE: &str = "incomplete";

/// [`Loss::how`] of a stream nothing can be read out of.
pub(crate) const UNREADABLE: &str = "damaged past reading";

/// [`Loss::how`] of a stream that is there to its end and fails its own check.
pub(crate) const DOUBTFUL: &str = "perhaps altered";

/// [`Loss::how`] of an object that is not there to read.
pub(crate) const NOT_IN_THE_FILE: &str = "not in the file";

/// [`Loss::kind`] of what a page is painted with.
pub(crate) const CONTENT: &str = "part of a page's content";

impl Loss {
    /// The loss without the pages it is on: *2 fonts are incomplete*.
    #[must_use]
    pub fn what(&self) -> String {
        let count = self.objects.len();
        let (kind, how) = (self.kind, self.how);
        match (kind, count) {
            (_, 1) => format!("1 {kind} is {how}"),
            (CONTENT, _) => format!("{count} parts of pages' content are {how}"),
            _ => format!("{count} {kind}s are {how}"),
        }
    }

    /// The loss, and the pages it is on.
    fn sentence(&self) -> String {
        format!(
            "{} (page{} {})",
            self.what(),
            if self.pages.len() == 1 { "" } else { "s" },
            listed(self.pages.iter().map(usize::to_string).collect(), 0)
        )
    }
}

/// What the pages name that is `broken`, and whether the walk stopped before their end.
///
/// A page is its number, its object, its dictionary and the resources in force on it, which
/// §7.7.3.4 lets an ancestor state.
pub(crate) fn lost_from(
    document: &Document,
    pages: impl Iterator<Item = (usize, Option<ObjectId>, Dictionary, Dictionary)>,
    broken: &Broken,
) -> (Vec<Loss>, bool) {
    let mut walk = Walk {
        document,
        broken,
        visits: 0,
        seen: BTreeSet::new(),
        found: BTreeMap::new(),
    };
    for (at, id, dict, resources) in pages {
        walk.seen.clear();
        walk.seen.extend(id);
        walk.value(&Object::Dictionary(dict), at, "", 0);
        walk.value(&Object::Dictionary(resources), at, "Resources", 0);
    }
    let stopped = walk.visits >= MOST_VISITS;
    let losses = walk
        .found
        .into_iter()
        .map(|((kind, how), (objects, pages))| Loss {
            kind,
            how,
            objects,
            pages,
        })
        .collect();
    (losses, stopped)
}

/// The objects something is wrong with, by number, and the pages that name them.
type Found = (BTreeSet<u32>, BTreeSet<usize>);

/// The walk over what each page reaches.
struct Walk<'a> {
    /// The source.
    document: &'a Document,
    /// What is wrong with its objects.
    broken: &'a Broken,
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
        let is_gone = value.is_null()
            && match &self.broken.gone {
                Gone::WhateverIsNamed => true,
                Gone::These(lost) => lost.contains(&id.number),
            };
        let how = if is_gone {
            NOT_IN_THE_FILE
        } else if self.broken.unreadable.contains(&id.number) {
            UNREADABLE
        } else if self.broken.incomplete.contains(&id.number) {
            INCOMPLETE
        } else if self.broken.doubtful.contains(&id.number) {
            DOUBTFUL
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
            "Contents" => CONTENT,
            "Annots" => "annotation",
            _ => "object",
        };
        let (objects, pages) = self.found.entry((kind, how)).or_default();
        objects.insert(id.number);
        pages.insert(page);
    }
}
