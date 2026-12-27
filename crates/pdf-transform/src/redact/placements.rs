//! What each placement of an object a page draws more than once asks to be removed, ISO 32000-2
//! §8.9.5, §8.10.1, §8.7.4 and §12.5.6.23 (ADR 10450).
//!
//! §12.5.6.23 removes "all content identified by the redaction annotation" and names no other. An
//! object is stated once and shown at every placement, so an edit of the object is an edit of all
//! of them: written one way, the image, form or shading either keeps what the region covers at one
//! placement or loses at another what nobody marked. So every placement is given what it asks for,
//! and a placement the region missed keeps the producer's object.
//!
//! **A page is walked until it is settled.** A walk cannot know at one placement what a later one
//! asks, so it only notes what each asked ([`Seen`]), and [`Walk::plan`] decides from the notes how
//! each is written ([`Plan`]). The walk under that plan renames what draws a copy, which may edit a
//! form that had no edit, or edit two placements of one form differently; so its own notes are
//! planned again, and the page is written from the first walk whose notes give back the plan it ran
//! under. Each walk settles at least one more level of forms in forms, so a page that is not settled
//! in [`MAX_WALKS`] is refused by name.
//!
//! **What the walk does not enter counts as a placement it missed**: the cell of a tiling pattern
//! painted clear of every region, or repeated, and a Type 3 glyph's description, are streams this
//! removal does not rewrite, so an object they draw is kept as the producer wrote it for them. A
//! description that names it by the page's resources rather than its font's own is not read for it.
//! What is kept so is named in the report, by [`super::kept`].

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::ops::Range;

use pdf_render::Transform;
use pdf_render::geom::Point;
use pdf_syntax::object::{Object, ObjectId};

use super::forms::{self, Asked, Slot};
use super::located::{Asking, Key};
use super::{ImageClear, Walk, cleared_cells, contains, references_in};

/// The most times one page is walked: once to learn what its placements ask, once to write it, and
/// once more for each level of forms in forms that the copies of the level below divide.
pub(super) const MAX_WALKS: usize = 8;

/// How one shading or pattern is written at each placement that takes data of it, by [`bits`].
type LocatedSlots = HashMap<[u32; 6], Slot>;

/// How each placement of what a page draws more than once is written.
#[derive(Clone, Default, PartialEq)]
pub(super) struct Plan {
    /// Each placement of a form whose placements disagree, in the walk's order.
    pub(super) forms: HashMap<ObjectId, Vec<Slot>>,
    /// The same for an image.
    pub(super) images: HashMap<ObjectId, Vec<Slot>>,
    /// Each placement at which a shading or pattern loses data, where they differ or another
    /// placement keeps it. One not listed draws the producer's.
    pub(super) located: HashMap<Key, LocatedSlots>,
}

impl Plan {
    /// How the shading or pattern `key` is written at `placement`, where its placements differ.
    pub(super) fn located_at(&self, key: &Key, placement: Transform) -> Option<Slot> {
        self.located.get(key)?.get(&bits(placement)).copied()
    }
}

/// What one walk of a page noted of its placements.
#[derive(Default)]
pub(super) struct Seen {
    /// Every placement of a form that is an object, with what it asked.
    pub(super) forms: Vec<(ObjectId, Option<Asked>)>,
    /// Every placement of an image that is an object, with its clears among the walk's.
    pub(super) images: Vec<ImagePlacement>,
    /// Each shading or pattern some placement asked to lose data, with those placements.
    pub(super) asked: Vec<Asking>,
    /// The placements at which each was drawn clear of every region, by their bits.
    pub(super) drawn: HashMap<Key, HashSet<[u32; 6]>>,
    /// The objects streams the walk does not enter are known to draw.
    pub(super) drawn_unread: HashSet<ObjectId>,
}

/// One placement of an image.
pub(super) struct ImagePlacement {
    /// The image object drawn.
    pub(super) id: ObjectId,
    /// Its clears and its masks', or `None` where the region missed it.
    pub(super) clears: Option<Range<usize>>,
    /// Whether a tiling pattern's cell draws it, whose stream can name no copy.
    in_cell: bool,
}

/// A transform's six numbers by their bits, which a set can hold.
pub(super) fn bits(transform: Transform) -> [u32; 6] {
    [
        transform.a,
        transform.b,
        transform.c,
        transform.d,
        transform.e,
        transform.f,
    ]
    // The two zeroes are one place.
    .map(|value| if value == 0.0 { 0 } else { value.to_bits() })
}

/// What `clears`, one placement's, take of the picture and its masks: the samples, grid by grid.
///
/// Two placements of one answer share a copy, and the copy is cleared under both, so two different
/// sets of one hash lose more than they asked and never less. One set taken by different regions may
/// have two hashes, and is then written twice; a picture taken whole has one, whatever took it.
fn taken(clears: &[ImageClear]) -> u64 {
    let mut hasher = DefaultHasher::new();
    for clear in clears {
        clear.image_id.number.hash(&mut hasher);
        clear.fill.hash(&mut hasher);
        let square = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let square = square.map(|(x, y)| clear.ctm.apply(Point::new(x, y)));
        let is_whole = clear
            .regions
            .iter()
            .any(|region| square.iter().all(|corner| contains(*region, *corner)));
        is_whole.hash(&mut hasher);
        if is_whole {
            continue;
        }
        clear.split.hash(&mut hasher);
        cleared_cells(
            clear.written(),
            (clear.ctm, &clear.regions),
            |row, column| {
                (row, column).hash(&mut hasher);
            },
        );
    }
    hasher.finish()
}

impl Walk<'_> {
    /// Notes a placement of the image `id`, and answers how the plan has it written.
    pub(super) fn image_placed(&mut self, id: ObjectId, clears: Option<Range<usize>>) -> Slot {
        let reached = self.image_placements.entry(id).or_insert(0);
        let at = *reached;
        *reached = reached.saturating_add(1);
        self.seen.images.push(ImagePlacement {
            id,
            clears,
            in_cell: self.in_cell,
        });
        let planned = self.plan.images.get(&id).and_then(|slots| slots.get(at));
        planned.copied().unwrap_or(Slot::Original)
    }

    /// Notes what a stream the walk does not enter draws: every object its own `/Resources` reach.
    pub(super) fn drawn_unread(&mut self, stream: &Object) {
        let object = self.document.resolve(stream);
        let dict = match &object {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => return,
        };
        let mut waiting = Vec::new();
        if let Some(resources) = dict.get("Resources") {
            references_in(resources, &mut waiting, 0);
        }
        while let Some(id) = waiting.pop() {
            if self.seen.drawn_unread.insert(id) {
                references_in(&self.document.get(id), &mut waiting, 0);
            }
        }
    }

    /// How the page's placements are to be written, from what this walk noted of them.
    ///
    /// # Errors
    ///
    /// A refusal by name where the copies would pass [`forms::MAX_COPIES`], or where a shading's
    /// data cannot be read.
    pub(super) fn plan(&mut self) -> Result<Plan, String> {
        // A cell cleared in place was read; any other pattern's may show it elsewhere.
        let unread: Vec<ObjectId> = self
            .cells_shown
            .keys()
            .filter(|id| !self.cells_cleared.contains(id))
            .copied()
            .collect();
        for id in unread {
            self.drawn_unread(&Object::Reference(id));
        }
        let unread = &self.seen.drawn_unread;
        Ok(Plan {
            forms: forms::split(&self.seen.forms, unread)?,
            images: self.image_slots()?,
            located: self.located_slots()?,
        })
    }

    /// Counts the images and forms some stream no walk enters draws among the ones the page still
    /// uses.
    pub(super) fn keep_what_is_drawn_unread(&mut self) {
        for id in &self.seen.drawn_unread {
            self.missed_images.insert(*id);
            self.missed_forms.insert(*id);
        }
    }

    /// Which images' placements take different samples, and how each is written: by the rule of
    /// [`forms::split`], but that a cell's placement takes the image's own place where one may.
    fn image_slots(&self) -> Result<HashMap<ObjectId, Vec<Slot>>, String> {
        let mut by_image: HashMap<ObjectId, Vec<&ImagePlacement>> = HashMap::new();
        for placement in &self.seen.images {
            by_image.entry(placement.id).or_default().push(placement);
        }
        let mut out = HashMap::new();
        let mut copies = 0usize;
        // Placements drawn alike have one clear, whose samples are counted off once.
        let mut known: HashMap<usize, u64> = HashMap::new();
        for (id, placements) in by_image {
            let unread = self.seen.drawn_unread.contains(&id);
            let cut = placements
                .iter()
                .any(|placement| placement.clears.is_some());
            if !cut || (placements.len() < 2 && !unread) {
                continue;
            }
            let asked: Vec<Option<u64>> = placements
                .iter()
                .map(|placement| {
                    let range = placement.clears.clone()?;
                    let clears = self.clears.get(range.clone())?;
                    Some(*known.entry(range.start).or_insert_with(|| taken(clears)))
                })
                .collect();
            let missed = unread || asked.contains(&None);
            let mut distinct: Vec<u64> = Vec::new();
            // A cell's first, since the first is the one no stream has to name.
            let cells_first = placements
                .iter()
                .zip(&asked)
                .filter(|(placement, _)| placement.in_cell)
                .chain(placements.iter().zip(&asked));
            for taken in cells_first.filter_map(|(_, taken)| *taken) {
                if !distinct.contains(&taken) {
                    distinct.push(taken);
                    let named = distinct.len().saturating_sub(usize::from(!missed));
                    forms::within_bound(copies.saturating_add(named), "images")?;
                }
            }
            if distinct.len() < 2 && !missed {
                continue;
            }
            copies = copies.saturating_add(distinct.len());
            let slots = asked
                .iter()
                .map(|taken| {
                    let index = distinct.iter().position(|known| Some(*known) == *taken);
                    forms::slot(index, missed)
                })
                .collect();
            out.insert(id, slots);
        }
        Ok(out)
    }

    /// Which shadings and patterns lose different data at different placements, or lose it at one
    /// and are drawn at another that keeps it, and how each placement is written.
    fn located_slots(&self) -> Result<HashMap<Key, LocatedSlots>, String> {
        let mut out = HashMap::new();
        let mut copies = 0usize;
        for asking in &self.seen.asked {
            let drawn = self.seen.drawn.get(&asking.key);
            let elsewhere = drawn.is_some_and(|drawn| !drawn.is_subset(&asking.known));
            if asking.placements.len() < 2 && !elsewhere {
                continue;
            }
            let mut missed = elsewhere;
            let mut distinct = Vec::new();
            let mut slots: Vec<(Transform, usize)> = Vec::new();
            for placement in &asking.placements {
                let Some(built) = self.build(asking, &[*placement])? else {
                    missed = true;
                    continue;
                };
                let known = distinct.iter().position(|known| *known == built);
                let index = known.unwrap_or(distinct.len());
                if known.is_none() {
                    distinct.push(built);
                    let named = distinct.len().saturating_sub(usize::from(!missed));
                    forms::within_bound(copies.saturating_add(named), "shadings")?;
                }
                slots.push((*placement, index));
            }
            if distinct.is_empty() || (distinct.len() < 2 && !missed) {
                continue;
            }
            copies = copies.saturating_add(distinct.len());
            let slots = slots
                .into_iter()
                .map(|(placement, index)| (bits(placement), forms::slot(Some(index), missed)))
                .collect();
            out.insert(asking.key.clone(), slots);
        }
        Ok(out)
    }
}
