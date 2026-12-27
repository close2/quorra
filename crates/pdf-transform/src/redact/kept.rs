//! What of the marked content the written file still holds, and the words that say so
//! (ISO 32000-2 §12.5.6.23, ADR 10538).
//!
//! §12.5.6.23 asks a processor to "remove all traces of the specified content". An object that a
//! region cut and that something else uses is not cut there: another placement, page, annotation or
//! pattern keeps the producer's object ([`super::placements`], [`super::undrawn`]), and so the
//! written file holds what was marked.
//!
//! **Such an object is named, always.** Whether a person sees it at its other place is not asked,
//! because nothing here can be certain of the answer: the ways of hiding a mark have no end.
//! Silence needs one thing, that what was marked is nowhere in the file, and that is read from what
//! was written and not from what is drawn:
//!
//! - an object of the producer's that the output carries unchanged is named ([`asked`] says which
//!   are looked for, the writer which of them it carried);
//! - an object that every edit replaced is named where two of its versions differ, since each
//!   then holds what the other lost ([`Versions`]);
//! - a tiling pattern's cell (§8.7.3.1) and a Type 3 glyph's description (§9.6.4) are never
//!   rewritten, so they are named wherever a region took marks they draw;
//! - a clipping path stays whole (ADR 1248), and is named where a region crosses it and it is more
//!   than a rectangle: what was painted through it had its shape.
//!
//! **One line is said of an object, however many pages cut it**, and objects of which the same is
//! true share one ([`said`]). A line states what stays, where it is used, and what a person can do.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::Hash;

use pdf_model::Page;
use pdf_syntax::Document;
use pdf_syntax::lexer::{Lexer, Token};
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::located::{Built, Key};
use super::{AppliedPage, Codes, Edits, Walk, undrawn};

/// The most objects one line names; the rest are counted.
const MAX_NAMED: usize = 8;

/// The most runs of page numbers one line lists; the pages after them are counted.
const MAX_RUNS: usize = 6;

/// The most lines of one kind; what is left of that kind shares the last.
const MAX_LINES: usize = 6;

/// The most objects read for what one appearance or one shading holds. Past it the rest are not
/// asked about, which only a file built for it reaches.
const MAX_READ: usize = 1 << 14;

/// What one page's removal leaves in streams that no removal rewrites.
#[derive(Default)]
pub(super) struct Left {
    /// Each tiling pattern whose cell stays as it was though its marks meet a region.
    cells: BTreeSet<ObjectId>,
    /// Each Type 3 font, by its object where it is one, with the codes the removal took of it that
    /// have a description.
    glyphs: BTreeMap<Option<ObjectId>, BTreeSet<u8>>,
    /// Whether a clipping path that is no plain rectangle crosses a region.
    has_clip: bool,
}

impl Left {
    /// Notes that a clipping path stays whole though a region crosses it.
    pub(super) const fn clip_kept(&mut self) {
        self.has_clip = true;
    }

    /// Whether descriptions of the font `id` are named as staying.
    pub(super) fn holds_glyphs_of(&self, id: ObjectId) -> bool {
        self.glyphs.contains_key(&Some(id))
    }
}

/// One stream of a page's `/Contents`, with the edits that fell in it, by their places in it.
pub(super) struct Part {
    id: ObjectId,
    edits: Edits,
    /// Whether anything but this page names the stream, or the array that holds it.
    is_shared: bool,
}

impl Walk<'_> {
    /// Notes that the cell of the pattern `entry` stays though its marks meet a region, because
    /// tiles clear of every region show them (ADR 9964).
    pub(super) fn cell_kept(&mut self, entry: &Object) {
        self.left.cells.extend(entry.as_reference());
    }

    /// Notes that the region took a code, whose description stays where the font is a Type 3 one.
    pub(super) fn glyph_taken(&mut self, codes: &Codes, code: &[u8]) {
        let (Codes::Type3(marks), Some(byte)) = (codes, code.first()) else {
            return;
        };
        let known = self.left.glyphs.get(&self.font);
        if known.is_none_or(|known| !known.contains(byte))
            && marks.font.glyph(self.document, u32::from(*byte)).is_some()
        {
            self.left.glyphs.entry(self.font).or_default().insert(*byte);
        }
    }
}

/// The streams `page`'s `/Contents` names, and whether something else names the array holding them.
pub(super) fn content_streams(
    document: &Document,
    page: &Dictionary,
    counts: &HashMap<u32, usize>,
) -> (Vec<Object>, bool) {
    let Some(contents) = page.get("Contents") else {
        return (Vec::new(), false);
    };
    match document.resolve(contents) {
        Object::Array(parts) => (parts.to_vec(), is_shared(contents, counts)),
        _ => (vec![contents.clone()], false),
    }
}

/// Whether a value is a reference to an object the document refers to more than once.
fn is_shared(value: &Object, counts: &HashMap<u32, usize>) -> bool {
    value
        .as_reference()
        .is_some_and(|id| counts.get(&id.number).is_some_and(|count| *count > 1))
}

/// Which of `edits`, places in the `length` bytes of the page's whole content, fell in each stream
/// of its `/Contents`.
///
/// Table 31 joins the streams with white space, one byte here. Where their lengths do not come to
/// `length`, a stream having been read in part, each counts as holding every edit.
pub(super) fn parts(
    document: &Document,
    page: &Page,
    (length, edits): (usize, &Edits),
    counts: &HashMap<u32, usize>,
) -> Vec<Part> {
    let (streams, of_shared) = content_streams(document, &page.dict, counts);
    let mut at = 0usize;
    let mut placed = Vec::with_capacity(streams.len());
    for stream in &streams {
        let object = document.resolve(stream);
        let data = object
            .as_stream()
            .and_then(|stream| document.decoded_stream_data(stream));
        let end = at.saturating_add(data.map_or(0, |data| data.len().saturating_add(1)));
        placed.push((stream, at, end));
        at = end;
    }
    let is_whole = at == length || at == length.saturating_add(1);
    placed
        .into_iter()
        .filter_map(|(stream, from, to)| {
            let within = |edit: &&(usize, usize, Vec<u8>)| edit.0 < to && edit.1 > from;
            let edits = edits
                .iter()
                .filter(|edit| !is_whole || within(edit))
                .map(|(start, end, bytes)| {
                    let place = |at: usize| {
                        if is_whole {
                            at.saturating_sub(from)
                        } else {
                            at
                        }
                    };
                    (place(*start), place(*end), bytes.clone())
                })
                .collect();
            Some(Part {
                id: document.place_of(stream.as_reference()?).0,
                edits,
                is_shared: of_shared || is_shared(stream, counts),
            })
        })
        .collect()
}

/// The objects reached from `from` that something outside it may reach too: each referred to more
/// than once, and each reached through one that is.
fn shared_within(
    document: &Document,
    from: &Object,
    counts: &HashMap<u32, usize>,
) -> BTreeSet<ObjectId> {
    let mut read: HashMap<ObjectId, bool> = HashMap::new();
    let mut waiting = vec![(from.clone(), false)];
    while let Some((value, shared)) = waiting.pop() {
        if read.len() >= MAX_READ {
            break;
        }
        let entries = |dict: &Dictionary| -> Vec<Object> {
            let entries = dict.iter().filter(|(key, _)| key.as_bytes() != b"Parent");
            entries.map(|(_, entry)| entry.clone()).collect()
        };
        let (held, shared) = match &value {
            Object::Reference(id) => {
                let shared = shared || is_shared(&value, counts);
                if read.get(id).is_some_and(|known| *known || !shared) {
                    continue;
                }
                read.insert(*id, shared);
                (vec![document.get(*id)], shared)
            }
            Object::Array(items) => (items.to_vec(), shared),
            Object::Dictionary(dict) => (entries(dict), shared),
            Object::Stream(stream) => (entries(&stream.dict), shared),
            _ => continue,
        };
        waiting.extend(held.into_iter().map(|held| (held, shared)));
    }
    let shared = read.into_iter().filter(|(_, shared)| *shared);
    shared.map(|(id, _)| id).collect()
}

/// Every object a page's cut replacement of a shading or pattern still names.
fn carried_by(built: &Built, out: &mut Vec<Object>) {
    match built {
        Built::Source(value) => out.push(value.clone()),
        Built::Dict(entries) | Built::Stream(entries, _) => {
            for (_, entry) in entries {
                carried_by(entry, out);
            }
        }
        Built::Array(items) => {
            for item in items {
                carried_by(item, out);
            }
        }
        Built::New(held) => carried_by(held, out),
    }
}

/// The objects of the shading or pattern `key` that its replacement `built` does not carry, and
/// that something else may name: a function's samples or a mesh, which hold what the cut took.
fn replaced_data(
    document: &Document,
    page: &AppliedPage,
    (key, built): (&Key, &Built),
    counts: &HashMap<u32, usize>,
) -> BTreeSet<ObjectId> {
    let Some(entry) = undrawn::entry(document, page, key.entry()) else {
        return BTreeSet::new();
    };
    let mut held = shared_within(document, &entry, counts);
    if held.is_empty() {
        return held;
    }
    let mut carried = Vec::new();
    carried_by(built, &mut carried);
    let mut waiting = carried;
    let mut read = HashSet::new();
    while let Some(value) = waiting.pop() {
        let mut named = Vec::new();
        super::references_in(&value, &mut named, 0);
        for id in named {
            if read.len() < MAX_READ && read.insert(id) {
                waiting.push(document.get(id));
            }
        }
    }
    held.retain(|id| !read.contains(id) && Key::Object(*id) != *key.entry());
    held
}

/// The producer's objects that hold something `page`'s removal took, each with what it is.
///
/// Those that nothing but the page names are left out where they are many to look for: a page's
/// content, an appearance and a shading's data are asked about only where something else may name
/// them.
fn marked(
    document: &Document,
    page: &AppliedPage,
    counts: &HashMap<u32, usize>,
) -> Vec<(ObjectId, &'static str)> {
    let mut out = Vec::new();
    for part in &page.parts {
        if part.is_shared && !part.edits.is_empty() {
            out.push((part.id, "page content object"));
        }
    }
    for image in &page.images {
        if !image.is_touched {
            continue;
        }
        out.push((image.id, "image object"));
        // Table 87's `/Alternates` show the same picture.
        let object = document.get(image.id);
        let alternates = object
            .as_stream()
            .map(|stream| document.get_key(&stream.dict, "Alternates"));
        for alternate in alternates.iter().filter_map(Object::as_array).flatten() {
            let alternate = document.resolve(alternate);
            let image = alternate.as_dict().and_then(|dict| dict.get("Image"));
            out.extend(
                image
                    .and_then(Object::as_reference)
                    .map(|id| (id, "image object")),
            );
        }
    }
    out.extend(page.forms.iter().map(|form| (form.id, "form object")));
    for (key, built) in &page.names.located {
        if matches!(built, Built::Source(_)) {
            continue;
        }
        if let Key::Object(id) = key.entry() {
            out.push((*id, "shading or pattern object"));
        }
        let data = replaced_data(document, page, (key, built), counts);
        out.extend(data.into_iter().map(|id| (id, "shading data object")));
    }
    for appearance in taken_appearances(document, page) {
        for id in shared_within(document, &appearance, counts) {
            let object = document.get(id);
            let Some(stream) = object.as_stream() else {
                continue;
            };
            let subtype = document.get_key(&stream.dict, "Subtype");
            match subtype.as_name().map(Name::as_bytes) {
                Some(b"Form") => out.push((id, "form object")),
                Some(b"Image") => out.push((id, "image object")),
                _ => {}
            }
        }
    }
    out
}

/// The `/AP` of each annotation the region took with the content under it (§12.5.5).
fn taken_appearances(document: &Document, page: &AppliedPage) -> Vec<Object> {
    let object = document.get(page.page_id);
    let direct = object
        .as_dict()
        .map(|dict| document.get_key(dict, "Annots"));
    let direct = direct
        .iter()
        .filter_map(Object::as_array)
        .flatten()
        .enumerate()
        .filter(|(at, _)| page.removed.direct.contains(at))
        .map(|(_, annotation)| document.resolve(annotation));
    let taken = page.removed.annotations.iter().map(|id| document.get(*id));
    taken
        .chain(direct)
        .filter_map(|annotation| {
            let annotation = annotation.as_dict()?;
            let subtype = document.get_key(annotation, "Subtype");
            // A `/Redact` annotation's own look is no content anybody marked.
            let is_redact = subtype.as_name().map(Name::as_bytes) == Some(&b"Redact"[..]);
            annotation.get("AP").filter(|_| !is_redact).cloned()
        })
        .collect()
}

/// The objects whose uses the report may state ([`undrawn::adopt`]): those a page cut in a copy of
/// its own, and what no removal rewrites. One the page owns is replaced and used nowhere else.
pub(super) fn asked(
    document: &Document,
    page: &AppliedPage,
    counts: &HashMap<u32, usize>,
) -> Vec<ObjectId> {
    let owned: HashSet<ObjectId> = in_place(std::slice::from_ref(page)).collect();
    let marked = marked(document, page, counts).into_iter();
    marked
        .map(|(id, _)| id)
        .filter(|id| !owned.contains(id))
        .chain(page.names.left.cells.iter().copied())
        .chain(page.names.left.glyphs.keys().flatten().copied())
        .collect()
}

/// The objects whose place an edit of `applied` takes, so that the output holds no producer's.
pub(super) fn in_place(applied: &[AppliedPage]) -> impl Iterator<Item = ObjectId> + '_ {
    applied.iter().flat_map(|page| {
        let images = page.images.iter().filter(|image| !image.private);
        let forms = page.forms.iter().filter(|form| !form.private);
        images
            .map(|image| image.id)
            .chain(forms.map(|form| form.id))
            .chain(page.located_in_place.iter().copied())
            .chain(page.stripped_fonts.iter().copied())
    })
}

/// The objects that a page's own copies stand in for wherever the page draws them, so that it is no
/// user of the producer's.
pub(super) fn stood_in_for(
    document: &Document,
    page: &AppliedPage,
    counts: &HashMap<u32, usize>,
) -> HashSet<ObjectId> {
    let names = &page.names;
    let images = page.images.iter().map(|image| image.id);
    let forms = page.forms.iter().map(|form| form.id);
    let mut out: HashSet<ObjectId> = images
        .filter(|id| !names.missed_images.contains(id))
        .chain(forms.filter(|id| !names.missed_forms.contains(id)))
        .collect();
    for (key, built) in &names.located {
        if !names.still_shown.contains(key.entry()) && !matches!(built, Built::Source(_)) {
            out.extend(replaced_data(document, page, (key, built), counts));
        }
    }
    out
}

/// The ways the applied pages write each object they cut, by page.
#[derive(Default)]
struct Versions<'a> {
    images: Written<ObjectId, (&'a [u8], Option<&'a [u8]>)>,
    forms: Written<ObjectId, Marks<'a>>,
    parts: Written<ObjectId, Vec<(usize, usize, Marks<'a>)>>,
    located: Written<(Option<usize>, &'a Key), &'a Built>,
}

/// A version of a content stream, or of a piece of one, equal to another that shows the same.
///
/// The number that restores a removed word's advance in a `TJ` array (§9.4.3) is rounded by where
/// the stream is placed, and holds nothing of the word, so numbers in arrays are not compared.
struct Marks<'a>(&'a [u8]);

impl Marks<'_> {
    /// The bytes without the numbers its arrays hold.
    fn compared(&self) -> Vec<u8> {
        let mut lexer = Lexer::at(self.0, 0);
        let mut depth = 0usize;
        let mut out = Vec::with_capacity(self.0.len());
        loop {
            lexer.skip_whitespace();
            let start = lexer.position();
            let Some(token) = lexer.next_token() else {
                break;
            };
            match token {
                Token::ArrayOpen => depth = depth.saturating_add(1),
                Token::ArrayClose => depth = depth.saturating_sub(1),
                Token::Integer(_) | Token::Real(_) if depth > 0 => continue,
                _ => {}
            }
            out.extend_from_slice(self.0.get(start..lexer.position()).unwrap_or_default());
            out.push(b' ');
        }
        out
    }
}

impl PartialEq for Marks<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0 || self.compared() == other.compared()
    }
}

/// Each object's versions, with the pages that write one.
type Written<K, V> = HashMap<K, (BTreeSet<usize>, Vec<V>)>;

/// Adds one version, unless it is one already known.
fn add<K: Eq + Hash, V: PartialEq>(to: &mut Written<K, V>, key: K, page: usize, version: V) {
    let (pages, versions) = to
        .entry(key)
        .or_insert_with(|| (BTreeSet::new(), Vec::new()));
    pages.insert(page);
    if !versions.contains(&version) {
        versions.push(version);
    }
}

impl<'a> Versions<'a> {
    fn of(applied: &'a [AppliedPage]) -> Self {
        let mut out = Self::default();
        for page in applied {
            for image in &page.images {
                let version = (image.encoded.as_slice(), image.opacity.as_deref());
                add(&mut out.images, image.id, page.number, version);
            }
            for form in &page.forms {
                add(&mut out.forms, form.id, page.number, Marks(&form.content));
            }
            for part in page.parts.iter().filter(|part| part.is_shared) {
                let edits = part.edits.iter();
                let edits = edits.map(|(from, to, bytes)| (*from, *to, Marks(bytes)));
                add(&mut out.parts, part.id, page.number, edits.collect());
            }
            for (key, built) in &page.names.located {
                let entry = key.entry();
                // A name is a page's own, and an object every page's.
                let of = match entry {
                    Key::Group(_) => continue,
                    Key::Object(_) => None,
                    _ => Some(page.number),
                };
                add(&mut out.located, (of, entry), page.number, built);
            }
        }
        out
    }

    /// Each object with versions that differ, named, with the pages that write them. Two versions
    /// differ only where one holds something the other lost.
    fn that_differ(self) -> Vec<(Option<ObjectId>, String, BTreeSet<usize>)> {
        fn several<K, V>(written: Written<K, V>) -> impl Iterator<Item = (K, BTreeSet<usize>)> {
            written
                .into_iter()
                .filter(|(_, (_, versions))| versions.len() > 1)
                .map(|(key, (pages, _))| (key, pages))
        }
        let named = |what: &str, id: ObjectId, pages| {
            (Some(id), format!("the {what} {}", id.number), pages)
        };
        let images = several(self.images).map(|(id, pages)| named("image object", id, pages));
        let forms = several(self.forms).map(|(id, pages)| named("form object", id, pages));
        let parts = several(self.parts).map(|(id, pages)| named("page content object", id, pages));
        let located = several(self.located).map(|((_, key), pages)| match key {
            Key::Object(id) => named("shading or pattern object", *id, pages),
            _ => (None, by_name(key), pages),
        });
        images.chain(forms).chain(parts).chain(located).collect()
    }
}

/// A shading or pattern written in a resource dictionary, by the name it has there.
fn by_name(key: &Key) -> String {
    match key {
        Key::Direct { name, .. } => {
            let name = String::from_utf8_lossy(name);
            format!("the shading or pattern named /{name}")
        }
        _ => "a shading or pattern".to_owned(),
    }
}

/// What one line says of its objects, in the order the lines stand in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stays {
    /// The producer's object is written as it was.
    Whole,
    /// The same, and a pattern or font no removal rewrites holds it.
    Held,
    /// Only copies are written, and each holds what another lost.
    InCopies,
    /// A tiling pattern's cell.
    Cell,
    /// Descriptions of a Type 3 font's glyphs.
    Glyphs,
    /// Clipping paths.
    Clip,
}

/// One thing that stays, or several of which the same is said.
struct Stay {
    how: Stays,
    named: Vec<String>,
    /// The pages whose removal took something of it.
    cut: BTreeSet<usize>,
    /// The pages that use it as the producer wrote it.
    used: BTreeSet<usize>,
    /// The glyphs of a font, each with the font's name here.
    glyphs: BTreeSet<(String, u8)>,
}

/// What stays, by how it does and its object, so that one object is one line whichever pages cut it.
struct Found<'u> {
    stays: BTreeMap<(Stays, u32, String), Stay>,
    /// The pages that use each object ([`undrawn::adopt`]).
    uses: &'u HashMap<ObjectId, BTreeSet<usize>>,
}

impl Found<'_> {
    /// Notes that what `page` marked of the object `id`, `named` so, stays.
    fn note(
        &mut self,
        how: Stays,
        (named, id): (String, Option<ObjectId>),
        page: usize,
    ) -> &mut Stay {
        let used = id.and_then(|id| self.uses.get(&id));
        let key = (how, id.map_or(u32::MAX, |id| id.number), named.clone());
        let stay = self.stays.entry(key).or_insert_with(|| Stay {
            how,
            named: vec![named],
            cut: BTreeSet::new(),
            used: used.cloned().unwrap_or_default(),
            glyphs: BTreeSet::new(),
        });
        stay.cut.insert(page);
        stay
    }

    /// Notes what no removal rewrites of what `page` marked: cells, glyph descriptions and clipping
    /// paths.
    fn note_unedited(&mut self, page: &AppliedPage, is_carried: &dyn Fn(ObjectId) -> bool) {
        let left = &page.names.left;
        for id in left.cells.iter().filter(|id| is_carried(**id)) {
            let named = format!("the tiling pattern object {}", id.number);
            self.note(Stays::Cell, (named, Some(*id)), page.number);
        }
        for (font, codes) in &left.glyphs {
            let named = match font {
                Some(id) if !is_carried(*id) => continue,
                Some(id) => format!("the Type 3 font object {}", id.number),
                None => format!("a Type 3 font in the resources of page {}", page.number),
            };
            let stay = self.note(Stays::Glyphs, (named.clone(), *font), page.number);
            stay.glyphs
                .extend(codes.iter().map(|code| (named.clone(), *code)));
        }
        if left.has_clip {
            self.note(Stays::Clip, (String::new(), None), page.number);
        }
    }
}

/// What the report says stays in the file of what was marked: the one page it is of, where it is of
/// one, and the sentence. `is_carried` answers whether the output holds a producer's object
/// unchanged, and `uses` the pages that use each ([`undrawn::adopt`]).
pub(super) fn said(
    document: &Document,
    applied: &[AppliedPage],
    counts: &HashMap<u32, usize>,
    (is_carried, uses): (
        &dyn Fn(ObjectId) -> bool,
        &HashMap<ObjectId, BTreeSet<usize>>,
    ),
) -> Vec<(Option<usize>, String)> {
    let mut found = Found {
        stays: BTreeMap::new(),
        uses,
    };
    // One object is one line, though it is one page's appearance and another's form.
    let mut kinds: HashMap<ObjectId, &'static str> = HashMap::new();
    let held: HashSet<ObjectId> = applied
        .iter()
        .flat_map(|page| page.names.drawn_unread.iter().copied())
        .collect();
    for page in applied {
        for (id, what) in marked(document, page, counts) {
            if is_carried(id) {
                let what = kinds.entry(id).or_insert(what);
                let how = if held.contains(&id) {
                    Stays::Held
                } else {
                    Stays::Whole
                };
                let named = format!("the {what} {}", id.number);
                found.note(how, (named, Some(id)), page.number);
            }
        }
        for key in undrawn::kept_directly(document, applied, page, counts) {
            // The name is the page's own, and so are its uses.
            let named = format!("{} of page {}", by_name(&key), page.number);
            let stay = found.note(Stays::Whole, (named, None), page.number);
            if page.names.still_shown.contains(&key) {
                stay.used.insert(page.number);
            }
        }
        found.note_unedited(page, is_carried);
    }
    let mut stays: Vec<Stay> = found.stays.into_values().collect();
    let mut copies = Versions::of(applied).that_differ();
    copies.retain(|(id, _, _)| id.is_none_or(|id| !is_carried(id)));
    copies.sort_by_cached_key(|(id, named, _)| (id.map(|id| id.number), named.clone()));
    stays.extend(copies.into_iter().map(|(_, named, cut)| Stay {
        how: Stays::InCopies,
        named: vec![named],
        cut,
        used: BTreeSet::new(),
        glyphs: BTreeSet::new(),
    }));
    joined(stays).iter().map(sentence).collect()
}

/// `stays` with those of which the same is true on one line, and no more than [`MAX_LINES`] of a
/// kind.
fn joined(stays: Vec<Stay>) -> Vec<Stay> {
    let mut out: Vec<Stay> = Vec::new();
    let mut lines: BTreeMap<Stays, usize> = BTreeMap::new();
    for stay in stays {
        let alike = |known: &&mut Stay| {
            known.how == stay.how && known.cut == stay.cut && known.used == stay.used
        };
        let known = out.iter_mut().find(alike);
        let count = lines.entry(stay.how).or_insert(0);
        let last = if known.is_none() && *count >= MAX_LINES {
            // What nothing is known to use says so, which a line of what is used cannot.
            let is_used = !stay.used.is_empty();
            out.iter_mut()
                .rfind(|known| known.how == stay.how && known.used.is_empty() != is_used)
        } else {
            known
        };
        if let Some(line) = last {
            line.named.extend(stay.named);
            line.cut.extend(stay.cut);
            line.used.extend(stay.used);
            line.glyphs.extend(stay.glyphs);
        } else {
            *count = count.saturating_add(1);
            out.push(stay);
        }
    }
    out.sort_by_key(|stay| stay.how);
    out
}

/// The line for one [`Stay`], with the page it is of where it is of one.
fn sentence(stay: &Stay) -> (Option<usize>, String) {
    let several = stay.named.len() > 1;
    let (is, it, they) = if several {
        ("are", "them", "they")
    } else {
        ("is", "it", "it")
    };
    let was = if several { "they were" } else { "it was" };
    let objects = listed(&stay.named, MAX_NAMED, "objects");
    let on = pages(&stay.cut);
    let uses = format!(
        "{} {}",
        pages(&stay.used),
        if stay.used.len() == 1 { "uses" } else { "use" }
    );
    let written = format!("{is} written as the producer wrote {it}");
    let detail = match stay.how {
        Stays::Whole | Stays::Held => {
            let (why, remedy) = if stay.used.is_empty() {
                (
                    format!("something else in the document names {it}"),
                    format!("This redaction could not take {it} out."),
                )
            } else {
                (
                    format!("{uses} {it} where {was} not marked"),
                    format!(
                        "To take {it} out, mark {it} there too, even where {they} cannot be seen."
                    ),
                )
            };
            let held = if stay.how == Stays::Held {
                format!(
                    " A pattern or a Type 3 font may hold {it} as well, and a redaction changes \
                     neither."
                )
            } else {
                String::new()
            };
            format!(
                "what was marked on {on} is still in this file: {objects} {written}, because \
                 {why}. {remedy}{held}"
            )
        }
        Stays::InCopies => format!(
            "part of what was marked on {on} is still in this file: {objects} {} cut differently \
             at the places that use {it}, so the copy for one place holds what was marked at \
             another. To take it out, mark the same part at every place, even where it cannot be \
             seen.",
            if several { "were" } else { "was" }
        ),
        Stays::Cell => format!(
            "what was marked on {on} is still in this file as the design of {objects}, which \
             {written}. A redaction takes the painted area away and does \
             not change a pattern's design, so marking more does not take it out."
        ),
        Stays::Glyphs => {
            let others: BTreeSet<usize> = stay.used.difference(&stay.cut).copied().collect();
            let shared = match others.len() {
                0 => String::new(),
                1 => format!(", and {} uses {it} too", pages(&others)),
                _ => format!(", and {} use {it} too", pages(&others)),
            };
            let (shapes, are, a_shape) = match stay.glyphs.len() {
                1 => ("the shape of 1 character".to_owned(), "is", "it"),
                count => (
                    format!("the shapes of {count} characters"),
                    "are",
                    "one of them",
                ),
            };
            format!(
                "{shapes} taken out on {on} {are} still in this file, in {objects}, which \
                 {written}{shared}. This matters where {a_shape} is a drawing, such as a \
                 signature. A redaction does not change a font, so marking more does not take it \
                 out."
            )
        }
        Stays::Clip => format!(
            "clipping paths that cross what was marked on {on} are still in this file, whole. A \
             clipping path paints nothing, but what was painted through it had its shape. This \
             matters where that is a drawing, such as a signature. A redaction does not change a \
             clipping path, so marking more does not take it out."
        ),
    };
    let page = stay.cut.first().filter(|_| stay.cut.len() == 1).copied();
    (page, format!("§12.5.6.23: {detail}"))
}

/// `items` in a sentence, the ones past `most` counted as so many `what`.
fn listed(items: &[String], most: usize, what: &str) -> String {
    let mut shown: Vec<String> = items.iter().take(most).cloned().collect();
    let more = items.len().saturating_sub(shown.len());
    if more > 0 {
        shown.push(format!("{more} more {what}"));
    }
    match shown.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, before)) => format!("{} and {last}", before.join(", ")),
        None => String::new(),
    }
}

/// Page numbers in a sentence, runs of them as `3 to 7`.
fn pages(numbers: &BTreeSet<usize>) -> String {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for number in numbers {
        match runs.last_mut() {
            Some((_, last)) if last.saturating_add(1) == *number => *last = *number,
            _ => runs.push((*number, *number)),
        }
    }
    let length = |(first, last): &(usize, usize)| last.saturating_sub(*first).saturating_add(1);
    let more: usize = runs.iter().skip(MAX_RUNS).map(length).sum();
    let mut shown: Vec<String> = runs
        .iter()
        .take(MAX_RUNS)
        .map(|run| match (run, length(run)) {
            ((first, _), 1) => first.to_string(),
            ((first, last), _) => format!("{first} to {last}"),
        })
        .collect();
    if more > 0 {
        shown.push(format!("{more} more"));
    }
    let noun = if numbers.len() == 1 { "page" } else { "pages" };
    format!("{noun} {}", listed(&shown, shown.len(), ""))
}
