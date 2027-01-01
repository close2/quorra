//! ISO 19005-2 section 6.1.13's bound on nesting `q` and `Q`, met by moving what is nested too deep into
//! a form `XObject` of its own (ADR 10629).
//!
//! # Why this draws the same
//!
//! `TechNote 0010` A004 reads the bound of each content stream by itself: what a form nests is not added to
//! the depth it is painted at. ISO 32000-2 §8.10.1 says what `Do` does with a form: it saves the graphics
//! state, concatenates `/Matrix`, clips to `/BBox`, paints the form's content and restores the state. The
//! content moved here begins with a `q` and ends with its `Q`, so it saved and restored the state
//! already; the form states no `/Group`, so nothing is composited apart; and its `/BBox` ([`REACH`]) is past
//! anything a page of this part holds. Every other state — colour, font, clip — is the one the form is
//! painted in, as it was the one the content stood in.
//!
//! # What a pattern takes from the stream it is selected in
//!
//! A pattern selected inside the part had the page for its parent content stream and now has the form, and
//! two things follow the parent.
//!
//! - **Its place.** §8.7.2 has the pattern matrix map to "the form's default user space (that is, the form
//!   coordinate space at the time the form is painted with the Do operator)". So such a form states for its
//!   `/Matrix` the inverse of every `cm` in force around it, which makes that space the page's own again,
//!   and its content begins with the `cm` the inverse took away.
//! - **Its beginning.** §8.7.3.1 begins a tiling's cell in "the graphics state that was in effect at the
//!   beginning of the pattern's parent content stream". On a page that is §8.4's initial state, so where the
//!   page set something before the part, the part names a copy of the pattern whose cell sets it back
//!   ([`CELL_BEGINS_WITH`]). A shading takes the rendering intent and little else that way
//!   (§11.6.7), and a part whose shading would begin under another one is left.
//!
//! # What stays where it is
//!
//! Content nested too deep that holds half of a marked-content sequence or of a text object, or that the
//! structure tree reaches by its `/MCID` (§14.7.5.2 has an identifier of a form's content name the
//! form as well): moving either would say something else. So does a part of a form that states no resources of
//! its own, and what is past [`MOST_FORMS`] and [`MOST_BYTES`]. The row then keeps the answer it had, a
//! picture of the page where the profile takes one.
//!
//! The file with the forms is written in memory and converted in the source's place, as a font drawn
//! again is (`super::redrawn`), so that every other rewrite finds the forms' resources as it finds a
//! page's.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_archive::survey::Survey;
use pdf_model::Pages;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::{Document, Lexer, Token};

use super::content_edits::{Edit, applied};
use super::hexadecimal;
use super::prepare::Spare;

/// The requirement this answers.
pub(super) const ROW: &str = "implementation-limits/graphics-state-nesting";

/// ISO 19005-2 section 6.1.13's deepest nesting.
const DEEPEST: usize = 28;

/// How far a form's `/BBox` reaches from its origin: ISO 19005-2 section 6.1.13 has no page past 14 400
/// units, and this leaves a scale of one in sixty thousand between a page's units and the form's.
const REACH: i64 = 1_000_000_000;

/// The most references followed from one to the next, which ends a cycle of them.
const MOST_REFERENCES: usize = 32;

/// How many forms one file is given. A stream nested past the bound more often keeps the row's refusal.
const MOST_FORMS: usize = 4096;

/// How many bytes of content are written anew for one file, uncompressed.
const MOST_BYTES: usize = 1 << 28;

/// The operators that begin a cell in the state its page began in: Table 51's and Table 52's initial values,
/// and §9.3.1's of the text state. All of them, so that one copy serves every part that selects it.
const CELL_BEGINS_WITH: &str = "1 w 0 J 0 j 10 M [] 0 d 1 i /RelativeColorimetric ri 0 Tc 0 Tw 100 Tz 0 TL 0 \
     Tr 0 Ts /XXDeep gs\n";

/// The same of the colours, which §8.7.3.3 lets an uncoloured cell set none of.
const COLOURS_BEGIN_WITH: &str = "0 g 0 G ";

/// The beginning of every resource name given here: a third-class name of ISO 32000-2 Annex E.
const NAMED: &str = "XXDeep";

/// The graphics state parameters a cell's first `gs` sets back to Table 52's and Table 57's beginning.
const SET_BACK: [(&str, Object); 6] = [
    ("OP", Object::Boolean(false)),
    ("op", Object::Boolean(false)),
    ("OPM", Object::Integer(0)),
    ("SA", Object::Boolean(false)),
    ("AIS", Object::Boolean(false)),
    ("TK", Object::Boolean(true)),
];

/// The identity matrix, §8.3.4's six numbers.
const IDENTITY: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// The file with its deepest content in forms.
pub(super) struct Unnested {
    /// The file converted in the source's place.
    pub(super) document: Document,
    /// How many forms were made.
    forms: usize,
    /// How many content streams they were taken out of.
    streams: usize,
}

impl Unnested {
    /// What was done, for the report and the file's history.
    pub(super) fn sentence(&self) -> String {
        format!(
            "what {} content stream(s) nested past 28 q operators stands in {} form XObject(s) of its own, \
             painted where it stood (ISO 19005-2 section 6.1.13)",
            self.streams, self.forms
        )
    }
}

/// What the operators of a stream have set by some point of it, as far as a pattern selected there would
/// begin in it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Before {
    /// Every `cm` in force, as one matrix.
    matrix: [f64; 6],
    /// Whether anything was set that a copy's cell sets back: a colour, a line's, the text's or the device's
    /// parameters, or an entry of [`SET_BACK`].
    set_back: bool,
    /// Whether anything was set that a shading's own evaluation reads (§11.6.7).
    evaluation: bool,
    /// Whether anything was set that is not set back here.
    other: bool,
}

impl Before {
    /// The beginning of a stream.
    const NOTHING: Self = Self {
        matrix: IDENTITY,
        set_back: false,
        evaluation: false,
        other: false,
    };

    /// Whether a tiling's cell would begin otherwise than at the beginning of the stream.
    const fn is_seen_by_a_cell(self) -> bool {
        self.set_back || self.other
    }

    /// One operator with what stood before it.
    fn operator(
        &mut self,
        document: &Document,
        resources: &Dictionary,
        operator: &[u8],
        numbers: &[f64],
        name: &[u8],
    ) {
        match operator {
            b"cm" => {
                if let Some(last) = numbers.last_chunk::<6>() {
                    self.matrix = times(last, &self.matrix);
                }
            }
            b"g" | b"G" | b"rg" | b"RG" | b"k" | b"K" | b"cs" | b"CS" | b"sc" | b"SC" | b"scn"
            | b"SCN" | b"w" | b"J" | b"j" | b"M" | b"d" | b"i" | b"Tc" | b"Tw" | b"Tz" | b"TL"
            | b"TD" | b"Tf" | b"Tr" | b"Ts" | b"\"" => self.set_back = true,
            b"ri" => {
                self.set_back = true;
                self.evaluation = true;
            }
            b"gs" => {
                if let Object::Dictionary(states) = document.get_key(resources, "ExtGState")
                    && let Some(state) = states.get_bytes(name)
                    && let Some(state) = document.resolve(state).as_dict()
                {
                    self.graphics_state(document, state);
                }
            }
            _ => {}
        }
    }

    /// The entries of one graphics state dictionary, Table 57.
    fn graphics_state(&mut self, document: &Document, state: &Dictionary) {
        for (key, value) in state.iter() {
            let key = key.as_bytes();
            match key {
                // §11.6.7 begins every pattern with these at their initial values.
                b"Type" | b"BM" | b"ca" | b"CA" | b"SMask" => {}
                b"LW" | b"LC" | b"LJ" | b"ML" | b"D" | b"FL" | b"Font" => self.set_back = true,
                b"RI" => {
                    self.set_back = true;
                    self.evaluation = true;
                }
                _ => {
                    let value = document.resolve(value);
                    if let Some((_, initial)) =
                        SET_BACK.iter().find(|(entry, _)| entry.as_bytes() == key)
                    {
                        self.set_back |= value != *initial;
                    } else if value
                        .as_name()
                        .is_none_or(|name| name.as_bytes() != b"Default")
                    {
                        self.other = true;
                        self.evaluation = true;
                    }
                }
            }
        }
    }
}

/// One part of a stream nested past the bound.
#[derive(Debug)]
struct Part {
    /// Where its `q` begins.
    start: usize,
    /// Where its `Q` ends.
    end: usize,
    /// What was set before it.
    before: Before,
    /// Every pattern it selects, with where the name stands in the stream.
    patterns: Vec<(usize, usize, Vec<u8>)>,
    /// Whether it paints a shading by `sh`.
    shades: bool,
    /// How many marked sequences were open at its `q`.
    marked: usize,
}

/// The one resource dictionary that the streams stating the same resources, and every form taken out of them,
/// share once names are added to it.
#[derive(Debug)]
struct Shared {
    /// Its number.
    id: ObjectId,
    /// The resources as the source states them.
    stated: Dictionary,
    /// Its `/XObject`, with the forms.
    forms: Dictionary,
    /// Its `/Pattern`, with the patterns whose cells begin as the page did.
    patterns: Dictionary,
    /// The last number given to a name.
    number: usize,
    /// The names of the copies of patterns, by the pattern.
    given: BTreeMap<ObjectId, String>,
    /// The same names.
    copies: BTreeSet<Vec<u8>>,
}

impl Shared {
    /// The dictionary as it is written.
    fn written(&self) -> Object {
        let mut out = self.stated.clone();
        for (key, entries) in [("XObject", &self.forms), ("Pattern", &self.patterns)] {
            if entries.iter().next().is_some() {
                out.insert(
                    Name::new(key.as_bytes()),
                    Object::Dictionary(entries.clone()),
                );
            }
        }
        Object::Dictionary(out)
    }

    /// Takes back the names given for a stream that was then left as it was.
    fn forget(&mut self, named: &[String]) {
        for name in named {
            if self.copies.remove(name.as_bytes()) {
                self.patterns.remove(name);
                self.given.retain(|_, given| given != name);
            } else {
                self.forms.remove(name);
            }
        }
    }

    /// A name neither the forms nor the patterns have.
    fn free_name(&mut self) -> String {
        loop {
            self.number = self.number.saturating_add(1);
            let name = format!("{NAMED}{}", self.number);
            if self.forms.get(&name).is_none() && self.patterns.get(&name).is_none() {
                return name;
            }
        }
    }
}

/// What is written for the file.
struct Forms<'a> {
    /// The source.
    document: &'a Document,
    /// Whether the document has a structure tree, which reaches content by its identifiers.
    tagged: bool,
    /// The numbers of the forms.
    spare: Spare,
    /// Every object changed or added.
    at: BTreeMap<ObjectId, Object>,
    /// The resources written anew, by the object that states them in the source.
    shared: BTreeMap<ObjectId, Shared>,
    /// How many forms were made.
    made: usize,
    /// How many bytes of content were written.
    bytes: usize,
}

/// `document` with every content stream it can answer brought within the bound, or `None` where it can answer
/// none, or no second file can be written.
pub(super) fn unnested(document: &Document) -> Option<Unnested> {
    let pages = Pages::new(document);
    let survey = Survey::of(document);
    let mut forms = Forms {
        document,
        tagged: document
            .catalog()
            .is_ok_and(|catalog| catalog.get("StructTreeRoot").is_some()),
        spare: Spare::of(document),
        at: BTreeMap::new(),
        shared: BTreeMap::new(),
        made: 0,
        bytes: 0,
    };
    // §7.8.2 has a page read its streams as one, so they are written as one, once for all the pages that
    // read the same streams under the same resources.
    let mut read: BTreeMap<(Vec<ObjectId>, ObjectId), Option<ObjectId>> = BTreeMap::new();
    let mut of_pages: BTreeSet<ObjectId> = BTreeSet::new();
    for page in pages.every().into_iter().flatten() {
        let contents: Vec<ObjectId> = hexadecimal::contents_of(document, &page.dict)
            .into_iter()
            .map(|stream| ending(document, stream))
            .collect();
        of_pages.extend(contents.iter().copied());
        let Some(id) = page.id.map(|id| ending(document, id)) else {
            continue;
        };
        let Some(stated) = resources_stated_by(document, id) else {
            continue;
        };
        let content = *read
            .entry((contents, stated))
            .or_insert_with_key(|(contents, _)| forms.page(contents, stated, &page.resources));
        if let Some(content) = content {
            forms.read_by_a_page(id, content, stated);
        }
    }
    let mut streams = read.values().flatten().count();
    for (id, resources) in hexadecimal::streams(document, &pages, Some(&survey)) {
        let id = ending(document, id);
        if !of_pages.contains(&id) && forms.form(id, &resources).is_some() {
            streams = streams.saturating_add(1);
        }
    }
    if streams == 0 {
        return None;
    }
    for shared in forms.shared.values() {
        forms.at.insert(shared.id, shared.written());
    }
    Some(Unnested {
        document: super::as_drawn::second_file(document, &forms.at)?,
        forms: forms.made,
        streams,
    })
}

/// The object at the end of the references that begin at `id`, so that a stream named through another
/// reference is written where it stands and not over the reference.
fn ending(document: &Document, id: ObjectId) -> ObjectId {
    let mut at = id;
    for _ in 0..MOST_REFERENCES {
        match document.get(at) {
            Object::Reference(next) => at = next,
            _ => break,
        }
    }
    at
}

/// The object holding the resources the page or the stream `id` states or, for a page, inherits (§7.7.3.4): the
/// dictionary's own where it has one.
fn resources_stated_by(document: &Document, id: ObjectId) -> Option<ObjectId> {
    let mut at = id;
    for _ in 0..MOST_REFERENCES {
        let object = document.get(at);
        let dict = object.as_dict()?;
        match dict.get("Resources") {
            Some(Object::Reference(stated)) => {
                let stated = ending(document, *stated);
                let read = matches!(document.get(stated), Object::Dictionary(_));
                return Some(if read { stated } else { id });
            }
            Some(_) => return Some(at),
            None => {}
        }
        let Some(Object::Reference(parent)) = dict.get("Parent") else {
            return Some(id);
        };
        at = ending(document, *parent);
    }
    Some(id)
}

impl Forms<'_> {
    /// The content of a page, `contents` one after the other, written within the bound as one stream; `None`,
    /// with nothing written, where it is within it already or cannot be brought.
    fn page(
        &mut self,
        contents: &[ObjectId],
        stated: ObjectId,
        resources: &Dictionary,
    ) -> Option<ObjectId> {
        let mut data = Vec::new();
        for id in contents {
            let object = self.document.get(*id);
            let Some(stream) = object.as_stream() else {
                continue;
            };
            let part = self.document.decoded_stream_data(stream)?;
            // §7.8.2 divides content between tokens only, so white space between two streams changes
            // nothing.
            data.extend_from_slice(&part);
            data.push(b'\n');
            if data.len() > MOST_BYTES {
                return None;
            }
        }
        let content = self.within(&data, stated, resources, true)?;
        let id = self.spare.take(self.document)?;
        let stream = hexadecimal::repaired(&plain(Dictionary::new()), &content)?;
        self.at.insert(id, stream);
        Some(id)
    }

    /// Has the page `id` read `content`, under the resources that name what it paints.
    fn read_by_a_page(&mut self, id: ObjectId, content: ObjectId, stated: ObjectId) {
        let object = self.document.get(id);
        if let (Some(page), Some(shared)) = (object.as_dict(), self.shared.get(&stated)) {
            let mut dict = page.clone();
            dict.insert(Name::new(&b"Resources"[..]), Object::Reference(shared.id));
            dict.insert(Name::new(&b"Contents"[..]), Object::Reference(content));
            self.at.insert(id, Object::Dictionary(dict));
        }
    }

    /// Brings the stream `id`, no page's own, within the bound under the resources it states itself. `None`,
    /// with nothing written, where it is within it already, states none, or cannot be brought.
    fn form(&mut self, id: ObjectId, resources: &Dictionary) -> Option<()> {
        let object = self.document.get(id);
        let stream = object.as_stream()?;
        stream.dict.get("Resources")?;
        let data = self.document.decoded_stream_data(stream)?;
        let stated = resources_stated_by(self.document, id)?;
        let content = self.within(&data, stated, resources, false)?;
        let mut dict = stream.dict.clone();
        dict.insert(
            Name::new(&b"Resources"[..]),
            Object::Reference(self.shared.get(&stated)?.id),
        );
        let written = hexadecimal::repaired(
            &Stream {
                dict,
                data: stream.data.clone(),
                decryption_failed: false,
            },
            &content,
        )?;
        self.at.insert(id, written);
        Some(())
    }

    /// `data` with each part nested past the bound painted from a form, `None` where there is none or one
    /// cannot stand in a form, which leaves everything as it was.
    fn within(
        &mut self,
        data: &[u8],
        stated: ObjectId,
        resources: &Dictionary,
        of_a_page: bool,
    ) -> Option<Vec<u8>> {
        let parts = self.too_deep(data, resources, Before::NOTHING)?;
        if parts.is_empty() {
            return None;
        }
        let entries = |key| match self.document.get_key(resources, key) {
            Object::Dictionary(named) => Some(named),
            Object::Null => Some(Dictionary::new()),
            _ => None,
        };
        let mut shared = match self.shared.remove(&stated) {
            Some(shared) => shared,
            None => Shared {
                stated: resources.clone(),
                forms: entries("XObject")?,
                patterns: entries("Pattern")?,
                number: 0,
                given: BTreeMap::new(),
                copies: BTreeSet::new(),
                id: self.spare.take(self.document)?,
            },
        };
        let mut making = Making {
            stated: resources,
            of_a_page,
            shared: &mut shared,
            written: Vec::new(),
            named: Vec::new(),
            made: 0,
            bytes: 0,
        };
        let content = self.moved(data, &parts, &mut making, 0);
        let Making {
            written,
            named,
            made,
            bytes,
            ..
        } = making;
        let bytes = content
            .as_ref()
            .and_then(|content| self.bytes.checked_add(bytes)?.checked_add(content.len()))
            .filter(|bytes| *bytes <= MOST_BYTES);
        if let Some(bytes) = bytes {
            self.bytes = bytes;
            self.made = self.made.saturating_add(made);
            self.at.extend(written);
        } else {
            shared.forget(&named);
        }
        self.shared.insert(stated, shared);
        bytes.and(content)
    }

    /// `data` with each of `parts` painted from a form. What a form itself nests too deep goes into forms of
    /// its own.
    fn moved(
        &mut self,
        data: &[u8],
        parts: &[Part],
        making: &mut Making<'_>,
        depth: usize,
    ) -> Option<Vec<u8>> {
        if depth > DEEPEST {
            return None;
        }
        let mut edits = Vec::new();
        for part in parts {
            if self.made.saturating_add(making.made) >= MOST_FORMS {
                return None;
            }
            making.made = making.made.saturating_add(1);
            let (inner, matrix) = self.standing_by_itself(data, part, making)?;
            // What stood before the part is still set where the form begins, but for the matrix, which the
            // form's own content states again.
            let before = Before {
                matrix: IDENTITY,
                ..part.before
            };
            let deeper = self.too_deep(&inner, making.stated, before)?;
            let content = if deeper.is_empty() {
                inner
            } else {
                self.moved(&inner, &deeper, making, depth.saturating_add(1))?
            };
            making.bytes = making.bytes.saturating_add(content.len());
            if self.bytes.saturating_add(making.bytes) > MOST_BYTES {
                return None;
            }
            let shared = &mut *making.shared;
            let name = shared.free_name();
            let id = self.spare.take(self.document)?;
            let form = form(shared.id, matrix, &content);
            shared
                .forms
                .insert(Name::new(name.as_bytes()), Object::Reference(id));
            making.named.push(name.clone());
            making.written.push((id, form));
            edits.push(Edit {
                start: part.start,
                end: part.end,
                with: format!("/{name} Do").into_bytes(),
            });
        }
        Some(applied(data, &edits))
    }

    /// The content of `part` as a form states it, and the form's `/Matrix` where it needs one, so that every
    /// pattern the part selects is placed and begun as it was; `None` where one cannot be.
    fn standing_by_itself(
        &mut self,
        data: &[u8],
        part: &Part,
        making: &mut Making<'_>,
    ) -> Option<(Vec<u8>, Option<[f64; 6]>)> {
        let before = part.before;
        if part.shades && before.evaluation {
            return None;
        }
        let mut edits = Vec::new();
        for (start, end, name) in &part.patterns {
            let named = making.shared.patterns.get_bytes(name).cloned();
            let Some(named) = named else { continue };
            let pattern = self.document.resolve(&named);
            let Some(stated) = pattern.as_dict() else {
                continue;
            };
            let kind = self.document.get_key(stated, "PatternType");
            if kind.as_integer() == Some(2) {
                if before.evaluation {
                    return None;
                }
                continue;
            }
            if before.other {
                return None;
            }
            // A copy made for the part around this one begins as the page did already.
            if !before.is_seen_by_a_cell() || making.shared.copies.contains(name) {
                continue;
            }
            let Object::Reference(id) = named else {
                return None;
            };
            if !making.of_a_page {
                return None;
            }
            let with = self.beginning_as_the_page(ending(self.document, id), making)?;
            edits.push(Edit {
                start: start.checked_sub(part.start)?,
                end: end.checked_sub(part.start)?,
                with: format!("/{with}").into_bytes(),
            });
        }
        let inner = applied(data.get(part.start..part.end)?, &edits);
        if part.patterns.is_empty() || is_the_identity(&before.matrix) {
            return Some((inner, None));
        }
        let inverse = inverse(&before.matrix)?;
        let mut content = Vec::new();
        for number in before.matrix {
            content.extend_from_slice(pdf_syntax::write::real_number(number).ok()?.as_bytes());
            content.push(b' ');
        }
        content.extend_from_slice(b"cm\n");
        content.extend_from_slice(&inner);
        Some((content, Some(inverse)))
    }

    /// The name of a copy of the tiling pattern `id` whose cell begins in §8.4's initial state.
    fn beginning_as_the_page(&mut self, id: ObjectId, making: &mut Making<'_>) -> Option<String> {
        if let Some(given) = making.shared.given.get(&id) {
            return Some(given.clone());
        }
        let object = self.document.get(id);
        let cell = object.as_stream()?;
        let coloured = self.document.get_key(&cell.dict, "PaintType").as_integer() != Some(2);
        let data = self.document.decoded_stream_data(cell)?;
        let mut content = Vec::new();
        if coloured {
            content.extend_from_slice(COLOURS_BEGIN_WITH.as_bytes());
        }
        content.extend_from_slice(CELL_BEGINS_WITH.as_bytes());
        content.extend_from_slice(&data);
        making.bytes = making.bytes.saturating_add(content.len());
        if self.bytes.saturating_add(making.bytes) > MOST_BYTES {
            return None;
        }
        let entries = |of: &Dictionary, key| match self.document.get_key(of, key) {
            Object::Dictionary(entries) => entries,
            _ => Dictionary::new(),
        };
        let mut dict = cell.dict.clone();
        let mut resources = entries(&dict, "Resources");
        let mut states = entries(&resources, "ExtGState");
        if states.get(NAMED).is_some() {
            return None;
        }
        let mut state = Dictionary::new();
        for (key, value) in SET_BACK {
            state.insert(Name::new(key.as_bytes()), value);
        }
        states.insert(Name::new(NAMED.as_bytes()), Object::Dictionary(state));
        resources.insert(Name::new(&b"ExtGState"[..]), Object::Dictionary(states));
        dict.insert(Name::new(&b"Resources"[..]), Object::Dictionary(resources));
        let copy = hexadecimal::repaired(&plain(dict), &content)?;
        let copied = self.spare.take(self.document)?;
        let shared = &mut *making.shared;
        let name = shared.free_name();
        shared
            .patterns
            .insert(Name::new(name.as_bytes()), Object::Reference(copied));
        shared.copies.insert(name.clone().into_bytes());
        shared.given.insert(id, name.clone());
        making.named.push(name.clone());
        making.written.push((copied, copy));
        Some(name)
    }

    /// The parts of `data` nested past the bound, each from its `q` to the `Q` of it or to the end of the
    /// stream; `None` where one of them does not stand by itself. `before` is what the stream begins under.
    #[expect(
        clippy::too_many_lines,
        reason = "one walk over the operators, an arm for each that bounds a part or changes what a \
                  pattern begins in"
    )]
    fn too_deep(&self, data: &[u8], resources: &Dictionary, before: Before) -> Option<Vec<Part>> {
        let mut lexer = Lexer::new(data);
        let mut out = Vec::new();
        let mut now = before;
        let mut saved: Vec<Before> = Vec::new();
        let mut marked = 0_usize;
        let mut in_text = false;
        let mut open: Option<Part> = None;
        let mut numbers: Vec<f64> = Vec::new();
        let mut name: (usize, usize, Vec<u8>) = (0, 0, Vec::new());
        loop {
            lexer.skip_whitespace();
            let start = lexer.position();
            let Some(token) = lexer.next_token() else {
                break;
            };
            let operator = match token {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a matrix's number is a real whatever form it is written in (§7.3.3)"
                )]
                Token::Integer(number) => {
                    numbers.push(number as f64);
                    continue;
                }
                Token::Real(number) => {
                    numbers.push(number);
                    continue;
                }
                Token::Name(bytes) => {
                    name = (start, lexer.position(), bytes);
                    continue;
                }
                Token::Keyword(operator) => operator,
                _ => continue,
            };
            match operator {
                b"BI" => {
                    let scan = pdf_model::inline_image::scan(
                        self.document,
                        data,
                        lexer.position(),
                        resources,
                        true,
                    );
                    lexer.seek(scan.resume);
                }
                b"q" => {
                    if saved.len() == DEEPEST {
                        if in_text {
                            return None;
                        }
                        open = Some(Part {
                            start,
                            end: data.len(),
                            before: now,
                            patterns: Vec::new(),
                            shades: false,
                            marked,
                        });
                    }
                    saved.push(now);
                }
                b"Q" => {
                    now = saved.pop().unwrap_or(now);
                    if saved.len() == DEEPEST
                        && let Some(mut part) = open.take()
                    {
                        if in_text || part.marked != marked {
                            return None;
                        }
                        part.end = lexer.position();
                        out.push(part);
                    }
                }
                b"BT" => in_text = true,
                b"ET" => in_text = false,
                b"BDC" | b"BMC" => {
                    if self.tagged && open.is_some() {
                        return None;
                    }
                    marked = marked.saturating_add(1);
                }
                b"EMC" => {
                    marked = marked.saturating_sub(1);
                    if open.as_ref().is_some_and(|part| marked < part.marked) {
                        return None;
                    }
                }
                b"sh" => {
                    if let Some(part) = &mut open {
                        part.shades = true;
                    }
                }
                _ => {
                    if matches!(operator, b"scn" | b"SCN")
                        && !name.2.is_empty()
                        && let Some(part) = &mut open
                    {
                        part.patterns.push(name.clone());
                    }
                    now.operator(self.document, resources, operator, &numbers, &name.2);
                }
            }
            numbers.clear();
            name.2.clear();
        }
        if let Some(part) = open {
            // The end of a stream restores what it left saved, and so does the form's.
            if in_text || part.marked != marked {
                return None;
            }
            out.push(part);
        }
        Some(out)
    }
}

/// What one content stream has made so far, kept only where all of it can be.
struct Making<'a> {
    /// The resources the stream is read under.
    stated: &'a Dictionary,
    /// Whether the stream is a page's, which begins in §8.4's initial graphics state.
    of_a_page: bool,
    /// The resources that name what is made.
    shared: &'a mut Shared,
    /// The names given to them.
    named: Vec<String>,
    /// The objects made.
    written: Vec<(ObjectId, Object)>,
    /// How many forms they are.
    made: usize,
    /// How many bytes of content they hold.
    bytes: usize,
}

/// §8.3.4's product: `first` applied before `then`.
fn times(first: &[f64; 6], then: &[f64; 6]) -> [f64; 6] {
    let turned = |x: f64, y: f64| {
        [
            x.mul_add(then[0], y * then[2]),
            x.mul_add(then[1], y * then[3]),
        ]
    };
    let across = turned(first[0], first[1]);
    let down = turned(first[2], first[3]);
    let moved = turned(first[4], first[5]);
    [
        across[0],
        across[1],
        down[0],
        down[1],
        moved[0] + then[4],
        moved[1] + then[5],
    ]
}

/// The matrix that undoes `matrix`; `None` where none does, or none that can be written.
fn inverse(matrix: &[f64; 6]) -> Option<[f64; 6]> {
    let determinant = matrix[0].mul_add(matrix[3], -(matrix[1] * matrix[2]));
    let across = [matrix[3] / determinant, -matrix[1] / determinant];
    let down = [-matrix[2] / determinant, matrix[0] / determinant];
    let moved = |at: usize| -matrix[4].mul_add(across[at], matrix[5] * down[at]);
    let out = [across[0], across[1], down[0], down[1], moved(0), moved(1)];
    // Past this the parts' own bound on a real, and a `/BBox` that no longer holds the page, are near.
    out.iter()
        .all(|number| number.is_finite() && number.abs() < 1e30)
        .then_some(out)
}

/// Whether `matrix` moves nothing.
fn is_the_identity(matrix: &[f64; 6]) -> bool {
    matrix
        .iter()
        .zip(IDENTITY)
        .all(|(stated, one)| (stated - one).abs() < f64::EPSILON)
}

/// A stream of `dict` whose data is written afterwards, stating no filter of its own.
pub(super) fn plain(mut dict: Dictionary) -> Stream {
    for key in [
        "Filter",
        "DecodeParms",
        "DL",
        "F",
        "FFilter",
        "FDecodeParms",
    ] {
        dict.remove(key);
    }
    Stream {
        dict,
        data: Vec::new().into(),
        decryption_failed: false,
    }
}

/// A form of `content` under the resources `resources`, placed by `matrix` where one is needed.
fn form(resources: ObjectId, matrix: Option<[f64; 6]>, content: &[u8]) -> Object {
    let mut dict = Dictionary::new();
    let name = |text: &str| Name::new(text.as_bytes());
    dict.insert(name("Type"), Object::Name(name("XObject")));
    dict.insert(name("Subtype"), Object::Name(name("Form")));
    dict.insert(
        name("BBox"),
        Object::Array(
            [-REACH, -REACH, REACH, REACH]
                .into_iter()
                .map(Object::Integer)
                .collect(),
        ),
    );
    if let Some(matrix) = matrix {
        dict.insert(
            name("Matrix"),
            Object::Array(matrix.into_iter().map(Object::Real).collect()),
        );
    }
    dict.insert(name("Resources"), Object::Reference(resources));
    Object::Stream(Arc::new(Stream {
        dict,
        data: content.to_vec().into(),
        decryption_failed: false,
    }))
}
