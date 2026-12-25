//! The `Arc`-identity resource caches — and, since `QUORRA_FEEDBACK.md` section 2, the way
//! out of them.
//!
//! Each entry **holds a clone of the `Arc` it is keyed by**. That is not a
//! convenience: a pointer key alone is an ABA bug — drop a display list, let the
//! allocator hand the same address to a different path, and the cache serves the
//! old outline for the new geometry, sporadically, by allocator mood. Pinning the
//! allocation makes the address unique for as long as the entry lives, and is what
//! lets a cache span frames (a zoom re-uploads nothing, `RENDER_LIBRARY.md` section 2.2).
//!
//! What pinning alone lacked was an exit: nothing ever decided an entry should
//! stop living, so a host with documents open all afternoon marched the device to
//! its resource budget and every later upload was refused — correct behaviour,
//! with no way to make room. The corpus gate at 4× scale was the instrument that
//! could see it (533 of 952 pages refused, each passing alone). So the caches now
//! carry recency, and [`ResourceCaches::evict_settled`] runs after every frame:
//! while the device holds more than **half** its resource budget, the
//! least-recently-used entries that this frame did not touch are released, pin and
//! all. Half, so that eviction is not a cliff at the budget's edge: a frame always
//! finds at least half the budget free for what it newly needs, and an entry hot
//! enough to be touched every frame is never evicted at all.
//!
//! **And the pin answers a second question it was not taken for: when an entry has
//! become unreachable.** A key is an address the pin keeps unique, so an entry whose
//! pin is the *only* reference left to that allocation can never be looked up again
//! — no display list can hold the address, because the pin holds it. That is a proof
//! rather than a policy, so [`ResourceCaches::evict_settled`] releases those first
//! and unconditionally, before it asks the device what it is holding. It matters most
//! for the reduced rasters this cache keeps:
//! a reduced raster is keyed by its *source* image's identity, so its pin is a whole
//! scanned page's samples — 37 MB where the device entry it guards is 9 — and a host
//! that turned the page would otherwise hold that until the device's own budget, which
//! counts none of it, happened to notice. ADR 0297.

use std::collections::HashMap;
use std::sync::Arc;

use pdf_render::{LineCap, LineJoin, Path, ProgramStep, ShadingKind, Stroke};
use raster_scene::ResourceId;

use crate::QuorraRasterError;

/// What an uploaded image is keyed by: the source samples' address, the layout they are held
/// in, the grid they are read on, and the reduction that stands between them and what was
/// uploaded.
///
/// **Every field of the upload is in the key, and that is the whole argument for it.**
/// `raster_scene::ImageSpec` is a width, a height, the samples and their layout, so two images
/// agree on every byte the device holds exactly when their samples are one allocation read in
/// one layout and their grids are one grid. The layout is not implied by the address: a
/// stencil's coverage holds no colour of its own, so two stencils over the same bytes share
/// their `Arc` and differ only in the paint the layout carries (ADR 6453, ADR 6549). The address alone was not enough (review 2475, R03; ADR 4401): ISO 32000-2 §8.9.5.1 makes
/// `/Width` and `/Height` part of what an image is, and the confined host's display-list decoder
/// interns samples by their contents, so a 2 × 3 and a 3 × 2 image over the same 24 bytes arrive
/// sharing one `Arc` and were served one texture. The address cannot be recycled while the entry
/// pins it (the module's ABA argument), so the identity is not reused either; a content hash would
/// answer the same question at the cost of reading every sample on every lookup.
///
/// The factors: `(1, 1)` is the image itself, uploaded whole. Anything else is the grid
/// [`pdf_render::Image::area_averaged`] produced from it, and the factors belong in the
/// key because they decide every byte of it: the same source drawn at two scales deep
/// enough to reduce differently is two rasters, and serving either for the other would
/// draw the page at the wrong resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct ImageKey {
    /// The source samples' address, kept unique by the entry's pin.
    samples: usize,
    /// How each of those samples is held, and so the four bytes it stands for.
    layout: raster_scene::SampleLayout,
    /// The source's grid, width then height, in samples.
    grid: (u32, u32),
    /// The area-averaging factors between the source and the upload.
    factors: (u32, u32),
}

/// What an **expanded** stroke's outline is keyed by: the source path's address, and every
/// parameter that decided the geometry `kurbo::stroke` produced from it.
///
/// `crate::stroke` outlines a stroke in path space wherever the placement is anisotropic —
/// §8.4.3.2's own note, because a scalar device width is exactly wrong under a shear — and the
/// result is computed geometry rather than the display list's own path. That used to make it a
/// *transient*: uploaded and released every frame, so its identifier moved between two renders of
/// one unchanged page. raster keys every glyph-lane tile on that identifier, so every key went
/// foreign every frame and its atlas repacked at period two, for ever
/// (`render-lib/doc/notes-atlas-budget.md` section 5; ADR 0402).
///
/// **The key is the source path plus the arguments, never the expansion.** Hashing the expanded
/// outline would be the obvious alternative and it is the wrong one twice over: it would cost a
/// walk of geometry that is often larger than the path it came from, and it would have to be
/// computed before it could be looked up — where this key is what lets a hit skip the expansion
/// altogether. The pin is the source path for the module's ABA reason, which does not care that
/// the bytes on the device are a different shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct StrokeKey {
    /// The source `Arc<Path>`'s address, kept unique by the entry's pin.
    path: usize,
    /// The stroke width in the path's own space, by bits: two widths that differ in the last
    /// place are two outlines, and `f32` has no `Eq`.
    width: u32,
    /// The flattening tolerance, by bits — it is a function of the placement's stretch, so a
    /// page drawn at two magnifications expands its curves twice, as it must.
    tolerance: u32,
    /// §8.4.3.5's ratio, by bits, already clamped to the smallest legal value by the caller.
    miter_limit: u32,
    cap: LineCap,
    join: LineJoin,
}

impl StrokeKey {
    /// The key for `path` stroked with `stroke` at `width` in the path's own space, flattened
    /// to `tolerance`.
    ///
    /// The two scalars are arguments rather than derived here because they are the caller's
    /// resolution of §8.4.3.2 and §10.7.2 — the same values it hands `kurbo::stroke` — and a key
    /// that recomputed either could disagree with the geometry it names.
    pub(crate) fn new(path: &Arc<Path>, stroke: &Stroke, width: f32, tolerance: f32) -> Self {
        Self {
            path: key(Arc::as_ptr(path).cast::<u8>()),
            width: width.to_bits(),
            tolerance: tolerance.to_bits(),
            miter_limit: stroke.miter_limit.max(1.0).to_bits(),
            cap: stroke.cap,
            join: stroke.join,
        }
    }
}

/// One cached upload: the pinned identity, the device id, and when it was last
/// part of a frame.
struct Entry<Pin, Id> {
    /// Held first for what holding it *means*: the `Arc`'s address cannot be recycled
    /// while this clone lives, which is the whole ABA argument above. Its *count* is
    /// then read for the second thing that follows from the same fact — a pin nobody
    /// else holds is an entry nobody can look up ([`ResourceCaches::drop_unreachable`]).
    pin: Pin,
    id: Id,
    last_used: u64,
}

/// The five caches, one frame clock, one eviction policy.
pub(crate) struct ResourceCaches {
    outlines: HashMap<usize, Entry<Arc<Path>, raster_scene::OutlineId>>,
    /// Stroke outlines this crate expanded rather than uploaded as they stood ([`StrokeKey`]).
    strokes: HashMap<StrokeKey, Entry<Arc<Path>, raster_scene::OutlineId>>,
    images: HashMap<ImageKey, Entry<Arc<Vec<u8>>, raster_scene::ImageId>>,
    ramps: HashMap<usize, Entry<Arc<ShadingKind>, raster_scene::RampId>>,
    /// §7.10.5 programs the device has admitted and compiled a shader for.
    ///
    /// **A program is the one resource here whose upload buys something the upload does not
    /// hold**: the device keys its generated shader on the program's contents and drops it
    /// when the last id naming those contents is released (raster's ADR 0053). So a program
    /// uploaded and released per frame — which is what a transient would be — would recompile
    /// a shader on every frame of a still page, which is the launch-path cost `CLAUDE.md`
    /// forbids arriving once per frame instead. Keyed like a ramp, by the `Arc`'s address,
    /// under the module's own ABA argument.
    programs: HashMap<usize, Entry<Arc<[ProgramStep]>, raster_scene::FunctionId>>,
    /// Advances once per frame; entries touched this frame are never evicted.
    frame: u64,
    /// Whether the scene being built stands beside the one these caches serve: see
    /// [`Self::begin_beside`].
    beside: bool,
    /// How many entries this frame *stored* — that is, how many lookups missed and
    /// became an upload.
    ///
    /// Counted here rather than at the nine `upload_*` call sites because this is
    /// where the miss is decided, and because a counter costs an increment where a
    /// timer at each site would cost a clock read. What it answers is the question a
    /// slow frame raises first: whether the caches are working at all. A page drawn
    /// twice with an unchanged display list should store nothing the second time —
    /// entries are keyed by `Arc` identity, so a list rebuilt from scratch every
    /// frame would re-upload every resource and this is what would say so.
    stored: u32,
    /// What those uploads cost — the wall clock spent *inside* raster's own `upload_*` calls.
    ///
    /// **The duration [`Self::stored`] never had, and the reason the comment above says a timer
    /// would cost a clock read is now an argument that was answered rather than one that stands.**
    /// A cold frame of the project owner's own drawing hands 58 029 resources over and spends
    /// hundreds of milliseconds in `scene`; which side of the boundary those milliseconds are on
    /// decided nothing before this field, because `scene` was one number and `up` was a count
    /// beside it (ADR 0387's trap, one phase along). The clock reads are two per *miss* rather
    /// than two per lookup, and ADR 0423 measures what they cost on the frame that misses most.
    ///
    /// Accumulated here beside the count for one reason worth stating: transient outlines and the
    /// fallback raster never reach a cache at all, so a timer hung on the miss path would leave
    /// exactly the uploads no entry pins unmeasured, and a frame drawn entirely from transients
    /// would report nothing handed over.
    handed: std::time::Duration,
    /// How many path segments went into those uploads — [`Self::handed`]'s denominator.
    ///
    /// **A duration with no denominator beside it is read as though the count next to it were
    /// one**, which is the trap ADR 0387 found on the `transfer` row: the frame line printed a
    /// *resource* count beside it and the two were unrelated by three orders of magnitude. An
    /// outline upload's cost is not per resource — a glyph is a handful of segments and a
    /// draughtsman's line work is tens each over tens of thousands of paths — so the number that
    /// makes `handed` comparable between two documents is this one. Outlines only: they are the
    /// per-segment upload, and an image's or a ramp's own size has raster's `bytes_uploaded`.
    segments: u64,
}

impl std::fmt::Debug for ResourceCaches {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResourceCaches")
            .field("outlines", &self.outlines.len())
            .field("strokes", &self.strokes.len())
            .field("images", &self.images.len())
            .field("ramps", &self.ramps.len())
            .field("programs", &self.programs.len())
            .field("frame", &self.frame)
            .field("beside", &self.beside)
            .field("stored", &self.stored)
            .field("handed", &self.handed)
            .field("segments", &self.segments)
            .finish()
    }
}

impl ResourceCaches {
    pub(crate) fn new() -> Self {
        Self {
            outlines: HashMap::new(),
            strokes: HashMap::new(),
            images: HashMap::new(),
            ramps: HashMap::new(),
            programs: HashMap::new(),
            frame: 0,
            beside: false,
            stored: 0,
            handed: std::time::Duration::ZERO,
            segments: 0,
        }
    }

    /// Starts a frame's clock tick; everything looked up from here on counts as
    /// in use by this frame.
    ///
    /// Between [`Self::begin_beside`] and [`Self::end_beside`] the clock stands still, and only
    /// the counters start again.
    pub(crate) fn begin_frame(&mut self) {
        if !self.beside {
            self.frame = self.frame.saturating_add(1);
        }
        self.stored = 0;
        self.handed = std::time::Duration::ZERO;
        self.segments = 0;
    }

    /// Opens a scene built beside the one these caches serve, drawn once and thrown away.
    ///
    /// The clock is what keeps a retained scene's resources: an entry the current tick used is
    /// never evicted. A scene beside it must therefore not move the clock, or the retained
    /// scene's entries would become evictable while its encode still names them. So until
    /// [`Self::end_beside`] every frame begun here leaves the clock alone, and what it touches is
    /// stamped one tick back: found again by the next such scene, and the retained scene's own
    /// entries keep the stamp that protects them.
    pub(crate) fn begin_beside(&mut self) {
        self.beside = true;
    }

    /// Closes what [`Self::begin_beside`] opened.
    pub(crate) fn end_beside(&mut self) {
        self.beside = false;
    }

    /// The tick an entry touched now is stamped with.
    fn stamp(&self) -> u64 {
        if self.beside {
            self.frame.saturating_sub(1)
        } else {
            self.frame
        }
    }

    /// How many lookups missed and became an upload since [`Self::begin_frame`].
    pub(crate) fn stored(&self) -> u32 {
        self.stored
    }

    /// Records that `spent` was passed inside one of raster's `upload_*` calls.
    pub(crate) fn hand_over(&mut self, spent: std::time::Duration) {
        self.handed = self.handed.saturating_add(spent);
    }

    /// What this frame's uploads cost, since [`Self::begin_frame`]. See [`Self::handed`].
    pub(crate) fn handed(&self) -> std::time::Duration {
        self.handed
    }

    /// Records that an outline of `segments` segments is about to be handed over.
    pub(crate) fn count_segments(&mut self, segments: usize) {
        self.segments = self
            .segments
            .saturating_add(u64::try_from(segments).unwrap_or(u64::MAX));
    }

    /// How many outline segments this frame handed over. See [`Self::segments`].
    pub(crate) fn segments(&self) -> u64 {
        self.segments
    }

    pub(crate) fn outline(&mut self, path: &Arc<Path>) -> Option<raster_scene::OutlineId> {
        let stamp = self.stamp();
        let entry = self
            .outlines
            .get_mut(&key(Arc::as_ptr(path).cast::<u8>()))?;
        entry.last_used = entry.last_used.max(stamp);
        Some(entry.id)
    }

    pub(crate) fn store_outline(&mut self, path: &Arc<Path>, id: raster_scene::OutlineId) {
        self.stored = self.stored.saturating_add(1);
        self.outlines.insert(
            key(Arc::as_ptr(path).cast::<u8>()),
            Entry {
                pin: Arc::clone(path),
                id,
                last_used: self.stamp(),
            },
        );
    }

    /// The expanded stroke outline `key` names, if this device already holds one.
    ///
    /// A hit is worth more than the upload it saves: the caller has not run `kurbo::stroke` yet,
    /// so it also skips expanding caps, joins and miters over the whole path.
    pub(crate) fn stroke(&mut self, key: StrokeKey) -> Option<raster_scene::OutlineId> {
        let stamp = self.stamp();
        let entry = self.strokes.get_mut(&key)?;
        entry.last_used = entry.last_used.max(stamp);
        Some(entry.id)
    }

    /// Keeps `id` as the outline expanded from `path` under `key`.
    ///
    /// **The pin is the source path even though the upload is the expansion**, exactly as
    /// [`Self::store_image`] pins the samples behind a reduced raster: the key holds the source's
    /// address, and an entry that did not hold the source could have that address recycled under
    /// it — the module's ABA argument, which does not care which bytes went to the device.
    pub(crate) fn store_stroke(
        &mut self,
        path: &Arc<Path>,
        key: StrokeKey,
        id: raster_scene::OutlineId,
    ) {
        self.stored = self.stored.saturating_add(1);
        self.strokes.insert(
            key,
            Entry {
                pin: Arc::clone(path),
                id,
                last_used: self.stamp(),
            },
        );
    }

    /// The upload of `data` held in `layout`, read on `grid` (width, height) and reduced by
    /// `factors`, if this device already holds one.
    ///
    /// `(1, 1)` asks for the samples themselves.
    pub(crate) fn image(
        &mut self,
        (data, layout): (&Arc<Vec<u8>>, raster_scene::SampleLayout),
        grid: (u32, u32),
        factors: (u32, u32),
    ) -> Option<raster_scene::ImageId> {
        let stamp = self.stamp();
        let entry = self
            .images
            .get_mut(&image_key((data, layout), grid, factors))?;
        entry.last_used = entry.last_used.max(stamp);
        Some(entry.id)
    }

    /// Keeps `id` as the upload of `data` held in `layout`, read on `grid` and reduced by
    /// `factors`.
    ///
    /// **The pin is the source's samples even where the upload is the reduced grid's**, which
    /// is what the key demands: the key is the source's address, and an entry that did not
    /// hold the source could have its address recycled under it — the module's ABA argument,
    /// which does not care which bytes went to the device.
    pub(crate) fn store_image(
        &mut self,
        (data, layout): (&Arc<Vec<u8>>, raster_scene::SampleLayout),
        grid: (u32, u32),
        factors: (u32, u32),
        id: raster_scene::ImageId,
    ) {
        self.stored = self.stored.saturating_add(1);
        self.images.insert(
            image_key((data, layout), grid, factors),
            Entry {
                pin: Arc::clone(data),
                id,
                last_used: self.stamp(),
            },
        );
    }

    pub(crate) fn ramp(&mut self, kind: &Arc<ShadingKind>) -> Option<raster_scene::RampId> {
        let stamp = self.stamp();
        let entry = self.ramps.get_mut(&key(Arc::as_ptr(kind).cast::<u8>()))?;
        entry.last_used = entry.last_used.max(stamp);
        Some(entry.id)
    }

    pub(crate) fn store_ramp(&mut self, kind: &Arc<ShadingKind>, id: raster_scene::RampId) {
        self.stored = self.stored.saturating_add(1);
        self.ramps.insert(
            key(Arc::as_ptr(kind).cast::<u8>()),
            Entry {
                pin: Arc::clone(kind),
                id,
                last_used: self.stamp(),
            },
        );
    }

    pub(crate) fn program(
        &mut self,
        steps: &Arc<[ProgramStep]>,
    ) -> Option<raster_scene::FunctionId> {
        let stamp = self.stamp();
        let entry = self.programs.get_mut(&key(steps.as_ptr().cast::<u8>()))?;
        entry.last_used = entry.last_used.max(stamp);
        Some(entry.id)
    }

    pub(crate) fn store_program(
        &mut self,
        steps: &Arc<[ProgramStep]>,
        id: raster_scene::FunctionId,
    ) {
        self.stored = self.stored.saturating_add(1);
        self.programs.insert(
            key(steps.as_ptr().cast::<u8>()),
            Entry {
                pin: Arc::clone(steps),
                id,
                last_used: self.stamp(),
            },
        );
    }

    /// Takes out every entry nothing can look up again, and says what to release.
    ///
    /// An entry's key is an address and its pin is what keeps that address unique, so a pin
    /// held by nobody else is a statement about the whole program: no display list anywhere
    /// carries that allocation, and no lookup can ever produce this key again. Releasing such
    /// an entry therefore costs no hit that could otherwise have happened — which is why it is
    /// done before, and independently of, the budget question below.
    ///
    /// An entry this frame *used* is kept whatever its count says, which the argument above
    /// makes unnecessary and which is here anyway: it is [`Self::evict_settled`]'s own rule —
    /// releasing what the scene just referenced would trade a full cache for a dangling id —
    /// and a rule that costs nothing is cheaper than a proof that it cannot be reached.
    ///
    /// Separate from [`Self::evict_settled`] so that it can be tested without a device: the
    /// rule is about `Arc` counts and needs no graphics adapter to be wrong.
    ///
    /// **The proof became a conservative one when [`Self::strokes`] arrived**, and saying so is
    /// cheaper than pretending otherwise: one source path can now be pinned by two entries — its
    /// own upload and an expansion of it, or two expansions at two widths — so a count above one
    /// no longer means a display list holds it, and such a group keeps itself alive here. Nothing
    /// leaks: those entries stop being *used*, so [`Self::evict_settled`]'s budget pass takes them
    /// oldest-first like any other settled entry. What is lost is only the promptness of the free,
    /// and what would buy it back is a reference count of this cache's own — a second bookkeeping
    /// of a thing `Arc` already counts, for a reclaim the budget pass already makes.
    fn drop_unreachable(&mut self) -> Vec<ResourceId> {
        let mut released: Vec<ResourceId> = Vec::new();
        let frame = self.frame;
        let mut keep = |last_used: u64, pin: usize, id: ResourceId| {
            let live = last_used >= frame || pin > 1;
            if !live {
                released.push(id);
            }
            live
        };
        self.outlines.retain(|_, entry| {
            keep(
                entry.last_used,
                Arc::strong_count(&entry.pin),
                entry.id.into(),
            )
        });
        self.strokes.retain(|_, entry| {
            keep(
                entry.last_used,
                Arc::strong_count(&entry.pin),
                entry.id.into(),
            )
        });
        self.images.retain(|_, entry| {
            keep(
                entry.last_used,
                Arc::strong_count(&entry.pin),
                entry.id.into(),
            )
        });
        self.ramps.retain(|_, entry| {
            keep(
                entry.last_used,
                Arc::strong_count(&entry.pin),
                entry.id.into(),
            )
        });
        self.programs.retain(|_, entry| {
            keep(
                entry.last_used,
                Arc::strong_count(&entry.pin),
                entry.id.into(),
            )
        });
        released
    }

    /// Releases what nothing can look up again, then the least-recently-used entries this
    /// frame did not touch, oldest first, until the device holds no more than half its
    /// resource budget.
    ///
    /// Runs after every frame, refused ones included — a long session must stay
    /// healthy through its refusals, not only its successes. An evicted entry is
    /// not an error waiting to happen: the map forgets the address with the pin,
    /// so the same `Arc` drawn again is a cache miss and a fresh upload.
    pub(crate) fn evict_settled(
        &mut self,
        device: &mut raster_gpu::Device,
    ) -> Result<(), QuorraRasterError> {
        // Every id is asked even after one is refused, and the first refusal is what returns: an
        // entry is gone from its map before its id is released, so an id skipped here would stay
        // charged to the device's budget for the device's life (ADR 8558).
        let mut refused: Option<raster_gpu::DeviceError> = None;
        let mut release = |device: &mut raster_gpu::Device, id: ResourceId| {
            if let Err(error) = device.release(id) {
                refused.get_or_insert(error);
            }
        };
        for id in self.drop_unreachable() {
            release(device, id);
        }
        let target = device.limits().max_resource_bytes / 2;
        if device.resource_bytes_in_use() <= target {
            return refused.map_or(Ok(()), |error| Err(error.into()));
        }
        // Everything evictable, oldest first, addressed by its own map key so a
        // removal is a lookup. Entries touched this frame stay: releasing what
        // the scene just referenced would trade a full cache for a dangling id.
        let mut settled: Vec<(u64, Slot)> = Vec::new();
        settled.extend(
            self.outlines
                .iter()
                .filter(|(_, entry)| entry.last_used < self.frame)
                .map(|(map_key, entry)| (entry.last_used, Slot::Outline(*map_key))),
        );
        settled.extend(
            self.strokes
                .iter()
                .filter(|(_, entry)| entry.last_used < self.frame)
                .map(|(map_key, entry)| (entry.last_used, Slot::Stroke(*map_key))),
        );
        settled.extend(
            self.images
                .iter()
                .filter(|(_, entry)| entry.last_used < self.frame)
                .map(|(map_key, entry)| (entry.last_used, Slot::Image(*map_key))),
        );
        settled.extend(
            self.ramps
                .iter()
                .filter(|(_, entry)| entry.last_used < self.frame)
                .map(|(map_key, entry)| (entry.last_used, Slot::Ramp(*map_key))),
        );
        settled.extend(
            self.programs
                .iter()
                .filter(|(_, entry)| entry.last_used < self.frame)
                .map(|(map_key, entry)| (entry.last_used, Slot::Program(*map_key))),
        );
        settled.sort_unstable_by_key(|(last_used, _)| *last_used);

        for (_, slot) in settled {
            if device.resource_bytes_in_use() <= target {
                break;
            }
            let id: ResourceId = match slot {
                Slot::Outline(map_key) => match self.outlines.remove(&map_key) {
                    Some(entry) => entry.id.into(),
                    None => continue,
                },
                Slot::Stroke(map_key) => match self.strokes.remove(&map_key) {
                    Some(entry) => entry.id.into(),
                    None => continue,
                },
                Slot::Image(map_key) => match self.images.remove(&map_key) {
                    Some(entry) => entry.id.into(),
                    None => continue,
                },
                Slot::Ramp(map_key) => match self.ramps.remove(&map_key) {
                    Some(entry) => entry.id.into(),
                    None => continue,
                },
                Slot::Program(map_key) => match self.programs.remove(&map_key) {
                    Some(entry) => entry.id.into(),
                    None => continue,
                },
            };
            release(device, id);
        }
        refused.map_or(Ok(()), |error| Err(error.into()))
    }
}

/// Which map an evictable entry lives in, by that map's own key.
enum Slot {
    Outline(usize),
    Stroke(StrokeKey),
    Image(ImageKey),
    Ramp(usize),
    Program(usize),
}

fn key(pointer: *const u8) -> usize {
    pointer as usize
}

/// The samples' address, their layout, their grid, and the reduction between them and what was
/// uploaded.
fn image_key(
    (data, layout): (&Arc<Vec<u8>>, raster_scene::SampleLayout),
    grid: (u32, u32),
    factors: (u32, u32),
) -> ImageKey {
    ImageKey {
        samples: key(data.as_ptr()),
        layout,
        grid,
        factors,
    }
}

#[cfg(test)]
mod entries {
    use std::sync::Arc;

    use pdf_render::{LineCap, LineJoin, Path, PathCommand, Point, Stroke};
    use raster_scene::{ImageId, OutlineId, ResourceId};

    /// The layout of every four-byte image these entries hold.
    const RGBA: raster_scene::SampleLayout = raster_scene::SampleLayout::Rgba;

    use super::{ResourceCaches, StrokeKey};

    /// A stroke with everything at a value a difference could be seen against.
    fn stroke() -> Stroke {
        Stroke {
            width: 2.0,
            adjust: false,
            cap: LineCap::Round,
            join: LineJoin::Bevel,
            miter_limit: 4.0,
            dash_array: Vec::new(),
            dash_phase: 0.0,
        }
    }

    fn line() -> Arc<Path> {
        let mut path = Path::new();
        path.push(PathCommand::MoveTo(Point::new(0.0, 0.0)));
        path.push(PathCommand::LineTo(Point::new(10.0, 3.0)));
        Arc::new(path)
    }

    /// Every argument the expansion was made with is in the key, and each one alone moves it.
    ///
    /// The device test in `tests/stable_ids.rs` can only show this for the width, because two
    /// keys that collide draw the same pixels and only one difference at a time is visible that
    /// way. Here the key is the thing under test, so all four are asked at once — and the failure
    /// this discriminates is silent by nature: a key missing a field serves a valid outline
    /// expanded from the wrong arguments, which nothing downstream can tell from the right one.
    #[test]
    fn every_argument_the_expansion_was_made_with_moves_the_key() {
        let path = line();
        let base = StrokeKey::new(&path, &stroke(), 2.0, 0.25);

        assert_eq!(base, StrokeKey::new(&path, &stroke(), 2.0, 0.25), "stable");
        assert_ne!(base, StrokeKey::new(&path, &stroke(), 2.5, 0.25), "width");
        assert_ne!(
            base,
            StrokeKey::new(&path, &stroke(), 2.0, 0.5),
            "tolerance"
        );
        assert_ne!(
            base,
            StrokeKey::new(&path, &line_join(LineJoin::Miter), 2.0, 0.25),
            "join"
        );
        assert_ne!(
            base,
            StrokeKey::new(&path, &line_cap(LineCap::Butt), 2.0, 0.25),
            "cap"
        );
        assert_ne!(
            base,
            StrokeKey::new(&path, &mitred(9.0), 2.0, 0.25),
            "mitre limit"
        );
        assert_ne!(
            base,
            StrokeKey::new(&line(), &stroke(), 2.0, 0.25),
            "a different path, whose only difference is its address"
        );
    }

    fn line_join(join: LineJoin) -> Stroke {
        Stroke { join, ..stroke() }
    }

    fn line_cap(cap: LineCap) -> Stroke {
        Stroke { cap, ..stroke() }
    }

    fn mitred(miter_limit: f32) -> Stroke {
        Stroke {
            miter_limit,
            ..stroke()
        }
    }

    /// An expanded stroke settles and is released like any other entry once nothing holds it.
    ///
    /// The half that could have been got wrong: the entry pins the **source** path rather than
    /// the expansion, so what decides its reachability is whether a display list still holds the
    /// path it was expanded from.
    #[test]
    fn an_expanded_stroke_nothing_else_holds_is_released() {
        let mut caches = ResourceCaches::new();
        let held = line();
        let dropped = line();
        caches.begin_frame();
        caches.store_stroke(
            &held,
            StrokeKey::new(&held, &stroke(), 2.0, 0.25),
            OutlineId(1),
        );
        let gone = StrokeKey::new(&dropped, &stroke(), 2.0, 0.25);
        caches.store_stroke(&dropped, gone, OutlineId(2));

        drop(dropped);
        caches.begin_frame();

        assert_eq!(
            caches.drop_unreachable(),
            vec![ResourceId::Outline(OutlineId(2))]
        );
        assert_eq!(
            caches.stroke(StrokeKey::new(&held, &stroke(), 2.0, 0.25)),
            Some(OutlineId(1))
        );
    }

    /// Two reductions of one image are two entries, and neither answers for the other.
    ///
    /// The defect this discriminates is the one the key was widened to prevent: a scanned page
    /// scrolled at one magnification and then at another asks for two rasters of different
    /// sizes from the same samples, and a cache keyed by the samples alone would draw the
    /// second at the first's resolution — with no report, because both are valid uploads.
    #[test]
    fn a_reduced_upload_is_keyed_by_the_factors_that_produced_it() {
        let mut caches = ResourceCaches::new();
        let samples: Arc<Vec<u8>> = Arc::new(vec![0_u8; 64]);
        caches.begin_frame();
        caches.store_image((&samples, RGBA), (4, 4), (2, 2), ImageId(7));
        caches.store_image((&samples, RGBA), (4, 4), (3, 3), ImageId(9));

        assert_eq!(
            caches.image((&samples, RGBA), (4, 4), (2, 2)),
            Some(ImageId(7))
        );
        assert_eq!(
            caches.image((&samples, RGBA), (4, 4), (3, 3)),
            Some(ImageId(9))
        );
        assert_eq!(
            caches.image((&samples, RGBA), (4, 4), (1, 1)),
            None,
            "the whole image"
        );
        assert_eq!(
            caches.image((&samples, RGBA), (4, 4), (2, 3)),
            None,
            "a factor pair unasked"
        );
    }

    /// One sample buffer read on two grids is two entries (review 2475, R03; ADR 4401).
    ///
    /// The samples are shared because the confined host interns them by content, and §8.9.5.1's
    /// `/Width` and `/Height` decide what they are a picture of: a 2 × 3 and a 3 × 2 image of the
    /// same 24 bytes are two pictures, and neither entry answers for the other.
    #[test]
    fn one_sample_buffer_on_two_grids_is_two_entries() {
        let mut caches = ResourceCaches::new();
        let samples: Arc<Vec<u8>> = Arc::new(vec![0_u8; 24]);
        caches.begin_frame();
        caches.store_image((&samples, RGBA), (2, 3), (1, 1), ImageId(3));
        assert_eq!(
            caches.image((&samples, RGBA), (3, 2), (1, 1)),
            None,
            "another grid"
        );
        caches.store_image((&samples, RGBA), (3, 2), (1, 1), ImageId(4));
        assert_eq!(
            caches.image((&samples, RGBA), (2, 3), (1, 1)),
            Some(ImageId(3))
        );
        assert_eq!(
            caches.image((&samples, RGBA), (3, 2), (1, 1)),
            Some(ImageId(4))
        );
    }

    /// **One buffer read in two layouts is two entries** (ADR 6549): a stencil's coverage under
    /// two paints shares its bytes and is two pictures, and neither answers for the other.
    #[test]
    fn one_buffer_in_two_layouts_is_two_entries() {
        let mut caches = ResourceCaches::new();
        let samples = Arc::new(vec![0_u8, 128, 255, 64]);
        let red = raster_scene::SampleLayout::Coverage {
            paint: [255, 0, 0, 255],
        };
        let blue = raster_scene::SampleLayout::Coverage {
            paint: [0, 0, 255, 255],
        };
        caches.store_image((&samples, red), (2, 2), (1, 1), ImageId(5));
        assert_eq!(
            caches.image((&samples, blue), (2, 2), (1, 1)),
            None,
            "another paint"
        );
        assert_eq!(
            caches.image((&samples, raster_scene::SampleLayout::Grey), (2, 2), (1, 1)),
            None,
            "another layout"
        );
        caches.store_image((&samples, blue), (2, 2), (1, 1), ImageId(6));
        assert_eq!(
            caches.image((&samples, red), (2, 2), (1, 1)),
            Some(ImageId(5))
        );
        assert_eq!(
            caches.image((&samples, blue), (2, 2), (1, 1)),
            Some(ImageId(6))
        );
    }

    /// An entry whose source has been dropped is released, and one still held is not.
    ///
    /// Both halves matter and only together: releasing a live entry costs a re-upload of a
    /// page that has not changed, and keeping a dead one holds the source samples — a scanned
    /// page's whole 37 MB — against a budget that counts only the device's side of it.
    #[test]
    fn an_entry_nothing_else_holds_is_the_one_that_goes() {
        let mut caches = ResourceCaches::new();
        let held: Arc<Vec<u8>> = Arc::new(vec![1_u8; 64]);
        let dropped: Arc<Vec<u8>> = Arc::new(vec![2_u8; 64]);
        caches.begin_frame();
        caches.store_image((&held, RGBA), (4, 4), (2, 2), ImageId(1));
        caches.store_image((&dropped, RGBA), (4, 4), (2, 2), ImageId(2));

        // The display list's own reference goes, which is what a page turn does — and the
        // question is asked on the *next* frame, because an entry this frame used is kept
        // whatever its count says.
        drop(dropped);
        caches.begin_frame();

        assert_eq!(
            caches.drop_unreachable(),
            vec![ResourceId::Image(ImageId(2))]
        );
        assert_eq!(
            caches.image((&held, RGBA), (4, 4), (2, 2)),
            Some(ImageId(1))
        );
    }

    /// **A refused release does not stop the others** (review 2475, R05; ADR 8558): every id the
    /// eviction takes out of the maps is asked, and the first refusal is what comes back. Before,
    /// the first refusal returned and every id after it stayed charged to the device's budget for
    /// the device's life.
    ///
    /// The budget pass is the one used, because it takes entries oldest first: the refused id is
    /// asked before the other, which a pass over a map's order could not promise. The device's
    /// budget is the two outlines' bytes exactly, measured on a device of their own first, so that
    /// once the older is gone behind the cache's back the larger still holds more than half.
    #[test]
    fn a_refused_release_leaves_none_of_the_others_held() {
        crate::gpu_lock_hook::install();
        let polyline = |points: u16| -> Vec<raster_scene::Segment> {
            let mut path = vec![raster_scene::Segment::MoveTo(raster_scene::Point::new(
                0.0, 0.0,
            ))];
            path.extend((1..=points).map(|k| {
                let x = f32::from(k);
                raster_scene::Segment::LineTo(raster_scene::Point::new(x, x * x / 64.0))
            }));
            path.push(raster_scene::Segment::Close);
            path
        };
        let (older, newer) = (polyline(4), polyline(64));
        let device = |options: &raster_gpu::Options| {
            raster_gpu::Device::headless(options)
                .unwrap_or_else(|_| panic!("no adapter for raster — this test does not skip"))
        };
        let bytes = {
            let mut probe = device(&crate::options());
            let empty = probe.resource_bytes_in_use();
            probe.upload_outline(&older).expect("an outline");
            let after_older = probe.resource_bytes_in_use();
            probe.upload_outline(&newer).expect("an outline");
            (
                after_older - empty,
                probe.resource_bytes_in_use() - after_older,
            )
        };
        assert!(bytes.1 > bytes.0, "the newer outline is the larger");
        let mut device = device(&raster_gpu::Options {
            max_resource_bytes: bytes.0 + bytes.1,
            ..crate::options()
        });
        let empty = device.resource_bytes_in_use();

        let mut caches = ResourceCaches::new();
        let (one, two) = (line(), line());
        caches.begin_frame();
        let first = device.upload_outline(&older).expect("an outline");
        caches.store_outline(&one, first);
        caches.begin_frame();
        let second = device.upload_outline(&newer).expect("an outline");
        caches.store_outline(&two, second);
        caches.begin_frame();
        // Released behind the cache's back, so that the cache's own release of it is refused.
        device
            .release(first)
            .expect("the first outline is the device's");

        assert!(
            caches.evict_settled(&mut device).is_err(),
            "the refusal of the older id is said"
        );
        assert_eq!(
            device.resource_bytes_in_use(),
            empty,
            "the newer outline was released although the older was refused"
        );
        drop((one, two));
    }

    /// The outlines still held after everything nobody can look up again is let go.
    fn outlines_kept(caches: &mut ResourceCaches) -> Vec<u32> {
        drop(caches.drop_unreachable());
        let mut kept: Vec<u32> = caches.outlines.values().map(|entry| entry.id.0).collect();
        kept.sort_unstable();
        kept
    }

    /// **A scene beside the retained one leaves the retained one's entries protected, and takes no
    /// protection of its own** (ADR 10140), whichever of the two met an outline last; the next
    /// scene in the retained one's place moves the clock as ever.
    #[test]
    fn a_scene_beside_the_retained_one_does_not_make_its_outlines_evictable() {
        let mut caches = ResourceCaches::new();
        let [retained, shared, beside] = [line(), line(), line()];
        caches.begin_frame();
        caches.begin_frame();
        caches.store_outline(&retained, OutlineId(1));
        caches.store_outline(&shared, OutlineId(2));

        caches.begin_beside();
        // Twice, as a page finished by passes of its own begins a frame for each of them.
        caches.begin_frame();
        caches.begin_frame();
        assert_eq!(caches.outline(&shared), Some(OutlineId(2)));
        caches.store_outline(&beside, OutlineId(3));
        assert_eq!(caches.stored(), 1, "the counters are the scene's own");
        caches.end_beside();

        // Nobody but the caches holds the paths now, so what stays is what the clock protects.
        drop((retained, shared, beside));
        assert_eq!(
            outlines_kept(&mut caches),
            [1, 2],
            "the retained scene's outlines stay and the other's goes"
        );
        caches.begin_frame();
        assert!(
            outlines_kept(&mut caches).is_empty(),
            "the next scene in its place lets them go"
        );
    }
}
