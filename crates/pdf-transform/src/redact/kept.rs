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
//! - an object of the producer's that the output carries unchanged is named ([`marked`] says which
//!   are looked for, by what they are and never by what names them, and the writer which of them it
//!   carried, ADR 10635);
//! - an object that every edit replaced is named where two of its versions differ, since each
//!   then holds what the other lost ([`Versions`]);
//! - a tiling pattern's cell (§8.7.3.1) and a Type 3 glyph's description (§9.6.4) are never
//!   rewritten, so they are named wherever a region took marks they draw;
//! - a clipping path stays whole (ADR 1248), and is named where a region crosses it and it is more
//!   than a rectangle: what was painted through it had its shape;
//! - a rectangle says where something was and not what, but many of them can be a drawing, so the
//!   clips and the places of plain pictures that gave what was marked its shape are counted, and named
//!   past [`MAX_RECTANGLES`], but for those that are a grid or a table (ADR 10636).
//!
//! **One line is said of an object, however many pages cut it**, and objects of which the same is
//! true share one ([`said`]). A line states what stays, where it is used, and what a person can do.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::Hash;

use pdf_model::Page;
use pdf_syntax::Document;
use pdf_syntax::lexer::{Lexer, Token};
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::certain::{shared, shows};
use super::located::{Built, Key};
use super::{AppliedPage, Codes, Edits, Walk, named, overlaps, undrawn};

/// The most objects one line names; the rest are counted.
const MAX_NAMED: usize = 8;

/// The most runs of page numbers one line lists; the pages after them are counted, up to the last.
const MAX_RUNS: usize = 6;

/// The most lines of one kind; what is left of that kind shares the last.
const MAX_LINES: usize = 6;

/// The most rectangles a page keeps of what was marked without a line of the report. The least
/// drawing that is made of rectangles and says something, a digit of seven bars, takes four of them
/// but for the 1 and the 7, which no reader tells from a frame or a rule.
const MAX_RECTANGLES: usize = 3;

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
    /// Each clipping rectangle that a mark a region met filled, so that the mark had its shape.
    clips: BTreeSet<[u32; 4]>,
    /// The part of the page each plain picture was shown in that lost samples: its place stays.
    places: BTreeSet<[u32; 4]>,
    /// Whether a picture lost samples a good way past the region.
    is_spilled: bool,
}

/// A box as the bits of its corners, so that one is known again.
fn corners_of(area: [f32; 4]) -> [u32; 4] {
    // The sum makes a negative zero the other.
    area.map(|corner| (corner + 0.0).to_bits())
}

/// Whether the boxes `places` are the tiles of one grid: they fill the box round them all, and those
/// not as wide or not as high as the largest stand at an edge of it.
///
/// A producer writes one picture as strips or tiles of one size, the last of them smaller, and such a
/// grid says nothing of what it showed. Bars drawn one picture each differ in width all over.
fn is_grid(places: &BTreeSet<[u32; 4]>) -> bool {
    let places: Vec<[f64; 4]> = places
        .iter()
        .map(|place| place.map(|corner| f64::from(f32::from_bits(corner))))
        .collect();
    let bound = |at: usize, of: fn(f64, f64) -> f64| {
        places
            .iter()
            .map(|place| place[at])
            .reduce(of)
            .unwrap_or(0.0)
    };
    let whole = [
        bound(0, f64::min),
        bound(1, f64::min),
        bound(2, f64::max),
        bound(3, f64::max),
    ];
    let width = |place: &[f64; 4]| place[2] - place[0];
    let height = |place: &[f64; 4]| place[3] - place[1];
    let widest = places.iter().map(width).fold(0.0, f64::max);
    let highest = places.iter().map(height).fold(0.0, f64::max);
    // A hundredth of a tile allows for what a producer rounds.
    let alike = |one: f64, other: f64, size: f64| (one - other).abs() <= size * 0.01;
    let at_an_edge = |place: &[f64; 4], low: usize, high: usize, size: f64| {
        alike(place[low], whole[low], size) || alike(place[high], whole[high], size)
    };
    let area: f64 = places
        .iter()
        .map(|place| width(place) * height(place))
        .sum();
    let filled = width(&whole) * height(&whole);
    alike(area, filled, filled)
        && places.iter().all(|place| {
            (alike(width(place), widest, widest) || at_an_edge(place, 0, 2, widest))
                && (alike(height(place), highest, highest) || at_an_edge(place, 1, 3, highest))
        })
}

/// Whether the boxes `places` are the cells of a table: every column meets every row in one.
///
/// Columns of any width and rows of any height make one, which says how the page is ruled. A drawing
/// leaves cells out, for that is what draws it.
fn is_table(places: &BTreeSet<[u32; 4]>) -> bool {
    let columns: HashSet<_> = places.iter().map(|place| (place[0], place[2])).collect();
    let rows: HashSet<_> = places.iter().map(|place| (place[1], place[3])).collect();
    columns.len() > 1 && rows.len() > 1 && columns.len().saturating_mul(rows.len()) == places.len()
}

/// Whether the boxes `places` say nothing of what was in them.
fn says_nothing(places: &BTreeSet<[u32; 4]>) -> bool {
    is_grid(places) || is_table(places)
}

impl Left {
    /// Notes that a picture lost samples a good way past the region ([`super::split`]).
    pub(super) const fn spilled(&mut self) {
        self.is_spilled = true;
    }

    /// Whether one did.
    pub(super) const fn is_spilled(&self) -> bool {
        self.is_spilled
    }

    /// Notes that a clipping path stays whole though a region crosses it.
    pub(super) const fn clip_kept(&mut self) {
        self.has_clip = true;
    }

    /// How many rectangles stay that what was marked had its shape from.
    fn rectangles(&self) -> usize {
        let places = if says_nothing(&self.places) {
            0
        } else {
            self.places.difference(&self.clips).count()
        };
        let clips = if says_nothing(&self.clips) {
            0
        } else {
            self.clips.len()
        };
        clips.saturating_add(places)
    }

    /// Whether descriptions of the font `id` are named as staying.
    pub(super) fn holds_glyphs_of(&self, id: ObjectId) -> bool {
        self.glyphs.contains_key(&Some(id))
    }
}

/// One stream of a page's `/Contents`, with the edits that fell in it, by their places in it.
pub(super) struct Part {
    pub(super) id: ObjectId,
    edits: Edits,
}

impl Walk<'_> {
    /// Notes the clip in force where a mark whose box is `mark` fills it, the clip a rectangle that
    /// meets a region: the region takes the mark, and its shape was the clip's.
    ///
    /// The box of glyphs is not asked about: it is no filled area, and a producer clips each run of
    /// text to a box about as large.
    pub(super) fn clip_filled(&mut self, mark: [f32; 4]) {
        let Some(clip) = self.graphics.certain_clip else {
            return;
        };
        if clip[0] < clip[2]
            && clip[1] < clip[3]
            && shows(mark, clip)
            && self.regions.iter().any(|region| overlaps(*region, clip))
        {
            self.left.clips.insert(corners_of(clip));
        }
    }

    /// Notes that the picture placed on `area` lost samples, and that its place stays, which says what
    /// was there only of a picture that `is_plain`: another's drawing was in its samples.
    pub(super) fn picture_cut(&mut self, area: [f32; 4], is_plain: bool) {
        if !is_plain {
            return;
        }
        let shown = self.graphics.certain_clip.map(|clip| shared(clip, area));
        let has_area = |area: &[f32; 4]| area[0] < area[2] && area[1] < area[3];
        let shown = shown.filter(has_area).unwrap_or(area);
        self.left.places.insert(corners_of(shown));
    }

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

/// The streams `page`'s `/Contents` names.
pub(super) fn content_streams(document: &Document, page: &Dictionary) -> Vec<Object> {
    let Some(contents) = page.get("Contents") else {
        return Vec::new();
    };
    match document.resolve(contents) {
        Object::Array(parts) => parts.to_vec(),
        _ => vec![contents.clone()],
    }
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
) -> Vec<Part> {
    let streams = content_streams(document, &page.dict);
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
            })
        })
        .collect()
}

/// What leads to an object, where that says what the object is.
#[derive(Clone, Copy)]
enum By {
    /// Nothing that does.
    Any,
    /// A shading's `/Function`, which says what colours the shading has where (§8.7.4.5).
    Function,
    /// The `/CharProcs` of a Type 3 font, with the font's object where it is one (§9.6.4).
    Glyphs(Option<ObjectId>),
}

/// The objects reached from `from`, each with what leads to it.
fn reached(document: &Document, from: &Object) -> BTreeMap<ObjectId, By> {
    let mut read: BTreeMap<ObjectId, By> = BTreeMap::new();
    // Each value with the object it is, and what leads to it.
    let mut waiting = vec![(from.clone(), None, By::Any)];
    while let Some((value, is, by)) = waiting.pop() {
        if read.len() >= MAX_READ {
            break;
        }
        let entries = |dict: &Dictionary| -> Vec<(Object, Option<ObjectId>, By)> {
            let shades = dict.get("ShadingType").is_some();
            let entries = dict.iter().filter(|(key, _)| key.as_bytes() != b"Parent");
            entries
                .map(|(key, entry)| {
                    let by = match (key.as_bytes(), by) {
                        (_, By::Function) => By::Function,
                        (b"Function", _) if shades => By::Function,
                        (b"CharProcs", _) => By::Glyphs(is),
                        // The table's own entries are descriptions, and theirs are not.
                        (_, By::Glyphs(font)) if value.as_stream().is_none() => By::Glyphs(font),
                        _ => By::Any,
                    };
                    (entry.clone(), None, by)
                })
                .collect()
        };
        match &value {
            Object::Reference(id) => {
                if read.contains_key(id) {
                    continue;
                }
                read.insert(*id, by);
                waiting.push((document.get(*id), Some(*id), by));
            }
            Object::Array(items) => {
                waiting.extend(items.iter().map(|item| (item.clone(), None, by)));
            }
            Object::Dictionary(dict) => waiting.extend(entries(dict)),
            Object::Stream(stream) => waiting.extend(entries(&stream.dict)),
            _ => {}
        }
    }
    read
}

/// The objects reached from `from`.
pub(super) fn reached_from(document: &Document, from: &Object) -> impl Iterator<Item = ObjectId> {
    reached(document, from).into_keys()
}

/// Whether the form `object` draws nothing and leads to nothing: its content is empty, or saves and
/// restores alone. Two check boxes may share such a one as the look of their off state.
fn is_blank(document: &Document, object: &Object) -> bool {
    object.as_stream().is_some_and(|stream| {
        !super::proxies::stands_in(document, &stream.dict)
            && document.decoded_stream_data(stream).is_some_and(|content| {
                let mut words = content
                    .split(u8::is_ascii_whitespace)
                    .filter(|word| !word.is_empty());
                words.all(|word| matches!(word, b"q" | b"Q"))
            })
    })
}

/// What an object that draws is, for what the report says of it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// One a removal cuts, by its name in a line.
    Cut(&'static str),
    /// A tiling pattern, whose cell no removal rewrites (§8.7.3.1).
    Cell,
    /// A Type 3 font, whose descriptions no removal rewrites (§9.6.4).
    Font,
    /// One such description, of the font that is the object given, if one is.
    Glyph(Option<ObjectId>),
}

/// The objects reached from `from`, drawn with it, that hold marks, by what each is.
///
/// A stream is known by the entries its kind requires where it does not say what it is, since a
/// reader may draw it all the same.
fn drawing(document: &Document, from: &Object) -> Vec<(ObjectId, Kind)> {
    let kind = |(id, by): (ObjectId, By)| {
        let object = document.get(id);
        let is_stream = object.as_stream().is_some();
        match by {
            By::Function => return Some((id, Kind::Cut("shading data object"))),
            By::Glyphs(font) if is_stream => return Some((id, Kind::Glyph(font))),
            _ => {}
        }
        let dict = object.as_dict()?;
        let states = |key: &str| dict.get(key).is_some();
        let subtype = document.get_key(dict, "Subtype");
        let kind = match subtype.as_name().map(Name::as_bytes) {
            Some(b"Form") if is_stream => Kind::Cut("form object"),
            Some(b"Image") if is_stream => Kind::Cut("image object"),
            Some(b"Type3") => Kind::Font,
            _ if document.integer_key(dict, "PatternType") == Some(1) => Kind::Cell,
            _ if states("PatternType") || states("ShadingType") => {
                Kind::Cut("shading or pattern object")
            }
            _ if is_stream && states("BBox") => Kind::Cut("form object"),
            _ if is_stream && states("Width") => Kind::Cut("image object"),
            _ => return None,
        };
        let is_form = matches!(kind, Kind::Cut("form object"));
        (!is_form || !is_blank(document, &object)).then_some((id, kind))
    };
    reached(document, from)
        .into_iter()
        .filter_map(kind)
        .collect()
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

/// The objects of the shading or pattern `key` that its replacement `built` does not carry: a
/// function's samples or a mesh, which hold what the cut took.
fn replaced_data(
    document: &Document,
    page: &AppliedPage,
    (key, built): (&Key, &Built),
) -> BTreeSet<ObjectId> {
    let Some(entry) = undrawn::entry(document, page, key.entry()) else {
        return BTreeSet::new();
    };
    let mut held: BTreeSet<ObjectId> = reached(document, &entry).into_keys().collect();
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

/// What the producer's `/Alternates` of the image `id` draw: the same picture (Table 87).
fn alternates(document: &Document, id: ObjectId) -> Vec<(ObjectId, Kind)> {
    let object = document.get(id);
    let alternates = object
        .as_stream()
        .and_then(|stream| stream.dict.get("Alternates"));
    alternates.map_or_else(Vec::new, |alternates| drawing(document, alternates))
}

/// The producer's objects that hold something `page`'s removal took, each with what it is.
///
/// How many things name each is not asked. The writer says which of them the output carries, and
/// one it does not carry is in it for nobody.
fn marked(document: &Document, page: &AppliedPage) -> Vec<(ObjectId, Kind)> {
    let mut out = Vec::new();
    for part in page.parts.iter().filter(|part| !part.edits.is_empty()) {
        out.push((part.id, Kind::Cut("page content object")));
    }
    for image in page.images.iter().filter(|image| image.is_touched) {
        out.push((image.id, Kind::Cut("image object")));
        out.extend(alternates(document, image.id));
    }
    let forms = page.forms.iter();
    out.extend(forms.map(|form| (form.id, Kind::Cut("form object"))));
    for (key, built) in &page.names.located {
        if matches!(built, Built::Source(_)) {
            continue;
        }
        if let Key::Object(id) = key.entry() {
            out.push((*id, Kind::Cut("shading or pattern object")));
        }
        let data = replaced_data(document, page, (key, built)).into_iter();
        out.extend(data.map(|id| (id, Kind::Cut("shading data object"))));
    }
    // Table 170's looks, and the icons Table 192 has a button draw.
    for (_, annotation) in named::taken(document, page) {
        let Some(annotation) = annotation.as_dict() else {
            continue;
        };
        for look in ["AP", "MK"].iter().filter_map(|key| annotation.get(key)) {
            out.extend(drawing(document, look));
        }
    }
    // §12.3.4's picture of the page as it was.
    if !out.is_empty() {
        let page = document.get(page.page_id);
        let thumbnail = page.as_dict().and_then(|page| page.get("Thumb"));
        let thumbnail = thumbnail.and_then(Object::as_reference);
        out.extend(thumbnail.map(|id| (id, Kind::Cut("thumbnail image object"))));
    }
    out
}

/// The objects whose uses the report may state ([`undrawn::adopt`]): those a page cut in a copy of
/// its own, and what no removal rewrites. One the page owns is replaced and used nowhere else.
pub(super) fn asked(document: &Document, page: &AppliedPage) -> Vec<ObjectId> {
    let owned: HashSet<ObjectId> = in_place(std::slice::from_ref(page)).collect();
    let marked = marked(document, page).into_iter();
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
pub(super) fn stood_in_for(document: &Document, page: &AppliedPage) -> HashSet<ObjectId> {
    let names = &page.names;
    let images = page.images.iter().map(|image| image.id);
    let images = images.filter(|id| !names.missed_images.contains(id));
    // The copy of an image names no alternate of the producer's.
    let images = images.flat_map(|id| {
        let alternates = alternates(document, id).into_iter();
        std::iter::once(id).chain(alternates.map(|(id, _)| id))
    });
    let forms = page.forms.iter().map(|form| form.id);
    let mut out: HashSet<ObjectId> = images
        .chain(forms.filter(|id| !names.missed_forms.contains(id)))
        .collect();
    for (key, built) in &names.located {
        if !names.still_shown.contains(key.entry()) && !matches!(built, Built::Source(_)) {
            out.extend(replaced_data(document, page, (key, built)));
        }
    }
    out
}

/// The ways the applied pages write each object they cut, by page.
#[derive(Default)]
struct Versions<'a> {
    images: Written<ObjectId, (&'a [u8], Option<&'a [u8]>)>,
    forms: Written<ObjectId, Vec<u8>>,
    parts: Written<ObjectId, Vec<(usize, usize, Vec<u8>)>>,
    located: Written<(Option<usize>, &'a Key), &'a Built>,
}

/// A version of a content stream, or of a piece of one, read once for what it is compared by
/// ([`Marks::compared`]), however many others it is compared with.
///
/// The number that restores a removed word's advance in a `TJ` array (§9.4.3) is rounded by where
/// the stream is placed, and holds nothing of the word, so the numbers of such an array are not
/// compared. Everything else is, the data of an inline image (§8.9.7) byte for byte.
struct Marks<'a> {
    document: &'a Document,
    /// The page that writes it.
    page: &'a AppliedPage,
    /// The form whose stream it is, or `None` for the page's own content.
    form: Option<ObjectId>,
    bytes: &'a [u8],
}

impl Marks<'_> {
    /// The resources its names resolve in: the form's own, or the page's (§7.8.3).
    fn resources(&self) -> Dictionary {
        let form = self.form.map(|id| self.document.get(id));
        let own = form.as_ref().and_then(Object::as_stream);
        let own = own.map(|form| self.document.get_key(&form.dict, "Resources"));
        let own = own.as_ref().and_then(Object::as_dict);
        own.unwrap_or(&self.page.resources).clone()
    }

    /// The bytes without the numbers of its `TJ` arrays, its tokens one space apart.
    fn compared(&self) -> Vec<u8> {
        let mut lexer = Lexer::at(self.bytes, 0);
        let mut resources = None;
        let mut depth = 0usize;
        // Where in `out` the numbers of the last array are.
        let mut numbers: Vec<(usize, usize)> = Vec::new();
        let mut out: Vec<u8> = Vec::with_capacity(self.bytes.len());
        loop {
            lexer.skip_whitespace();
            let start = lexer.position();
            let Some(token) = lexer.next_token() else {
                break;
            };
            let at = out.len();
            match token {
                Token::ArrayOpen => {
                    if depth == 0 {
                        numbers.clear();
                    }
                    depth = depth.saturating_add(1);
                }
                Token::ArrayClose => depth = depth.saturating_sub(1),
                Token::Integer(_) | Token::Real(_) if depth > 0 => {
                    let length = lexer.position().saturating_sub(start);
                    numbers.push((at, at.saturating_add(length).saturating_add(1)));
                }
                Token::Keyword(b"BI") => {
                    let resources = resources.get_or_insert_with(|| self.resources());
                    let from = lexer.position();
                    let scan = pdf_model::inline_image::scan(
                        self.document,
                        self.bytes,
                        from,
                        resources,
                        true,
                    );
                    lexer.seek(scan.resume.max(from));
                    depth = 0;
                    numbers.clear();
                }
                Token::Keyword(b"true" | b"false" | b"null") => {}
                Token::Keyword(keyword) => {
                    if keyword == b"TJ" && depth == 0 {
                        without_ranges(&mut out, &numbers);
                    }
                    numbers.clear();
                }
                _ => {}
            }
            out.extend_from_slice(self.bytes.get(start..lexer.position()).unwrap_or_default());
            out.push(b' ');
        }
        out
    }
}

/// Takes `ranges`, in order and apart, out of `bytes`, in one pass over what follows the first.
fn without_ranges(bytes: &mut Vec<u8>, ranges: &[(usize, usize)]) {
    let Some((first, _)) = ranges.first() else {
        return;
    };
    let tail = bytes.split_off((*first).min(bytes.len()));
    let mut from = 0usize;
    for (start, end) in ranges {
        let start = start.saturating_sub(*first);
        bytes.extend_from_slice(tail.get(from..start).unwrap_or_default());
        from = end.saturating_sub(*first);
    }
    bytes.extend_from_slice(tail.get(from..).unwrap_or_default());
}

/// One way an object is written, with the pages that write it so and whether they lost something
/// of it, which a page that marked nothing in a stream it rewrites did not.
struct Version<V> {
    written: V,
    pages: BTreeSet<usize>,
    is_cut: bool,
}

/// Each object's versions.
type Written<K, V> = HashMap<K, Vec<Version<V>>>;

/// Adds what `page` writes of `key`, `is_cut` where it lost something of it.
fn add<K: Eq + Hash, V: PartialEq>(
    to: &mut Written<K, V>,
    key: K,
    (page, is_cut): (usize, bool),
    written: V,
) {
    let versions = to.entry(key).or_default();
    if let Some(known) = versions.iter_mut().find(|known| known.written == written) {
        known.pages.insert(page);
        known.is_cut |= is_cut;
    } else {
        versions.push(Version {
            written,
            pages: BTreeSet::from([page]),
            is_cut,
        });
    }
}

/// An object whose versions differ, so that one holds what another lost.
struct Differing {
    id: Option<ObjectId>,
    named: String,
    /// The pages that lost something of it.
    cut: BTreeSet<usize>,
    /// The pages whose version holds something that another lost.
    holding: BTreeSet<usize>,
}

impl<'a> Versions<'a> {
    fn of(document: &'a Document, applied: &'a [AppliedPage]) -> Self {
        let mut out = Self::default();
        for page in applied {
            let marks = |form, bytes| Marks {
                document,
                page,
                form,
                bytes,
            };
            for image in &page.images {
                let version = (image.encoded.as_slice(), image.opacity.as_deref());
                let by = (page.number, image.is_touched);
                add(&mut out.images, image.id, by, version);
            }
            for form in &page.forms {
                let version = marks(Some(form.id), form.content.as_slice()).compared();
                add(&mut out.forms, form.id, (page.number, true), version);
            }
            for part in &page.parts {
                let edits = part.edits.iter();
                let edits =
                    edits.map(|(from, to, bytes)| (*from, *to, marks(None, bytes).compared()));
                let by = (page.number, !part.edits.is_empty());
                add(&mut out.parts, part.id, by, edits.collect());
            }
            for (key, built) in &page.names.located {
                let entry = key.entry();
                // A name is a page's own, and an object every page's.
                let of = match entry {
                    Key::Group(_) => continue,
                    Key::Object(_) => None,
                    _ => Some(page.number),
                };
                add(&mut out.located, (of, entry), (page.number, true), built);
            }
        }
        out
    }

    /// Each object with versions that differ. Two versions differ only where one holds something the
    /// other lost.
    fn that_differ(self) -> Vec<Differing> {
        fn several<K, V>(
            written: Written<K, V>,
        ) -> impl Iterator<Item = (K, (BTreeSet<usize>, BTreeSet<usize>))> {
            written
                .into_iter()
                .filter(|(_, versions)| versions.len() > 1)
                .map(|(key, versions)| {
                    let cuts = versions.iter().filter(|version| version.is_cut).count();
                    let mut cut = BTreeSet::new();
                    let mut holding = BTreeSet::new();
                    for version in versions {
                        if cuts > usize::from(version.is_cut) {
                            holding.extend(&version.pages);
                        }
                        if version.is_cut {
                            cut.extend(version.pages);
                        }
                    }
                    (key, (cut, holding))
                })
        }
        let named = |what: &str, id: ObjectId, (cut, holding)| Differing {
            id: Some(id),
            named: format!("the {what} {}", id.number),
            cut,
            holding,
        };
        let images = several(self.images).map(|(id, pages)| named("image object", id, pages));
        let forms = several(self.forms).map(|(id, pages)| named("form object", id, pages));
        let parts = several(self.parts).map(|(id, pages)| named("page content object", id, pages));
        let located = several(self.located).map(|((_, key), pages)| match key {
            Key::Object(id) => named("shading or pattern object", *id, pages),
            _ => Differing {
                id: None,
                named: by_name(key),
                cut: pages.0,
                holding: pages.1,
            },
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
    /// Rectangles that marks had their shape from.
    Rectangles,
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
    /// How many rectangles, where it is those.
    rectangles: usize,
    /// Whether the pages are not the same for each of what is named, a line holding more than one
    /// that differ.
    is_mixed: bool,
}

impl Stay {
    fn new(how: Stays, named: String) -> Self {
        Self {
            how,
            named: vec![named],
            cut: BTreeSet::new(),
            used: BTreeSet::new(),
            glyphs: BTreeSet::new(),
            rectangles: 0,
            is_mixed: false,
        }
    }

    /// What the line for several, or for one, calls them: `are` or `is`, and `them` or `it`.
    fn words(&self) -> (&'static str, &'static str) {
        if self.named.len() > 1 {
            ("are", "them")
        } else {
            ("is", "it")
        }
    }

    /// The sentence for `objects` that stay as the producer wrote them.
    fn whole(&self, objects: &str) -> String {
        let (is, it) = self.words();
        let they = if it == "them" { "they" } else { "it" };
        let was = if it == "them" { "they were" } else { "it was" };
        let on = pages(&self.cut);
        let use_it = if self.used.len() == 1 { "uses" } else { "use" };
        let (why, remedy) = if self.used.is_empty() {
            (
                format!("something else in the document names {it}"),
                format!("This redaction could not take {it} out."),
            )
        } else if self.is_mixed {
            (
                format!(
                    "each is used where it was not marked, on one or more of {}",
                    pages(&self.used)
                ),
                "To take one out, mark it on every page that uses it, even where it cannot be \
                 seen."
                    .to_owned(),
            )
        } else {
            (
                format!("{} {use_it} {it} where {was} not marked", pages(&self.used)),
                format!("To take {it} out, mark {it} there too, even where {they} cannot be seen."),
            )
        };
        let held = if self.how == Stays::Held {
            format!(
                " A pattern or a Type 3 font may hold {it} as well, and a redaction changes \
                 neither."
            )
        } else {
            String::new()
        };
        format!(
            "what was marked on {on} is still in this file: {objects} {is} written as the producer \
             wrote {it}, because {why}. {remedy}{held}"
        )
    }

    /// The sentence for the glyph descriptions in `objects`, fonts of Type 3.
    fn shapes(&self, objects: &str) -> String {
        let (is, it) = self.words();
        let on = pages(&self.cut);
        let others: BTreeSet<usize> = self.used.difference(&self.cut).copied().collect();
        let shared = match others.len() {
            0 => String::new(),
            _ if self.is_mixed => {
                format!(", and one or more of {} use {it} too", pages(&others))
            }
            1 => format!(", and {} uses {it} too", pages(&others)),
            _ => format!(", and {} use {it} too", pages(&others)),
        };
        let (shapes, are, a_shape) = match self.glyphs.len() {
            // Of a look taken whole, which characters it showed is not read.
            0 => ("the shapes of characters".to_owned(), "are", "one of them"),
            1 => ("the shape of 1 character".to_owned(), "is", "it"),
            count => (
                format!("the shapes of {count} characters"),
                "are",
                "one of them",
            ),
        };
        format!(
            "{shapes} taken out on {on} {are} still in this file, in {objects}, which {is} written \
             as the producer wrote {it}{shared}. This matters where {a_shape} is a drawing, such as \
             a signature. A redaction does not change a font, so marking more does not take it out."
        )
    }
}

/// A tiling pattern in a line.
fn cell_named(id: ObjectId) -> String {
    format!("the tiling pattern object {}", id.number)
}

/// A Type 3 font in a line.
fn font_named(id: ObjectId) -> String {
    format!("the Type 3 font object {}", id.number)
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
            used: used.cloned().unwrap_or_default(),
            ..Stay::new(how, named)
        });
        stay.cut.insert(page);
        stay
    }

    /// Notes what no removal rewrites of what `page` marked: cells, glyph descriptions and clipping
    /// paths.
    fn note_unedited(&mut self, page: &AppliedPage, is_carried: &dyn Fn(ObjectId) -> bool) {
        let left = &page.names.left;
        for id in left.cells.iter().filter(|id| is_carried(**id)) {
            self.note(Stays::Cell, (cell_named(*id), Some(*id)), page.number);
        }
        for (font, codes) in &left.glyphs {
            let named = match font {
                Some(id) if !is_carried(*id) => continue,
                Some(id) => font_named(*id),
                None => format!("a Type 3 font in the resources of page {}", page.number),
            };
            let stay = self.note(Stays::Glyphs, (named.clone(), *font), page.number);
            stay.glyphs
                .extend(codes.iter().map(|code| (named.clone(), *code)));
        }
        if left.has_clip {
            self.note(Stays::Clip, (String::new(), None), page.number);
        }
        let rectangles = left.rectangles();
        if rectangles > MAX_RECTANGLES {
            let stay = self.note(Stays::Rectangles, (String::new(), None), page.number);
            stay.rectangles = stay.rectangles.saturating_add(rectangles);
        }
    }

    /// Notes that the object `id`, of `kind`, stays as the producer wrote it, `is_held` where a
    /// pattern or a font may hold it.
    fn note_carried(&mut self, (id, kind): (ObjectId, Kind), is_held: bool, page: usize) {
        let (how, named) = match kind {
            Kind::Cut(what) => {
                let how = if is_held { Stays::Held } else { Stays::Whole };
                (how, format!("the {what} {}", id.number))
            }
            Kind::Cell => (Stays::Cell, cell_named(id)),
            Kind::Font => (Stays::Glyphs, font_named(id)),
            Kind::Glyph(_) => {
                let named = format!("the glyph description object {}", id.number);
                (Stays::Glyphs, named)
            }
        };
        self.note(how, (named, Some(id)), page);
    }

    /// Adds, to the pages that use an object of one of `differing`, those whose own version holds
    /// what another page marked.
    fn note_holding(&mut self, differing: &[Differing]) {
        for ((how, number, _), stay) in &mut self.stays {
            if matches!(how, Stays::Whole | Stays::Held) {
                let of = |known: &&Differing| known.id.is_some_and(|id| id.number == *number);
                for known in differing.iter().filter(of) {
                    stay.used.extend(&known.holding);
                }
            }
        }
    }
}

/// The lines of the report that say what stays of what was marked, each with the one page it is of,
/// where it is of one.
#[derive(Default)]
pub(super) struct Said {
    /// Of objects that hold the marks themselves.
    pub(super) objects: Vec<(Option<usize>, String)>,
    /// Of what has their shape and nothing else.
    pub(super) shapes: Vec<(Option<usize>, String)>,
}

/// What the report says stays in the file of what was marked. `is_carried` answers whether the output
/// holds a producer's object unchanged, and `uses` the pages that use each ([`undrawn::adopt`]).
pub(super) fn said(
    document: &Document,
    applied: &[AppliedPage],
    counts: &HashMap<u32, usize>,
    (is_carried, uses): (
        &dyn Fn(ObjectId) -> bool,
        &HashMap<ObjectId, BTreeSet<usize>>,
    ),
) -> Said {
    let mut found = Found {
        stays: BTreeMap::new(),
        uses,
    };
    // One object is one line, though it is one page's appearance and another's form.
    let mut kinds: HashMap<ObjectId, Kind> = HashMap::new();
    let held: HashSet<ObjectId> = applied
        .iter()
        .flat_map(|page| page.names.drawn_unread.iter().copied())
        .collect();
    for page in applied {
        for (id, kind) in marked(document, page) {
            // A font that is written is named, and its descriptions with it.
            let is_said = matches!(kind, Kind::Glyph(Some(font)) if is_carried(font));
            if is_carried(id) && !is_said {
                let kind = *kinds.entry(id).or_insert(kind);
                found.note_carried((id, kind), held.contains(&id), page.number);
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
    let mut differing = Versions::of(document, applied).that_differ();
    found.note_holding(&differing);
    let mut stays: Vec<Stay> = found.stays.into_values().collect();
    differing.retain(|known| known.id.is_none_or(|id| !is_carried(id)));
    differing.sort_by_cached_key(|known| (known.id.map(|id| id.number), known.named.clone()));
    stays.extend(differing.into_iter().map(|known| Stay {
        cut: known.cut,
        ..Stay::new(Stays::InCopies, known.named)
    }));
    let is_object = |stay: &Stay| stay.how < Stays::Glyphs;
    let (objects, shapes): (Vec<Stay>, Vec<Stay>) = joined(stays).into_iter().partition(is_object);
    Said {
        objects: objects.iter().map(sentence).collect(),
        shapes: shapes.iter().map(sentence).collect(),
    }
}

/// `stays` with those of which the same is true on one line, and no more than [`MAX_LINES`] of a
/// kind.
fn joined(stays: Vec<Stay>) -> Vec<Stay> {
    let mut out: Vec<Stay> = Vec::new();
    let mut lines: BTreeMap<Stays, usize> = BTreeMap::new();
    for stay in stays {
        let of_the_same_pages = |known: &Stay| known.cut == stay.cut && known.used == stay.used;
        let alike = |known: &&mut Stay| known.how == stay.how && of_the_same_pages(known);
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
            line.is_mixed |= !of_the_same_pages(line);
            line.rectangles = line.rectangles.saturating_add(stay.rectangles);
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
    let (is, it) = stay.words();
    let more = if stay.is_mixed {
        "objects of these pages"
    } else {
        "objects of the same pages"
    };
    let objects = listed(&stay.named, MAX_NAMED, more);
    let on = pages(&stay.cut);
    let written = format!("{is} written as the producer wrote {it}");
    let detail = match stay.how {
        Stays::Whole | Stays::Held => stay.whole(&objects),
        Stays::InCopies => format!(
            "part of what was marked on {on} is still in this file: {objects} {} cut differently \
             at the places that use {it}, so the copy for one place holds what was marked at \
             another. To take it out, mark the same part at every place, even where it cannot be \
             seen.",
            if it == "them" { "were" } else { "was" }
        ),
        Stays::Cell => format!(
            "what was marked on {on} is still in this file as the design of {objects}, which \
             {written}. A redaction takes the painted area away and does \
             not change a pattern's design, so marking more does not take it out."
        ),
        Stays::Glyphs => stay.shapes(&objects),
        Stays::Clip => format!(
            "clipping paths that cross what was marked on {on} are still in this file, whole. A \
             clipping path paints nothing, but what was painted through it had its shape. This \
             matters where that is a drawing, such as a signature. A redaction does not change a \
             clipping path, so marking more does not take it out."
        ),
        Stays::Rectangles => format!(
            "the places of {} rectangles that gave what was marked on {on} its shape are still in \
             this file, as clipping paths and as the places of pictures. This matters where they \
             make a drawing together, such as a bar code. A redaction does not change them, so \
             marking more does not take them out.",
            stay.rectangles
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
    if let Some(last) = numbers.last().filter(|_| more > 0) {
        shown.push(format!("{more} more up to page {last}"));
    }
    let noun = if numbers.len() == 1 { "page" } else { "pages" };
    format!("{noun} {}", listed(&shown, shown.len(), ""))
}

#[cfg(test)]
mod tests {
    use super::without_ranges;

    /// Each range goes and everything round it stays, in the order it had.
    #[test]
    fn ranges_go_in_one_pass() {
        let mut bytes = b"[ (a) 12 (b) 3 4 (c) ] ".to_vec();
        without_ranges(&mut bytes, &[(6, 9), (13, 15), (15, 17)]);
        assert_eq!(bytes, b"[ (a) (b) (c) ] ");
        without_ranges(&mut bytes, &[]);
        assert_eq!(bytes, b"[ (a) (b) (c) ] ");
    }
}
