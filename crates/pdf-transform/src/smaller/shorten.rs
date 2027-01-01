//! `optimize --paths shorten` — the numbers of a drawing with fewer digits (ADR 11056 point 7, ADR
//! 11561 to 11563).
//!
//! What one path may lose is `digits.rs`'s; here is what a path stands under, and what is
//! written. **No point moves by more than [`MOST_MOVE`] on the finished page, after any scaling**
//! (`doc/questions/A2952`): the page's `/UserUnit` (ISO 32000-2 §7.7.3.3), every `cm` before
//! the path (§8.3.4), the `/Matrix` of each form around it (§8.10.1).
//!
//! - **A stream used in several places counts at its largest.** Within one content the matrices are
//!   multiplied exactly; from one form to the next their largest lengthenings are, which is never
//!   less than the truth and does not grow with the number of ways that lead to a form.
//! - **Where a use cannot be known, it stays**: a form that an appearance, a pattern, a glyph or a
//!   soft mask also names, one that places itself, one on a page that cannot be read.
//! - **Only the operands of paths that paint.** Matrices, widths, dashes, colours, text, clips and
//!   boxes stay letter for letter (ADR 11562 says why of each).
//! - **A new stream is taken only where it is smaller** than its producer's and than that one packed
//!   again.
//! - **Each page is drawn before and after and compared** as a drawn page is (ADR 11141 point 4).
//!   Where a dot differs, the page keeps its own numbers and is named.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_model::{Page, Pages};
use pdf_render::Medium;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::{Edits, Streams, flate_encode};
use pdf_syntax::{Lexer, Supplement, Token};

pub use super::digits::MOST_MOVE;
use super::digits::{lengthens, shorter, tolerance};
use super::eye::{Eye, different};
use super::painting::{Forms, Kind, read};
use super::programs::{IDENTITY, Matrix, then};
use super::uses::Uses;
use super::{DOTS, level, packed, size};
use crate::Budget;
use crate::json::Value;

/// The least a page's streams must save together, in bytes, for the page to be drawn twice and
/// compared. Under it the page keeps its numbers, and nothing is said: a line about it would be as
/// long as what it saves.
const LEAST: usize = 256;

/// How many times finer on each side a page is drawn where it seems to differ, the first of these
/// that is few enough dots.
const FINER: [u8; 2] = [4, 2];

/// A page that keeps its own numbers though shorter ones would have been smaller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// The page, counted from 1.
    pub page: usize,
    /// Why.
    pub why: String,
}

/// What shortening the numbers of a document's paths came to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shortened {
    /// How many numbers are written with fewer digits.
    pub numbers: usize,
    /// How many numbers the paths of the streams written anew have.
    pub of: usize,
    /// How many streams are written anew.
    pub streams: usize,
    /// How many bytes those took, packed again without loss where that is less than as stored.
    pub before: usize,
    /// How many they take now.
    pub after: usize,
    /// The pages that keep their numbers, and why.
    pub kept: Vec<Kept>,
}

impl Shortened {
    /// The lines a person reads.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![if self.numbers == 0 {
            "no number of a line or an area is written shorter".to_owned()
        } else {
            format!(
                "{} of {} numbers of lines and areas have fewer digits, {} becomes {}. No point \
                 moves by more than {MOST_MOVE} of a point on the page",
                self.numbers,
                self.of,
                size(self.before),
                size(self.after)
            )
        }];
        lines.extend(
            self.kept
                .iter()
                .map(|kept| format!("page {} keeps its own numbers: {}", kept.page, kept.why)),
        );
        lines
    }

    /// The same for the JSON report.
    pub(crate) fn to_json(&self) -> Value {
        let kept = self.kept.iter().map(|kept| {
            Value::Object(vec![
                ("page".to_owned(), Value::count(kept.page)),
                ("why".to_owned(), Value::text(&kept.why)),
            ])
        });
        Value::Object(vec![
            ("numbers_shortened".to_owned(), Value::count(self.numbers)),
            ("numbers".to_owned(), Value::count(self.of)),
            ("streams".to_owned(), Value::count(self.streams)),
            ("bytes_before".to_owned(), Value::count(self.before)),
            ("bytes_after".to_owned(), Value::count(self.after)),
            ("pages_kept".to_owned(), Value::Array(kept.collect())),
        ])
    }
}

/// The shorter streams of a document, in its own numbering, and what is said of them.
#[derive(Debug, Clone, Default)]
pub(crate) struct Shortening {
    /// The streams.
    pub(crate) edits: Edits,
    /// What is said.
    pub(crate) said: Shortened,
}

/// One path that may be shortened: where it is in its stream, and how far its numbers may be off
/// along each axis.
#[derive(Debug, Clone, Copy)]
struct Stretch {
    /// Its first byte.
    start: usize,
    /// The byte after its painting operator.
    end: usize,
    /// How far.
    within: [f64; 2],
}

/// A stream with shorter numbers.
struct Candidate {
    /// The new stream.
    object: Object,
    /// How many numbers changed, and how many its paths have.
    numbers: (usize, usize),
    /// What it took, and what it takes.
    bytes: (usize, usize),
}

/// What a page is made of, as far as its paths go.
struct Sheet {
    /// Which page it is, counted from 0.
    index: usize,
    /// The streams of its content and the forms it reaches.
    streams: BTreeSet<ObjectId>,
}

/// Something met in a content.
enum Met {
    /// A path that paints and does not clip, under this matrix.
    Path(usize, usize, Matrix),
    /// A form, enlarged so much at most.
    Form(ObjectId, f64),
}

/// Shortens the numbers of a document's paths. Nothing of `spared` is touched, which the rewrite
/// changes for another reason.
pub(crate) fn shorten(
    document: &Document,
    streams: Streams,
    budget: &Budget,
    spared: &Edits,
) -> Shortening {
    let pages = Pages::new(document);
    let every = pages.every();
    let mut walk = Walk {
        document,
        level: level(streams),
        facts: Forms::default(),
        uses: Uses::of(document),
        forms: BTreeMap::new(),
        largest: BTreeMap::new(),
        shared: BTreeMap::new(),
        found: BTreeMap::new(),
    };
    let mut said = Shortened::default();
    let sheets = walk.pages(&every, &mut said.kept);
    walk.forms();
    let mut found = walk.found;
    for id in spared.keys() {
        found.remove(id);
    }
    compare(document, &every, sheets, &mut found, budget, &mut said.kept);
    said.kept.sort_by_key(|kept| kept.page);
    let mut edits = Edits::new();
    for (id, candidate) in found {
        said.numbers = said.numbers.saturating_add(candidate.numbers.0);
        said.of = said.of.saturating_add(candidate.numbers.1);
        said.streams = said.streams.saturating_add(1);
        said.before = said.before.saturating_add(candidate.bytes.0);
        said.after = said.after.saturating_add(candidate.bytes.1);
        edits.insert(id, candidate.object);
    }
    Shortening { edits, said }
}

/// The reading of a document's pages and forms.
struct Walk<'a> {
    /// The document.
    document: &'a Document,
    /// How hard to pack.
    level: u32,
    /// What the forms hold, each read once.
    facts: Forms,
    /// What names each stream beside the pages.
    uses: Uses,
    /// The forms the pages reach, each with those it places and how much it enlarges them.
    forms: BTreeMap<ObjectId, Vec<(ObjectId, f64)>>,
    /// How much a page enlarges a form it places itself, at most.
    largest: BTreeMap<ObjectId, f64>,
    /// The streams several contents share: how many still have to be read, and the paths that every
    /// one read so far has whole, each at its least tolerance.
    shared: BTreeMap<ObjectId, (usize, Option<Vec<Stretch>>)>,
    /// The streams that became smaller.
    found: BTreeMap<ObjectId, Candidate>,
}

impl Walk<'_> {
    /// Reads every page, and shortens the streams of their contents.
    fn pages(&mut self, every: &[Option<Page>], kept: &mut Vec<Kept>) -> Vec<Sheet> {
        let mut walked = BTreeSet::new();
        for page in every.iter().flatten() {
            walked.extend(page.id);
            for id in parts_of(self.document, page).into_iter().flatten() {
                let uses = &mut self.shared.entry(id).or_insert((0, None)).0;
                *uses = uses.saturating_add(1);
            }
        }
        self.shared.retain(|_, (uses, _)| *uses > 1);
        let mut sheets = Vec::new();
        for (index, page) in every.iter().enumerate() {
            let Some(page) = page else {
                continue;
            };
            match self.page(page, &walked) {
                Ok(streams) => sheets.push(Sheet { index, streams }),
                Err(why) => {
                    kept.push(Kept {
                        page: index.saturating_add(1),
                        why,
                    });
                    // How large it would draw its forms is not known.
                    for id in named_by(self.document, &page.resources) {
                        self.places(id, f64::INFINITY);
                    }
                }
            }
        }
        self.reach(&walked);
        for sheet in &mut sheets {
            let mut waiting: Vec<ObjectId> = sheet.streams.iter().copied().collect();
            while let Some(id) = waiting.pop() {
                for (inner, _) in self.forms.get(&id).into_iter().flatten() {
                    if sheet.streams.insert(*inner) {
                        waiting.push(*inner);
                    }
                }
            }
        }
        sheets
    }

    /// Reads one page, and answers the streams and forms its own content is made of.
    ///
    /// # Errors
    ///
    /// Why the page keeps its numbers, as a person reads it.
    fn page(
        &mut self,
        page: &Page,
        walked: &BTreeSet<ObjectId>,
    ) -> Result<BTreeSet<ObjectId>, String> {
        let unread = || "part of its content cannot be read".to_owned();
        let (content, issues) = page.content_with_report(self.document);
        if !issues.is_empty() {
            return Err(unread());
        }
        let mut parts = Vec::new();
        let mut from = 0usize;
        for part in parts_of(self.document, page) {
            // A part that is no object of its own cannot be written anew.
            let id = part.ok_or_else(unread)?;
            let data = whole(self.document, id).ok_or_else(unread)?;
            let to = from.saturating_add(data.len());
            if content.get(from..to) != Some(&*data) {
                return Err(unread());
            }
            parts.push((id, from, to));
            // §7.7.3.3's Table 31: white space stands between two parts.
            from = to.saturating_add(1);
        }
        let unit = f64::from(page.user_unit);
        let mut stretches = Vec::new();
        let mut streams: BTreeSet<ObjectId> = parts.iter().map(|(id, _, _)| *id).collect();
        for met in self.met(&content, &page.resources) {
            match met {
                Met::Path(start, end, matrix) => {
                    if let Some(within) = tolerance(matrix, MOST_MOVE / unit) {
                        stretches.push(Stretch { start, end, within });
                    }
                }
                Met::Form(id, enlarged) => {
                    streams.insert(id);
                    self.places(id, enlarged * unit);
                }
            }
        }
        let mut rest = stretches.as_slice();
        for (id, from, to) in parts {
            // A path cut by the end of a part is in neither whole, and stays.
            let before = rest.partition_point(|one| one.start < from);
            let within = rest.partition_point(|one| one.start < to);
            let own: Vec<Stretch> = rest
                .get(before..within)
                .unwrap_or_default()
                .iter()
                .filter(|one| one.end <= to)
                .map(|one| Stretch {
                    start: one.start.saturating_sub(from),
                    end: one.end.saturating_sub(from),
                    ..*one
                })
                .collect();
            rest = rest.get(within..).unwrap_or_default();
            if self.uses.is_known(id, walked) {
                self.part(id, own);
            }
        }
        Ok(streams)
    }

    /// The paths of one part of one content: shortened at once where no other content has the part,
    /// else when the last that has it was read.
    fn part(&mut self, id: ObjectId, own: Vec<Stretch>) {
        let paths = match self.shared.get_mut(&id) {
            None => own,
            Some((left, common)) => {
                let both = match common.take() {
                    None => own,
                    Some(common) => in_both(&common, &own),
                };
                *left = left.saturating_sub(1);
                if *left > 0 {
                    *common = Some(both);
                    return;
                }
                both
            }
        };
        self.try_with(id, &paths);
    }

    /// Notes that a page places a form, enlarged so much.
    fn places(&mut self, id: ObjectId, enlarged: f64) {
        let largest = self.largest.entry(id).or_insert(0.0);
        *largest = largest.max(enlarged);
    }

    /// Reads every form the pages reach for those it places.
    fn reach(&mut self, walked: &BTreeSet<ObjectId>) {
        let mut waiting: Vec<ObjectId> = self.largest.keys().copied().collect();
        while let Some(id) = waiting.pop() {
            if self.forms.contains_key(&id) {
                continue;
            }
            let mut places = Vec::new();
            if let Some((content, resources)) = self.form(id) {
                for met in self.met(&content, &resources) {
                    if let Met::Form(inner, enlarged) = met {
                        places.push((inner, enlarged));
                    }
                }
            }
            waiting.extend(places.iter().map(|(inner, _)| *inner));
            self.forms.insert(id, places);
        }
        let known: BTreeSet<ObjectId> = walked.iter().chain(self.forms.keys()).copied().collect();
        let unknown: Vec<ObjectId> = self
            .forms
            .keys()
            .copied()
            .filter(|id| !self.uses.is_known(*id, &known))
            .collect();
        for id in unknown {
            self.places(id, f64::INFINITY);
        }
        self.largest = largest_of(&self.largest, &self.forms);
    }

    /// Shortens the forms, each by how large it stands where it stands largest.
    fn forms(&mut self) {
        let largest = std::mem::take(&mut self.largest);
        for (id, enlarged) in largest {
            if enlarged <= 0.0 || !enlarged.is_finite() {
                continue;
            }
            let Some((content, resources)) = self.form(id) else {
                continue;
            };
            let paths: Vec<Stretch> = self
                .met(&content, &resources)
                .into_iter()
                .filter_map(|met| match met {
                    Met::Path(start, end, matrix) => Some(Stretch {
                        start,
                        end,
                        within: tolerance(matrix, MOST_MOVE / enlarged)?,
                    }),
                    Met::Form(..) => None,
                })
                .collect();
            self.try_with(id, &paths);
        }
    }

    /// A form's content and what answers its names, where it can be read whole.
    fn form(&self, id: ObjectId) -> Option<(Arc<[u8]>, Dictionary)> {
        let content = whole(self.document, id)?;
        let form = self.document.get(id);
        let own = self.document.get_key(&form.as_stream()?.dict, "Resources");
        // A form without resources that places others is one `Uses` answers for none about, so
        // nothing is lost by looking its names up nowhere.
        Some((content, own.as_dict().cloned().unwrap_or_default()))
    }

    /// The paths and the forms of one content, in order. After a matrix that cannot be read,
    /// nothing is known of how large anything stands.
    fn met(&mut self, content: &[u8], resources: &Dictionary) -> Vec<Met> {
        let painting = read(self.document, content, resources, &mut self.facts);
        let mut met = Vec::new();
        let mut matrix = Some(IDENTITY);
        let mut saved = Vec::new();
        for item in &painting.items {
            match item.kind {
                Kind::Save => saved.push(matrix),
                Kind::Restore => matrix = saved.pop().unwrap_or(matrix),
                Kind::Matrix(stated) => {
                    let is_whole = content
                        .get(item.start..item.operator)
                        .is_some_and(|operands| counted(operands) == 6);
                    matrix = matrix.filter(|_| is_whole).map(|now| then(stated, now));
                }
                Kind::Path {
                    paints: true,
                    clips: false,
                    ..
                } => {
                    if let Some(matrix) = matrix {
                        met.push(Met::Path(item.start, item.end, matrix));
                    }
                }
                Kind::Form | Kind::Mixed => {
                    if let Some((id, own)) = self.placed(content, item.start, resources) {
                        let enlarged = matrix
                            .zip(own)
                            .map_or(f64::INFINITY, |(matrix, own)| lengthens(then(own, matrix)));
                        met.push(Met::Form(id, enlarged));
                    }
                }
                Kind::Other if content.get(item.operator..item.end) == Some(b"cm") => {
                    matrix = None;
                }
                _ => {}
            }
        }
        met
    }

    /// The form whose name stands at `at`, with its `/Matrix`, `None` where that is none.
    fn placed(
        &self,
        content: &[u8],
        at: usize,
        resources: &Dictionary,
    ) -> Option<(ObjectId, Option<Matrix>)> {
        let Some(Token::Name(name)) = Lexer::new(content.get(at..)?).next_token() else {
            return None;
        };
        let entries = self.document.get_key(resources, "XObject");
        let stated = entries.as_dict()?.get_by_name(&Name::new(name))?;
        let id = self.document.place_of(stated.as_reference()?).0;
        let form = self.document.get(id);
        let own = self.document.get_key(&form.as_stream()?.dict, "Matrix");
        if own.is_null() {
            return Some((id, Some(IDENTITY)));
        }
        let entries: Option<Vec<f64>> = own.as_array().and_then(|entries| {
            entries
                .iter()
                .map(|entry| self.document.resolve(entry).as_number())
                .collect()
        });
        Some((id, entries.and_then(|entries| entries.try_into().ok())))
    }

    /// Writes a stream with these paths shortened, and keeps it where that is smaller.
    fn try_with(&mut self, id: ObjectId, paths: &[Stretch]) {
        if let Some(candidate) = self.candidate(id, paths) {
            self.found.insert(id, candidate);
        }
    }

    /// A stream with these paths shortened, where that is smaller.
    fn candidate(&self, id: ObjectId, paths: &[Stretch]) -> Option<Candidate> {
        if paths.is_empty() {
            return None;
        }
        let object = self.document.get(id);
        let stream = object.as_stream()?;
        let content = whole(self.document, id)?;
        let (written, numbers) = rewritten(&content, paths);
        if numbers.0 == 0 {
            return None;
        }
        // The one does not wait for the other, and on a page of a million lines they are ten
        // seconds of the twelve this takes (ADR 11601).
        let (packed_now, before) = rayon::join(
            || flate_encode(&written, self.level),
            || packed(&content, self.level).min(stream.data.len()),
        );
        let packed_now = packed_now?;
        if packed_now.len() >= before {
            return None;
        }
        let mut dict = Dictionary::new();
        for (key, value) in stream.dict.iter() {
            // `/DL` is how many bytes the filters give (Table 5), and those are fewer now.
            if !matches!(
                key.as_bytes(),
                b"Filter" | b"DecodeParms" | b"Length" | b"DL"
            ) {
                dict.insert(key.clone(), value.clone());
            }
        }
        dict.insert(
            Name::new(&b"Filter"[..]),
            Object::Name(Name::new(&b"FlateDecode"[..])),
        );
        dict.insert(
            Name::new(&b"Length"[..]),
            Object::Integer(i64::try_from(packed_now.len()).ok()?),
        );
        Some(Candidate {
            numbers,
            bytes: (before, packed_now.len()),
            object: Object::Stream(Arc::new(Stream {
                dict,
                data: packed_now.into(),
                decryption_failed: false,
            })),
        })
    }
}

/// Compares every page that has a shorter stream with the page as it was, and takes the streams of
/// one that looks different out again. A page that shares such a stream is then looked at anew,
/// since what it would be is no longer what was compared.
fn compare(
    document: &Document,
    every: &[Option<Page>],
    mut sheets: Vec<Sheet>,
    found: &mut BTreeMap<ObjectId, Candidate>,
    budget: &Budget,
    kept: &mut Vec<Kept>,
) {
    let mut least = BTreeSet::new();
    for sheet in &sheets {
        let own = || sheet.streams.iter().filter(|id| found.contains_key(id));
        let saved = own()
            .filter_map(|id| found.get(id))
            .map(|one| one.bytes.0.saturating_sub(one.bytes.1))
            .fold(0, usize::saturating_add);
        if saved < LEAST {
            least.extend(own().copied());
        }
    }
    found.retain(|id, _| !least.contains(id));
    let as_it_was = Eye::on(document, DOTS, budget);
    // Whatever of `kept` the reading said already is not said twice.
    let mut named: BTreeSet<usize> = BTreeSet::new();
    loop {
        sheets.retain(|sheet| sheet.streams.iter().any(|id| found.contains_key(id)));
        if sheets.is_empty() {
            return;
        }
        let edits: Edits = found
            .iter()
            .map(|(id, candidate)| (*id, candidate.object.clone()))
            .collect();
        let shorter = document.supplemented(Some(Arc::new(Supplement::over(
            document.supplement().map(Arc::as_ref),
            edits,
        ))));
        let as_it_is = Eye::on(&shorter, DOTS, budget);
        let mut dropped: BTreeSet<ObjectId> = BTreeSet::new();
        for sheet in &sheets {
            let Some(page) = every.get(sheet.index).and_then(Option::as_ref) else {
                continue;
            };
            if let Err(why) = looks_the_same(&as_it_was, &as_it_is, page) {
                dropped.extend(sheet.streams.iter().filter(|id| found.contains_key(id)));
                if named.insert(sheet.index) {
                    kept.push(Kept {
                        page: sheet.index.saturating_add(1),
                        why,
                    });
                }
            }
        }
        if dropped.is_empty() {
            return;
        }
        found.retain(|id, _| !dropped.contains(id));
        // What shares nothing with a page that was dropped was compared as it will be.
        sheets.retain(|sheet| sheet.streams.iter().any(|id| dropped.contains(id)));
    }
}

/// Whether a page looks the same in both documents, by the bound a drawn page has: at 200 dots an
/// inch no dot moves by more than [`super::MOST_DIFFERENCE`].
///
/// # Errors
///
/// How it differs, or why nobody can say.
fn looks_the_same(before: &Eye<'_>, after: &Eye<'_>, page: &Page) -> Result<(), String> {
    let mut bare = page.clone();
    // Notes and fields have appearances of their own, of which nothing changes.
    bare.dict.remove("Annots");
    let (was, _, missing) = before.look(&bare, Medium::PAGE_ONLY)?;
    if let Some(missing) = missing {
        return Err(format!("this reader does not draw all of it: {missing}"));
    }
    let (is, _, _) = after.look(&bare, Medium::PAGE_ONLY)?;
    let differ = match different(&was, &is) {
        Some(0) => return Ok(()),
        differ => differ,
    };
    drop((was, is));
    // What differs may be the drawing and not the page, so it is looked at more finely.
    for times in FINER {
        if let (Some(was), Some(is)) = (
            before.look_finely(&bare, times),
            after.look_finely(&bare, times),
        ) {
            if different(&was, &is) == Some(0) {
                return Ok(());
            }
            break;
        }
    }
    Err(match differ {
        Some(1) => "with shorter ones 1 dot differs".to_owned(),
        Some(dots) => format!("with shorter ones {dots} dots differ"),
        None => "with shorter ones it has another size".to_owned(),
    })
}

/// How much each form is enlarged at most: by a page that places it, or by the forms around it. One
/// that is placed within itself, at any depth, has no largest.
fn largest_of(
    by_pages: &BTreeMap<ObjectId, f64>,
    forms: &BTreeMap<ObjectId, Vec<(ObjectId, f64)>>,
) -> BTreeMap<ObjectId, f64> {
    let mut around: BTreeMap<ObjectId, usize> = forms.keys().map(|id| (*id, 0)).collect();
    for (inner, _) in forms.values().flatten() {
        let count = around.entry(*inner).or_insert(0);
        *count = count.saturating_add(1);
    }
    let mut largest: BTreeMap<ObjectId, f64> = around
        .keys()
        .map(|id| (*id, by_pages.get(id).copied().unwrap_or(0.0)))
        .collect();
    let mut ready: Vec<ObjectId> = around
        .iter()
        .filter(|(_, count)| **count == 0)
        .map(|(id, _)| *id)
        .collect();
    while let Some(id) = ready.pop() {
        around.remove(&id);
        let outer = largest.get(&id).copied().unwrap_or(f64::INFINITY);
        for (inner, enlarged) in forms.get(&id).into_iter().flatten() {
            // Nothing is not enlarged by an unknown amount: it stays nothing.
            let through = if *enlarged > 0.0 {
                outer * enlarged
            } else {
                0.0
            };
            if let Some(held) = largest.get_mut(inner) {
                *held = held.max(through);
            }
            if let Some(count) = around.get_mut(inner) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    ready.push(*inner);
                }
            }
        }
    }
    // What is left is in a circle, or beneath one.
    for id in around.keys() {
        largest.insert(*id, f64::INFINITY);
    }
    largest
}

/// The paths two readings of one stream both have, each at the lesser of its tolerances.
fn in_both(one: &[Stretch], other: &[Stretch]) -> Vec<Stretch> {
    let mut both = Vec::new();
    let mut other = other.iter().peekable();
    for path in one {
        while other.next_if(|next| next.start < path.start).is_some() {}
        if let Some(same) = other.next_if(|next| (next.start, next.end) == (path.start, path.end)) {
            both.push(Stretch {
                within: [
                    path.within[0].min(same.within[0]),
                    path.within[1].min(same.within[1]),
                ],
                ..*path
            });
        }
    }
    both
}

/// A content with these paths' numbers shorter, and how many are, of how many.
fn rewritten(content: &[u8], paths: &[Stretch]) -> (Vec<u8>, (usize, usize)) {
    let mut out = Vec::with_capacity(content.len());
    let (mut copied, mut changed, mut all) = (0usize, 0usize, 0usize);
    for path in paths {
        let Some(shorter) = shorter(content, (path.start, path.end), path.within) else {
            continue;
        };
        all = all.saturating_add(shorter.of);
        changed = changed.saturating_add(shorter.numbers.len());
        for (at, length, text) in shorter.numbers {
            out.extend_from_slice(content.get(copied..at).unwrap_or_default());
            // A sign may have been all that stood between this number and the last.
            if out
                .last()
                .is_some_and(|last| last.is_ascii_digit() || *last == b'.')
            {
                out.push(b' ');
            }
            out.extend_from_slice(text.as_bytes());
            copied = at.saturating_add(length);
        }
    }
    out.extend_from_slice(content.get(copied..).unwrap_or_default());
    (out, (changed, all))
}

/// The parts of a page's content, in order; `None` for one that is no object of its own.
fn parts_of(document: &Document, page: &Page) -> Vec<Option<ObjectId>> {
    let place = |value: &Object| value.as_reference().map(|id| document.place_of(id).0);
    let Some(stated) = page.dict.get("Contents") else {
        return Vec::new();
    };
    match document.resolve(stated).as_array() {
        Some(parts) => parts.iter().map(place).collect(),
        None => vec![place(stated)],
    }
}

/// The external objects a resource dictionary names.
fn named_by(document: &Document, resources: &Dictionary) -> Vec<ObjectId> {
    let entries = document.get_key(resources, "XObject");
    let is_form = |id: &ObjectId| {
        document.get(*id).as_stream().is_some_and(|stream| {
            let kind = document.get_key(&stream.dict, "Subtype");
            kind.as_name().map(Name::as_bytes) == Some(b"Form")
        })
    };
    entries
        .as_dict()
        .into_iter()
        .flat_map(Dictionary::iter)
        .filter_map(|(_, value)| value.as_reference())
        .map(|id| document.place_of(id).0)
        .filter(is_form)
        .collect()
}

/// A stream of this file decoded, where all of it can be.
fn whole(document: &Document, id: ObjectId) -> Option<Arc<[u8]>> {
    let object = document.get(id);
    let stream = object.as_stream()?;
    if stream.decryption_failed || document.is_external(stream) {
        return None;
    }
    let decoded = document.decoded_stream_data_reported(stream).ok()?;
    decoded.damage.is_none().then_some(decoded.data)
}

/// How many operands there are.
fn counted(operands: &[u8]) -> usize {
    let mut lexer = Lexer::new(operands);
    std::iter::from_fn(|| lexer.next_token().map(|_| ())).count()
}
