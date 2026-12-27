//! Which placement of a picture the reader is certain to see whole once the page is redacted, and
//! what the report names because nobody is (ISO 32000-2 §12.5.6.23, ADR 10538).
//!
//! §12.5.6.23 asks a processor to "remove all traces of the specified content". An object the page
//! draws at a placement the region missed keeps, for that placement, what the region covers at
//! another ([`super::placements`]), so the written file holds what was marked. That is no trace only
//! where the reader sees the same content on the page anyway; everywhere else the report names it.
//!
//! **What is kept is named unless every line of this list holds**, so a way of hiding that nobody
//! thought of is named and not passed over: a warning too many costs its reader a line, and one too
//! few leaves in the file what somebody marked.
//!
//! 1. It is a picture. A form is named always: what its stream draws invisibly, hides on a layer,
//!    clips away or paints over itself has as many answers as there are operators.
//! 2. The picture's dictionary states nothing but [`PLAIN_IMAGE`], and its samples are colours of
//!    `DeviceGray` or `DeviceRGB` with no default space standing for either (§8.6.5.6): no mask, no
//!    stencil, no `/Decode`, palette, tint transform or profile that may give every sample one colour.
//! 3. Every stream between it and the page is a form that states nothing but [`PLAIN_FORM`]: no
//!    group, no layer, no mask's group and no pattern's cell; and no layer's marked-content sequence
//!    is open.
//! 4. It is painted opaque under `Normal`, with no soft mask and no overprint, and no graphics
//!    state dictionary in force stated an entry the walk does not read.
//! 5. It lies upright, all of it on the page and inside a clip that is one rectangle.
//! 6. It is drawn no smaller than where it was cut.
//! 7. Nothing painted after it, and no annotation of the page, comes within [`APART`] of it.
//!
//! A tiling pattern's cell that stays because tiles clear of the region show it (ADR 9964) is held
//! to lines 3, 4, 5 and 7 at one of those tiles. A Type 3 glyph's description stays with its font
//! when its code goes, and is named where no code clear of the region shows it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use pdf_model::content::base_transform;
use pdf_render::Transform;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::forms::Slot;
use super::{
    AppliedPage, Codes, ImageClear, Role, Walk, certain, cleared_cells, map_box, stated, undrawn,
};

/// The entries of an image's dictionary (Table 87) that leave all of its samples to be seen.
const PLAIN_IMAGE: [&[u8]; 14] = [
    b"Type",
    b"Subtype",
    b"Width",
    b"Height",
    b"ColorSpace",
    b"BitsPerComponent",
    b"Intent",
    b"Interpolate",
    b"Name",
    b"Filter",
    b"DecodeParms",
    b"Length",
    b"StructParent",
    b"ID",
];

/// The entries of a form's dictionary (Table 93) that leave what it draws to be seen.
const PLAIN_FORM: [&[u8]; 15] = [
    b"Type",
    b"Subtype",
    b"FormType",
    b"BBox",
    b"Matrix",
    b"Resources",
    b"Metadata",
    b"PieceInfo",
    b"LastModified",
    b"StructParent",
    b"StructParents",
    b"Name",
    b"Filter",
    b"DecodeParms",
    b"Length",
];

/// The entries of a graphics state parameter dictionary (Table 57) the walk reads, or that change
/// nothing an opaque picture shows.
const PLAIN_STATE: [&[u8]; 20] = [
    b"Type", b"LW", b"LC", b"LJ", b"ML", b"D", b"RI", b"Font", b"FL", b"SM", b"SA", b"CA", b"ca",
    b"BM", b"SMask", b"OP", b"op", b"OPM", b"AIS", b"TK",
];

/// How far apart two boxes lie at least, in units of the page, for the marks in one not to reach
/// the other: a line of width 0 is a device pixel wide, whatever the device.
const APART: f32 = 1.0;

/// How much smaller than a placement that was cut one may be drawn and still show as much: the
/// rounding of two transforms' lengths.
const AS_LARGE: f32 = 0.999;

/// The most placements of a page followed at once. One past it is not certain to be seen.
const MAX_FOLLOWED: usize = 64;

/// One way a picture is written: its object, and which of its copies or the object itself.
type Version = (ObjectId, Option<usize>);

/// A placement every mark so far leaves certain to be seen whole.
struct Followed {
    version: Version,
    /// The box it fills, in the display list's space.
    area: [f32; 4],
    /// How long its two sides are drawn.
    sides: [f32; 2],
}

/// What a walk knows of the placements it may leave unnamed.
#[derive(Default)]
pub(super) struct Kept {
    followed: Vec<Followed>,
    /// How many of the streams open now state something [`PLAIN_FORM`] does not hold.
    hiding: usize,
    /// The longest each side of a picture was drawn where the region took some of it.
    cut: HashMap<ObjectId, [f32; 2]>,
    /// Each tiling pattern whose cell stays as it was though its marks meet a region, once for each
    /// time marks painted in it did.
    cells: Vec<ObjectId>,
    /// Each code of a Type 3 font the removal took, whose description stays with the font, and each
    /// shown clear of every region.
    glyphs_taken: BTreeSet<Glyph>,
    glyphs_shown: HashSet<Glyph>,
}

/// A code of a Type 3 font, the font by its object where it is one.
type Glyph = (Option<ObjectId>, u8);

/// What one page's removal leaves in the file though a region covers it, beside the objects whose
/// producer's versions stay ([`super::Names::missed_images`]).
#[derive(Default)]
pub(super) struct Left {
    /// Each image a copy of which may hold what the region took of it at another placement.
    images: HashSet<ObjectId>,
    /// Each tiling pattern whose cell no tile clear of the regions is certain to show.
    cells: BTreeSet<ObjectId>,
    /// Each Type 3 font with a description only the removed codes drew, and how many of them.
    glyphs: BTreeMap<Option<ObjectId>, usize>,
}

/// Whether a dictionary states no key but `plain`'s.
fn states_only(dict: &Dictionary, plain: &[&[u8]]) -> bool {
    dict.iter().all(|(key, _)| plain.contains(&key.as_bytes()))
}

/// Whether two boxes lie [`APART`]: false of any box with a side that is no number.
fn apart(one: [f32; 4], other: [f32; 4]) -> bool {
    one[2] + APART <= other[0]
        || other[2] + APART <= one[0]
        || one[3] + APART <= other[1]
        || other[3] + APART <= one[1]
}

/// The lengths `placement` draws the unit square's two sides at.
fn sides(placement: Transform) -> [f32; 2] {
    [
        placement.a.hypot(placement.b),
        placement.c.hypot(placement.d),
    ]
}

/// Whether a graphics state parameter dictionary states an entry the walk does not read.
pub(super) fn states_more(state: &Dictionary) -> bool {
    !states_only(state, &PLAIN_STATE)
}

impl Walk<'_> {
    /// Counts a form now entered, and answers what [`Self::leave_form`] takes: 1 where it may hide
    /// what it draws. `is_mask` is whether it is a soft mask's group, which paints nothing itself.
    pub(super) fn enter_form(&mut self, form: &Dictionary, is_mask: bool) -> usize {
        let hides = usize::from(is_mask || !states_only(form, &PLAIN_FORM));
        self.kept.hiding = self.kept.hiding.saturating_add(hides);
        hides
    }

    /// Ends what [`Self::enter_form`] began.
    pub(super) fn leave_form(&mut self, hides: usize) {
        self.kept.hiding = self.kept.hiding.saturating_sub(hides);
    }

    /// Forgets each placement followed that a mark inside `area` may cover, `None` being a mark
    /// anywhere on the page. `area` may state too much and never too little.
    pub(super) fn painted_over(&mut self, area: Option<[f32; 4]>) {
        if self.kept.followed.is_empty() {
            return;
        }
        let Some(area) = area else {
            self.kept.followed.clear();
            return;
        };
        let area = self
            .graphics
            .clip
            .map_or(area, |clip| certain::shared(area, clip));
        self.kept
            .followed
            .retain(|followed| apart(followed.area, area));
    }

    /// Forgets each placement followed that the outline of a code marked in the box `marks` may
    /// cover. An outline is the font program's own and may pass the box its metrics give it, so
    /// the box is taken three times as wide and as high; and a stroked one as far again as its line.
    pub(super) fn code_painted_over(&mut self, marks: [f32; 4]) {
        if self.kept.followed.is_empty() {
            return;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a line width carried into device space is a page coordinate, inside f32"
        )]
        let line = (self.graphics.stroke_reach().abs() * super::mapping(self.ctm).norm()) as f32;
        let (width, height) = (marks[2] - marks[0] + line, marks[3] - marks[1] + line);
        self.painted_over(Some([
            marks[0] - width,
            marks[1] - height,
            marks[2] + width,
            marks[3] + height,
        ]));
    }

    /// Follows the placement of the picture `dict` just painted as `version`, `is_cut` where the
    /// region took some of it, if the module's list holds for it so far.
    pub(super) fn picture_painted(&mut self, version: Version, dict: &Dictionary, is_cut: bool) {
        let sides = sides(self.ctm);
        if is_cut {
            let longest = self.kept.cut.entry(version.0).or_insert([0.0; 2]);
            *longest = [longest[0].max(sides[0]), longest[1].max(sides[1])];
        }
        // Only a picture written in more than one way leaves anything to be named.
        if !self.plan.images.contains_key(&version.0)
            || self.kept.followed.len() >= MAX_FOLLOWED
            || !self.is_plain_picture(dict)
        {
            return;
        }
        if let Some(area) = self.shown_whole(Some([0.0, 0.0, 1.0, 1.0]), self.ctm) {
            self.kept.followed.push(Followed {
                version,
                area,
                sides,
            });
        }
    }

    /// Notes that the cell of the pattern `entry` stays though its marks meet a region, because
    /// tiles clear of every region show them, in the boxes `shown`; and follows those tiles by lines
    /// 3, 4, 5 and 7 of the module's list, which say of a tile what they say of a picture.
    pub(super) fn cell_kept(&mut self, entry: &Object, shown: &[[f32; 4]]) {
        let Some(id) = entry.as_reference() else {
            return;
        };
        let version = (id, Some(self.kept.cells.len()));
        self.kept.cells.push(id);
        if self.graphics.stroking_alpha < 1.0 || self.graphics.stroke_overprint {
            return;
        }
        for there in shown {
            if self.kept.followed.len() < MAX_FOLLOWED
                && let Some(area) = self.shown_whole(Some(*there), Transform::IDENTITY)
            {
                self.kept.followed.push(Followed {
                    version,
                    area,
                    sides: [0.0; 2],
                });
            }
        }
    }

    /// Notes that a code of a Type 3 font was shown, `is_taken` where the region took it: a glyph's
    /// description is a stream of marks (§9.6.4) that no removal rewrites.
    pub(super) fn glyph_drawn(&mut self, codes: &Codes, code: &[u8], is_taken: bool) {
        let (Codes::Type3(marks), Some(byte)) = (codes, code.first()) else {
            return;
        };
        let glyph = (self.font, *byte);
        if !is_taken {
            // A font without an object of its own is not known again by a name.
            if self.font.is_some() {
                self.kept.glyphs_shown.insert(glyph);
            }
        } else if !self.kept.glyphs_taken.contains(&glyph)
            && marks.font.glyph(self.document, u32::from(*byte)).is_some()
        {
            self.kept.glyphs_taken.insert(glyph);
        }
    }

    /// Lines 1 and 2 of the module's list.
    fn is_plain_picture(&self, dict: &Dictionary) -> bool {
        let filters = self.document.get_key(dict, "Filter");
        let is_jpx = |filter: &Object| {
            let filter = self.document.resolve(filter);
            filter.as_name().map(Name::as_bytes) == Some(&b"JPXDecode"[..])
        };
        // A codestream states a colour space, a palette and an opacity of its own (§7.4.9).
        if !states_only(dict, &PLAIN_IMAGE)
            || is_jpx(&filters)
            || filters
                .as_array()
                .is_some_and(|filters| filters.iter().any(is_jpx))
        {
            return false;
        }
        let space = self.document.get_key(dict, "ColorSpace");
        let default = match space.as_name().map(Name::as_bytes) {
            Some(b"DeviceGray") => "DefaultGray",
            Some(b"DeviceRGB") => "DefaultRGB",
            _ => return false,
        };
        let named = self.document.get_key(&self.resources, "ColorSpace");
        named
            .as_dict()
            .is_none_or(|named| named.get(default).is_none())
    }

    /// The box `bounds` fills, stated in the space `transform` maps to the display list's, where
    /// lines 3 to 5 of the module's list hold for it.
    fn shown_whole(&self, bounds: Option<[f32; 4]>, transform: Transform) -> Option<[f32; 4]> {
        let graphics = &self.graphics;
        if self.in_cell
            || self.kept.hiding > 0
            || self.sequences.iter().any(|open| open.is_optional)
            || graphics.fill_alpha < 1.0
            || graphics.blend.is_some()
            || graphics.fill_overprint
            || graphics.is_partly_read
        {
            return None;
        }
        let area = certain::placed(bounds?, transform)?;
        let is_area =
            area[0] < area[2] && area[1] < area[3] && area.iter().all(|at| at.is_finite());
        let seen = self.on_the_page(vec![area], graphics.fill_alpha);
        (is_area && seen.iter().any(|seen| certain::shows(*seen, area))).then_some(area)
    }

    /// Ends the page: what its annotations draw is over its content (§12.5.5), and a picture drawn
    /// smaller than where it was cut shows less of what was cut. What is still followed is certain.
    fn certain_versions(&mut self) -> HashSet<Version> {
        let base = base_transform(self.page);
        let annotations = pdf_model::page_annots(self.document, &self.page.dict);
        for annotation in annotations.as_array().unwrap_or_default() {
            let annotation = self.document.resolve(annotation);
            let Some(annotation) = annotation.as_dict() else {
                continue;
            };
            let subtype = self.document.get_key(annotation, "Subtype");
            if subtype.as_name().map(Name::as_bytes) == Some(&b"Redact"[..]) {
                // It goes with its region, and leaves on the page the form its /RO names, whose
                // extent is that form's own.
                if annotation.get("RO").is_some() {
                    self.painted_over(None);
                }
                continue;
            }
            // Table 167's NoZoom and NoRotate place the appearance by the window and not the page.
            let flags = self.document.integer_key(annotation, "F").unwrap_or(0);
            let rect = stated::leading_box(self.document, annotation, "Rect")
                .filter(|_| flags & 0b1_1000 == 0)
                .map(|[x0, y0, x1, y1]| {
                    map_box(base, [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)])
                });
            self.annotation_over(rect);
        }
        let followed = std::mem::take(&mut self.kept.followed);
        followed
            .into_iter()
            .filter(|followed| {
                let cut = self.kept.cut.get(&followed.version.0);
                cut.is_none_or(|cut| {
                    followed.sides[0] >= cut[0] * AS_LARGE && followed.sides[1] >= cut[1] * AS_LARGE
                })
            })
            .map(|followed| followed.version)
            .collect()
    }

    /// [`Self::painted_over`] by an annotation, which no clip of the page's content narrows.
    fn annotation_over(&mut self, rect: Option<[f32; 4]>) {
        match rect {
            Some(rect) => self
                .kept
                .followed
                .retain(|followed| apart(followed.area, rect)),
            None => self.kept.followed.clear(),
        }
    }

    /// Settles, once the page is walked under its own plan, which pictures it kept are certain to be
    /// seen, and which written copies hold what the region took at another placement.
    ///
    /// # Errors
    ///
    /// The refusal of [`Walk::charge_samples`].
    pub(super) fn settle_kept(&mut self) -> Result<(), String> {
        let certain = self.certain_versions();
        for (id, is_certain) in &mut self.missed_images {
            // Only as a picture: a mask's samples are nothing a reader sees.
            *is_certain = certain.contains(&(*id, None));
        }
        self.keep_what_is_drawn_unread();
        for (at, id) in self.kept.cells.iter().enumerate() {
            if !certain.contains(&(*id, Some(at))) {
                self.left.cells.insert(*id);
            }
        }
        for glyph in &self.kept.glyphs_taken {
            // A font only the region used is named whole (`kept_fonts_phrase`).
            let is_named = glyph
                .0
                .is_some_and(|font| !self.fonts_outside.contains(&font));
            if !is_named && !self.kept.glyphs_shown.contains(glyph) {
                let count = self.left.glyphs.entry(glyph.0).or_insert(0);
                *count = count.saturating_add(1);
            }
        }
        self.copies_hold_more(&certain)
    }

    /// Which images, each of whose written versions lost something, hold in one that is not certain
    /// to be seen what another lost and no certain one shows.
    fn copies_hold_more(&mut self, certain: &HashSet<Version>) -> Result<(), String> {
        // By the object cleared, a mask's own too: each version by the picture it is of.
        let mut versions: HashMap<ObjectId, HashMap<Version, usize>> = HashMap::new();
        let mut reached: HashMap<ObjectId, usize> = HashMap::new();
        for placement in &self.seen.images {
            let at = reached.entry(placement.id).or_insert(0);
            let slot = self
                .plan
                .images
                .get(&placement.id)
                .and_then(|slots| slots.get(*at));
            *at = at.saturating_add(1);
            let copy = match slot {
                Some(Slot::Copy(copy)) => Some(*copy),
                _ => None,
            };
            for index in placement.clears.clone().into_iter().flatten() {
                if let Some(clear) = self.clears.get(index) {
                    versions
                        .entry(clear.image_id)
                        .or_default()
                        .entry((placement.id, copy))
                        .or_insert(index);
                }
            }
        }
        for (id, versions) in versions {
            // Where the original stays, the word on it says all there is to say.
            if versions.len() < 2 || self.missed_images.contains_key(&id) {
                continue;
            }
            let cleared: Vec<(bool, usize)> = versions
                .into_iter()
                .map(|(version, index)| (certain.contains(&version), index))
                .collect();
            for (_, index) in &cleared {
                let work = self.clears.get(*index).map_or(0, super::clearing_work);
                self.charge_samples(work)?;
            }
            let clears = cleared.iter().filter_map(|(is_certain, index)| {
                let clear = self.clears.get(*index)?;
                Some((*is_certain && clear.role == Role::Picture, clear))
            });
            if holds_what_another_lost(clears) {
                self.left.images.insert(id);
            }
        }
        Ok(())
    }
}

/// Whether some sample one of `versions` lost is still in another, and in none that is certain to
/// be seen: each version is one object's clear, with whether the reader is certain to see it.
fn holds_what_another_lost<'c>(versions: impl Iterator<Item = (bool, &'c ImageClear)>) -> bool {
    // The samples some version lost, all lost, and all the certain ones lost.
    let mut any: Vec<u64> = Vec::new();
    let mut every: Vec<u64> = Vec::new();
    let mut every_certain: Vec<u64> = Vec::new();
    let mut is_first = true;
    for (is_certain, clear) in versions {
        let cells = clear.layout.width.saturating_mul(clear.layout.height);
        let mut lost = vec![0u64; cells.div_ceil(64)];
        cleared_cells(clear.layout, (clear.ctm, &clear.regions), |row, column| {
            let cell = row
                .saturating_mul(clear.layout.width)
                .saturating_add(column);
            if let Some(word) = lost.get_mut(cell / 64) {
                *word |= 1 << (cell % 64);
            }
        });
        if is_first {
            any = vec![0; lost.len()];
            every = vec![u64::MAX; lost.len()];
            every_certain.clone_from(&every);
            is_first = false;
        }
        for (at, lost) in lost.iter().enumerate() {
            if let Some(word) = any.get_mut(at) {
                *word |= lost;
            }
            if let Some(word) = every.get_mut(at) {
                *word &= lost;
            }
            if is_certain && let Some(word) = every_certain.get_mut(at) {
                *word &= lost;
            }
        }
    }
    any.iter()
        .zip(&every)
        .zip(&every_certain)
        .any(|((any, every), certain)| any & certain & !every != 0)
}

/// What the report says each page's removal left in the file: the page's number, and the sentence.
///
/// One of two things is said of an object, and neither where an edit took the producer's object's
/// place and every version of it lost the same: that the producer's object stays, by what draws it;
/// or that it is gone and one of its copies may hold what the region took at another placement.
pub(super) fn left_in_the_file(
    document: &pdf_syntax::Document,
    applied: &[AppliedPage],
    counts: &HashMap<u32, usize>,
) -> Vec<(usize, String)> {
    let versions = Versions::of(applied);
    let mut out = Vec::new();
    for page in applied {
        let mut say = |sentence: String| out.push((page.number, sentence));
        let mut images: Vec<ObjectId> = page.images.iter().map(|image| image.id).collect();
        images.sort_unstable_by_key(|id| id.number);
        images.dedup();
        for id in images {
            let named = format!("the image object {}", id.number);
            let missed = page.names.missed_images.get(&id).copied();
            if versions.is_replaced(id) {
                if page.names.left.images.contains(&id) || versions.differ_by_page(id) {
                    say(a_copy_holds(&named));
                }
            } else if missed != Some(true) {
                say(original_kept(&named, drawn_by(page, id, missed.is_some())));
            }
        }
        let mut forms: Vec<ObjectId> = page.forms.iter().map(|form| form.id).collect();
        forms.sort_unstable_by_key(|id| id.number);
        forms.dedup();
        for id in forms {
            let named = format!("the form object {}", id.number);
            let is_missed = page.names.missed_forms.contains(&id);
            if !versions.is_replaced(id) {
                say(original_kept(&named, drawn_by(page, id, is_missed)));
            } else if versions.differ(id) {
                say(a_copy_holds(&named));
            }
        }
        for id in &page.names.left.cells {
            say(format!(
                "§12.5.6.23: the tiling pattern object {} is written as the producer wrote it, what \
                 its cell draws under this page's region included, because the page draws the cell \
                 at other tiles too; none of them is certain to be seen",
                id.number
            ));
        }
        for (font, count) in &page.names.left.glyphs {
            let font = font.map_or_else(
                || "a Type 3 font written in the page's resources".to_owned(),
                |font| format!("the Type 3 font object {}", font.number),
            );
            say(format!(
                "§12.5.6.23 and §9.6.4: {count} glyph(s) of {font} drew only under this page's \
                 region, and their descriptions, which draw what was removed, are written as the \
                 producer wrote them"
            ));
        }
        for (named, is_replaced) in undrawn::kept(document, applied, page, counts) {
            say(if is_replaced {
                a_copy_holds(&named)
            } else {
                original_kept(&named, "something else in the document also draws")
            });
        }
    }
    out
}

/// What draws the producer's object where `page` draws a copy.
fn drawn_by(page: &AppliedPage, id: ObjectId, is_missed: bool) -> &'static str {
    if page.names.drawn_unread.contains(&id) {
        "a tiling pattern's cell or a Type 3 font on it also names"
    } else if is_missed {
        "another placement on it also draws"
    } else {
        "another page or appearance also draws"
    }
}

/// The sentence for an object the file holds as the producer wrote it.
fn original_kept(named: &str, by: &str) -> String {
    format!(
        "§12.5.6.23: {named} was cleared on this page as a copy of its own, and its original, which \
         {by}, is written as the producer wrote it, the content under this page's region included"
    )
}

/// The sentence for an object written in versions that lost different parts.
fn a_copy_holds(named: &str) -> String {
    format!(
        "§12.5.6.23: {named} was cleared differently where it is drawn more than once, and what this \
         page's region took of it at one placement may stay in the copy another draws, which is not \
         certain to be seen"
    )
}

/// The ways the applied pages write each image and form.
struct Versions<'a> {
    /// The objects some page's edit takes the place of.
    replaced: HashSet<ObjectId>,
    /// What each page writes of each object, page by page.
    written: HashMap<ObjectId, Vec<(usize, &'a [u8])>>,
}

impl<'a> Versions<'a> {
    fn of(applied: &'a [AppliedPage]) -> Self {
        let mut replaced = HashSet::new();
        let mut written: HashMap<ObjectId, Vec<(usize, &[u8])>> = HashMap::new();
        for page in applied {
            for image in &page.images {
                if !image.private {
                    replaced.insert(image.id);
                }
                let held = written.entry(image.id).or_default();
                held.push((page.number, &image.encoded));
            }
            for form in &page.forms {
                if !form.private {
                    replaced.insert(form.id);
                }
                let held = written.entry(form.id).or_default();
                held.push((page.number, &form.content));
            }
        }
        Self { replaced, written }
    }

    fn is_replaced(&self, id: ObjectId) -> bool {
        self.replaced.contains(&id)
    }

    /// Whether any two of an object's versions differ.
    fn differ(&self, id: ObjectId) -> bool {
        let held = self.written.get(&id).map_or(&[][..], Vec::as_slice);
        held.windows(2)
            .any(|pair| matches!(pair, [one, other] if one.1 != other.1))
    }

    /// Whether they do and more than one page writes them; one page's own are settled by its walk
    /// ([`Walk::settle_kept`]).
    fn differ_by_page(&self, id: ObjectId) -> bool {
        let held = self.written.get(&id).map_or(&[][..], Vec::as_slice);
        self.differ(id)
            && held
                .windows(2)
                .any(|pair| matches!(pair, [one, other] if one.0 != other.0))
    }
}
