//! What one open document's interpretations decode and parse, kept across its pages.
//!
//! # Why this exists, with the review that asked for it
//!
//! Every memo the interpreter has lives one interpretation of one page: decoded rasters
//! ([`crate::image::RasterCache`]), `ICCBased` spaces (`Interpreter::icc_spaces`), and the output
//! intent's profile, which had no memo at all. A document draws the same handful of them on every
//! page — a letterhead, a scanned form's logo, the one `ICCBased` space a producer writes, the one
//! §14.11.5 output intent every PDF/A and PDF/X file carries — so a page turn repeated, page after
//! page, exactly the work the in-page memos were measured to save within one page (review 2327,
//! H01 and H02). `turn_path`'s `shared-resources.pdf` row is the turn inside such a document, and
//! ADR 3999 has its figures with this memo and without it.
//!
//! # What it changes, and what it does not
//!
//! **It changes what an interpretation costs and never what it computes** — `FontCache`'s rule,
//! and for its reasons:
//!
//! - **Each key is the in-page memo's own key**, which already names everything the answer is a
//!   function of except the document, and the document is the memo's binding: an entry is
//!   answered only while the memo is bound to the bytes it was filled from (`Held::bind`), and the
//!   memo holds that allocation, so a freed document's address cannot be handed to the next one.
//! - **A stream is named by its allocation, and the memo holds the allocation.** The document's
//!   object cache hands every page the same `Arc` for one object, and an entry keeps it alive, so
//!   no other stream can come to sit at its address while the entry stands.
//! - **What failed is not kept**, so a page that cannot decode an image or parse a profile reports
//!   it on every page exactly as it did, worded with its own resource name.
//! - **A raster answered from here is the same allocation**, so the device's own cache, which is
//!   keyed by the samples' address (`render_raster`'s `image_key`), finds what it uploaded for the
//!   page before: one decode and one upload for an image every page draws.
//!
//! # Created on first use
//!
//! The memo is made by the first image, `ICCBased` space or output intent an interpretation asks
//! it for, never when the document opens: `CLAUDE.md`'s "nothing eager". A document of text never
//! makes one, and page one pays a lock and an `Arc` clone per entry it adds — the samples are the
//! ones its own list already holds.
//!
//! # The budget
//!
//! [`MEMO_BUDGET`] states it and argues it, and it is the default of a host's setting rather than
//! a fixed bound: `FontCache::set_memo_budget` lowers it, or sets it to zero, which holds nothing
//! (`doc/questions/A1283`, ADR 4171). The budget is shared with the cache that made the memo, so
//! a host's change reaches a memo already made, and a lowered budget evicts at once. A raster the
//! budget has no room for is still answered while a list draws it (`lent`, ADR 10294).

mod lent;

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use pdf_syntax::{Document, Object, ObjectId, Stream};

use crate::colour::{ColourSpace, Conversion};
use crate::image::{Parts, Seen};
use crate::refusal::Told;

use lent::Lent;

/// What one open document's memo may hold by default, in bytes: 64 MiB.
///
/// **Derived from the bound one page already has.** `RASTER_BUDGET`, the in-page raster memo's
/// bound, is 64 MiB: what one interpretation may keep of the rasters it decoded (ADR 0374). What a
/// page turn needs is the page before's working set, so a memo of one such working set is the
/// smallest that answers every turn whose two pages share what fits inside one page's bound — and
/// a larger one would be keeping pages a person has turned past, which is read-ahead's question
/// (`doc/questions/A1203`'s second half), not this memo's.
///
/// **What it spends is less than it holds.** An entry is the same allocation the display list
/// that drew it holds, so while that page is on screen the entry costs nothing; the budget bounds
/// what stays alive after the pages that drew it have gone. And it is charged per allocation the
/// memo keeps: a raster by its samples (`Parts`' bytes) and its `/ColorSpace` entry, a profile by
/// what it can hold under any intent and the bytes it was read from
/// (`icc::Profile::held_bytes`).
///
/// The owner's word on memory kept for speed is "1 GB is definitely too much, below 10 MB is
/// definitely ok" (ADR 0256); one photograph of the size review 2327 names is 16 MB with its
/// mask, so a memo inside the lower figure holds none of what it exists for, and this one is put
/// to the owner as `doc/questions/Q1283` with that recommendation (ADR 3999).
///
/// **A host may set another**, the owner's answer (`doc/questions/A1283`): a low-memory host, or
/// one holding many documents open, lowers it or sets it to zero, which keeps nothing and turns a
/// turn back into a decode (`FontCache::set_memo_budget`, ADR 4171).
pub const MEMO_BUDGET: usize = 64 << 20;

/// One open document's memo of what its interpretations decoded and parsed.
#[derive(Debug)]
pub(crate) struct DocumentMemo {
    held: Mutex<Held>,
    /// The bytes it may hold, shared with the `FontCache` that made it so that a host's setting
    /// reaches a memo already made; read under `held`'s lock at every entry it keeps.
    budget: Arc<AtomicUsize>,
}

/// What an open document's memo of rasters and profiles holds and has done, for a test or a census
/// to read (`FontCache::memo_report`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentMemoReport {
    /// Rasters held.
    pub rasters: usize,
    /// `ICCBased` spaces and output intent profiles held.
    pub profiles: usize,
    /// The bytes they are charged.
    pub bytes: usize,
    /// The ceiling those bytes are held under: the host's setting, [`MEMO_BUDGET`] unless it set
    /// another, and zero where it turned the memo off.
    pub budget: usize,
    /// Questions answered from the memo.
    pub hits: u64,
    /// Questions it could not answer.
    pub misses: u64,
    /// Entries removed to make room.
    pub evicted: u64,
}

/// The memo's entries and their order of use.
///
/// **Rasters and reports are found by their stream's address**, each address holding the short
/// list of entries kept under it, and the order eviction reads is an index of its own. A list
/// scanned at every image `Do` made a page of n distinct images cost n² under the memo's lock,
/// three scans for every image the memo had not seen. Measured as user-space instructions over a
/// page of n distinct 1×1 images drawn twice against one `FontCache` (`--profile gates`, review
/// 2388's Y08, ADR 9403): 12.20 G with the list and 8.33 G with this at n = 20 000, 56.2 G and
/// 40.3 G at n = 40 000 — the list's share growing four times for twice the images. What this
/// costs is a second structure to keep in step, which [`Held::enter`], [`used_again`] and
/// [`Held::make_room`] are the only writers of. The address is a key that cannot be reused while
/// it stands, because the entry holds the `Arc` it was taken from.
#[derive(Debug, Default)]
struct Held {
    document: Option<pdf_syntax::DocumentIdentity>,
    rasters: HashMap<usize, Vec<Raster>>,
    profiles: Vec<Profiled>,
    reported: HashMap<usize, Vec<Reported>>,
    /// Rasters the budget has no room for, answered while a list still holds their samples and
    /// charged nothing, oldest first.
    lent: VecDeque<Lent>,
    /// Every entry by when it was last used and then by its serial, least recently used first:
    /// what [`Held::make_room`] evicts from the front of.
    order: BTreeMap<(u64, u64), Slot>,
    /// The serial the next entry is given, which tells two entries marked with one clock apart.
    serial: u64,
    bytes: usize,
    clock: u64,
    hits: u64,
    misses: u64,
    evicted: u64,
}

/// Where an entry of [`Held::order`] is kept: its kind, and for a raster or a report the address
/// of the stream it is filed under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Raster(usize),
    Profile,
    Reported(usize),
}

/// The address a stream's entries are filed under.
fn address(stream: &Arc<Stream>) -> usize {
    Arc::as_ptr(stream).addr()
}

/// A raster, under `RasterCache`'s key less its inline-image half: only a stream an object names
/// is kept across pages, because an inline image is a page's own.
#[derive(Debug)]
struct Raster {
    /// The stream whose address the entry is filed under, held so that no other stream can come
    /// to sit at that address while the entry stands.
    stream: Arc<Stream>,
    colour_spaces: Object,
    fill: [u32; 4],
    into: Conversion,
    parts: Parts,
    bytes: usize,
    used: u64,
    serial: u64,
}

/// What is said of an image before it is drawn (`Interpreter::image_reports`).
#[derive(Debug, Clone)]
pub(crate) struct ImageReports {
    /// The sentences about its masks, its grid and its filter, in their order.
    pub(crate) details: [Option<String>; 4],
    /// What the colour layer refused reading its `/ColorSpace`, a function of the stream and of
    /// the resources' `/ColorSpace` entry as the sentences are (review 2495's L08, ADR 6009).
    pub(crate) refused: Vec<Told>,
}

/// An image's reports, under the stream and the `/ColorSpace` entry they were read through.
#[derive(Debug)]
struct Reported {
    /// As [`Raster::stream`]; never read.
    #[expect(
        dead_code,
        reason = "held for its allocation, which is the entry's key"
    )]
    stream: Arc<Stream>,
    colour_spaces: Object,
    reports: ImageReports,
    bytes: usize,
    used: u64,
    serial: u64,
}

/// What a profile is kept as, under the key its in-page memo uses.
#[derive(Debug)]
struct Profiled {
    key: ProfileKey,
    space: ColourSpace,
    /// What reading it had to say, which every page that asks for it is told (ADR 10476).
    told: Vec<Told>,
    /// What it is charged: nothing where another entry holds the same profile and is charged for it.
    bytes: usize,
    used: u64,
    serial: u64,
}

impl Profiled {
    /// Whether the entry holds this profile's tables.
    fn holds(&self, profile: &crate::icc::Profile) -> bool {
        matches!(&self.space, ColourSpace::Icc { profile: held } if held.tables_at() == profile.tables_at())
    }
}

/// The key of a kept profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProfileKey {
    /// An `ICCBased` space a resource dictionary states, under `Interpreter::icc_spaces`' key: the
    /// object that identifies it and the page group's profile identity.
    Space(ObjectId, Option<u128>),
    /// A §14.11.5 output intent's `/DestOutputProfile`, by its stream's object.
    Intent(ObjectId),
}

/// Whether an entry charged `bytes` may be kept under `budget`: never under a budget of zero,
/// which is a host turning the memo off, and never past the budget whole.
const fn admits(bytes: usize, budget: usize) -> bool {
    budget != 0 && bytes <= budget
}

impl DocumentMemo {
    /// An empty memo under the budget `budget` holds, bound to no document yet.
    pub(crate) fn new(budget: Arc<AtomicUsize>) -> Self {
        Self {
            held: Mutex::new(Held::default()),
            budget,
        }
    }

    fn budget(&self) -> usize {
        // Relaxed: the budget publishes no other memory, and every entry is kept under `held`'s
        // lock, which orders what the memo holds.
        self.budget.load(Ordering::Relaxed)
    }

    /// Evicts what no longer fits the budget as it now stands: what a host lowering it, or
    /// turning it off, sees at once rather than at the next entry kept.
    pub(crate) fn fit(&self) {
        let budget = self.budget();
        let mut held = self.held();
        if budget == 0 {
            held.empty();
        } else {
            held.make_room(0, budget);
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        // not a repair: a poisoned lock of this reader's own memo, not a value the file states.
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the memo holds and has done.
    pub(crate) fn report(&self) -> DocumentMemoReport {
        let held = self.held();
        DocumentMemoReport {
            rasters: held.rasters.values().map(Vec::len).sum(),
            profiles: held.profiles.len(),
            bytes: held.bytes,
            budget: self.budget(),
            hits: held.hits,
            misses: held.misses,
            evicted: held.evicted,
        }
    }

    /// The raster an earlier page decoded from `stream` under these inputs, if it is held; a window
    /// of it where that page showed the image exactly as `seen` has it.
    pub(crate) fn raster(
        &self,
        document: &Document,
        stream: &Arc<Stream>,
        (colour_spaces, fill, into): (&Object, [u32; 4], &Conversion),
        seen: Option<Seen>,
    ) -> Option<Parts> {
        let mut held = self.held();
        held.bind(document);
        let clock = held.touch();
        let key = address(stream);
        let Held { rasters, order, .. } = &mut *held;
        let found = rasters.get_mut(&key).and_then(|entries| {
            entries.iter_mut().find(|entry| {
                entry.fill == fill && entry.into == *into && entry.colour_spaces == *colour_spaces
            })
        });
        let parts = found.map(|entry| {
            used_again(
                order,
                &mut entry.used,
                entry.serial,
                clock,
                Slot::Raster(key),
            );
            entry.parts.clone()
        });
        let parts = parts.or_else(|| {
            let key = (colour_spaces, fill, into);
            held.borrowed(stream, key, (seen, self.budget()))
        });
        held.count(parts.is_some());
        parts
    }

    /// Whether any raster of `stream` under this `/ColorSpace` entry and conversion is held, under
    /// whatever fill: what a decode ahead asks before it starts one, since the fill is the `Do`'s
    /// to know. A wrong "yes" costs the decode ahead, never the answer — the `Do` decodes it.
    pub(crate) fn holds_raster_of(
        &self,
        document: &Document,
        stream: &Arc<Stream>,
        colour_spaces: &Object,
        into: &Conversion,
    ) -> bool {
        let mut held = self.held();
        held.bind(document);
        held.rasters.get(&address(stream)).is_some_and(|entries| {
            entries
                .iter()
                .any(|entry| entry.into == *into && entry.colour_spaces == *colour_spaces)
        }) || held
            .lent
            .iter()
            .any(|entry| entry.is_of(stream, colour_spaces, into) && entry.stands())
    }

    /// Keeps a raster a page decoded, charged `bytes`, or where the budget has no room for it,
    /// knows it while a list draws it. A window of the image, which a page showing `seen` of it
    /// decoded alone, is only ever known.
    pub(crate) fn keep_raster(
        &self,
        document: &Document,
        stream: &Arc<Stream>,
        key: (&Object, [u32; 4], &Conversion),
        (parts, seen): (&Parts, Option<Seen>),
        bytes: usize,
    ) {
        let budget = self.budget();
        let mut held = self.held();
        held.bind(document);
        if budget == 0 {
            return;
        }
        if parts.within.is_some() || !held.keep(stream, key, parts, (bytes, budget)) {
            held.lend(Lent::of(stream, key, (parts, seen), bytes));
        }
    }

    /// The reports an earlier `Do` of `stream` under this `/ColorSpace` entry made.
    pub(crate) fn reports(
        &self,
        document: &Document,
        stream: &Arc<Stream>,
        colour_spaces: &Object,
    ) -> Option<ImageReports> {
        let mut held = self.held();
        held.bind(document);
        let clock = held.touch();
        let key = address(stream);
        let Held {
            reported, order, ..
        } = &mut *held;
        let reports = reported
            .get_mut(&key)
            .and_then(|entries| {
                entries
                    .iter_mut()
                    .find(|entry| entry.colour_spaces == *colour_spaces)
            })
            .map(|entry| {
                used_again(
                    order,
                    &mut entry.used,
                    entry.serial,
                    clock,
                    Slot::Reported(key),
                );
                entry.reports.clone()
            });
        held.count(reports.is_some());
        reports
    }

    /// Keeps the reports a `Do` of `stream` made, charged their text and the entry itself.
    pub(crate) fn keep_reports(
        &self,
        document: &Document,
        stream: &Arc<Stream>,
        colour_spaces: Object,
        reports: &ImageReports,
    ) {
        let bytes = reports
            .details
            .iter()
            .flatten()
            .map(String::len)
            .fold(size_of::<Reported>(), usize::saturating_add)
            .saturating_add(reports.refused.len().saturating_mul(size_of::<Told>()));
        let budget = self.budget();
        let mut held = self.held();
        held.bind(document);
        if !admits(bytes, budget) {
            return;
        }
        let Some(clock) = held.admit(bytes, budget) else {
            return;
        };
        let key = address(stream);
        let serial = held.enter(clock, bytes, Slot::Reported(key));
        held.reported.entry(key).or_default().push(Reported {
            stream: Arc::clone(stream),
            colour_spaces,
            reports: reports.clone(),
            bytes,
            used: clock,
            serial,
        });
    }

    /// The `ICCBased` space or output intent profile an earlier page parsed under `key`, and what
    /// reading it had to say.
    pub(crate) fn profile(
        &self,
        document: &Document,
        key: ProfileKey,
    ) -> Option<(ColourSpace, Vec<Told>)> {
        let mut held = self.held();
        held.bind(document);
        let clock = held.touch();
        let Held {
            profiles, order, ..
        } = &mut *held;
        let space = profiles
            .iter_mut()
            .find(|entry| entry.key == key)
            .map(|entry| {
                used_again(order, &mut entry.used, entry.serial, clock, Slot::Profile);
                (entry.space.clone(), entry.told.clone())
            });
        held.count(space.is_some());
        space
    }

    /// Keeps a space whose profile parsed, under `key`. Anything but `ColourSpace::Icc` is not
    /// kept: an `ICCBased` space whose profile did not parse is its `/Alternate`, which is read
    /// under the page's own output intent and so is a page's answer rather than the document's.
    ///
    /// A profile several streams hold a copy of has one set of tables
    /// (`ColourSpace::read_profile_stream`), and is charged once however many keys find it.
    pub(crate) fn keep_profile(
        &self,
        document: &Document,
        key: ProfileKey,
        space: &ColourSpace,
        told: &[Told],
    ) {
        let ColourSpace::Icc { profile } = space else {
            return;
        };
        let bytes = profile.held_bytes();
        let budget = self.budget();
        let mut held = self.held();
        held.bind(document);
        if !admits(bytes, budget) || held.profiles.iter().any(|entry| entry.key == key) {
            return;
        }
        let shared = held.profiles.iter().any(|entry| entry.holds(profile));
        let bytes = if shared { 0 } else { bytes };
        let Some(clock) = held.admit(bytes, budget) else {
            return;
        };
        let serial = held.enter(clock, bytes, Slot::Profile);
        held.profiles.push(Profiled {
            key,
            space: space.clone(),
            told: told.to_vec(),
            bytes,
            used: clock,
            serial,
        });
    }
}

impl Held {
    /// Binds the memo to `document`, emptying it where it held another document's answers.
    fn bind(&mut self, document: &Document) {
        if self.document.as_ref().is_some_and(|held| held.is(document)) {
            return;
        }
        self.document = Some(document.identity());
        self.rasters.clear();
        self.profiles.clear();
        self.reported.clear();
        self.lent.clear();
        self.order.clear();
        self.bytes = 0;
    }

    /// Files `parts` under its key, charged `bytes`, making room for it under `budget`; false where
    /// it may not be kept: past the budget whole, or read ahead with no room free.
    fn keep(
        &mut self,
        stream: &Arc<Stream>,
        (colour_spaces, fill, into): (&Object, [u32; 4], &Conversion),
        parts: &Parts,
        (bytes, budget): (usize, usize),
    ) -> bool {
        if !admits(bytes, budget) {
            return false;
        }
        let key = address(stream);
        let at = self.rasters.get(&key).and_then(|entries| {
            entries.iter().position(|entry| {
                entry.fill == fill && entry.into == *into && entry.colour_spaces == *colour_spaces
            })
        });
        // A read ahead replaces nothing the reader's own pages kept.
        if at.is_some() && crate::progress::speculating() {
            return true;
        }
        if let Some(at) = at
            && let Some(previous) = self.rasters.get_mut(&key).map(|entries| entries.remove(at))
        {
            self.order.remove(&(previous.used, previous.serial));
            self.bytes = self.bytes.saturating_sub(previous.bytes);
        }
        let Some(clock) = self.admit(bytes, budget) else {
            return false;
        };
        let serial = self.enter(clock, bytes, Slot::Raster(key));
        self.rasters.entry(key).or_default().push(Raster {
            stream: Arc::clone(stream),
            colour_spaces: colour_spaces.clone(),
            fill,
            into: into.clone(),
            parts: parts.clone(),
            bytes,
            used: clock,
            serial,
        });
        true
    }

    /// Knows a raster no room was made for, in place of the oldest known where there are
    /// [`lent::MOST`] of them. A read ahead takes no other's place.
    fn lend(&mut self, raster: Option<Lent>) {
        let Some(raster) = raster else {
            return;
        };
        self.lent.retain(Lent::stands);
        if self.lent.len() >= lent::MOST {
            if crate::progress::speculating() {
                return;
            }
            self.lent.pop_front();
        }
        self.lent.push_back(raster);
    }

    /// The raster under this key that a list still draws, kept again where `budget` admits it:
    /// a reading that uses it makes it the most recently used, as a kept entry's would.
    fn borrowed(
        &mut self,
        stream: &Arc<Stream>,
        key: (&Object, [u32; 4], &Conversion),
        (seen, budget): (Option<Seen>, usize),
    ) -> Option<Parts> {
        let at = self
            .lent
            .iter()
            .position(|entry| entry.answers(stream, key, seen))?;
        let entry = self.lent.remove(at)?;
        let parts = entry.parts()?;
        let bytes = entry.bytes;
        if crate::progress::speculating()
            || entry.is_a_window()
            || !self.keep(stream, key, &parts, (bytes, budget))
        {
            self.lend(Some(entry));
        }
        Some(parts)
    }

    /// Charges a new entry marked `used` with `bytes`, files it in the order of use under `slot`,
    /// and answers the serial it is to carry.
    fn enter(&mut self, used: u64, bytes: usize, slot: Slot) -> u64 {
        let serial = self.serial;
        self.serial = self.serial.saturating_add(1);
        self.bytes = self.bytes.saturating_add(bytes);
        self.order.insert((used, serial), slot);
        serial
    }

    fn tick(&mut self) -> u64 {
        self.clock = self.clock.saturating_add(1);
        self.clock
    }

    /// The clock a lookup marks the entry it finds with, and `None` under a read ahead
    /// ([`crate::progress::Speculation`]), which marks nothing: the order eviction reads is the
    /// order the reader's own pages used the entries in (ADR 4228).
    fn touch(&mut self) -> Option<u64> {
        (!crate::progress::speculating()).then(|| self.tick())
    }

    /// Makes room for `bytes` more under `budget` and says what to mark the new entry with.
    ///
    /// **A read ahead evicts nothing** (ADR 4228, ADR 3999's first consequence): it keeps an
    /// entry only into room the budget already has, marked oldest so that it is the first to go,
    /// and is answered `None` where there is no such room. So what a turn back to the page before
    /// would find is never given up for a page the reader may never turn to.
    fn admit(&mut self, bytes: usize, budget: usize) -> Option<u64> {
        if crate::progress::speculating() {
            return (self.bytes.saturating_add(bytes) <= budget).then_some(0);
        }
        let clock = self.tick();
        self.make_room(bytes, budget);
        Some(clock)
    }

    fn count(&mut self, hit: bool) {
        if hit {
            self.hits = self.hits.saturating_add(1);
        } else {
            self.misses = self.misses.saturating_add(1);
        }
    }

    /// Evicts every entry, counting each: a budget of zero holds nothing, whatever it is charged.
    fn empty(&mut self) {
        let entries = self.order.len();
        self.rasters.clear();
        self.profiles.clear();
        self.reported.clear();
        self.lent.clear();
        self.order.clear();
        self.bytes = 0;
        // not a repair: a count of this reader's own entries, which no `usize` this target holds
        // exceeds `u64`; the ceiling is a bound, not a value the file states.
        let entries = u64::try_from(entries).unwrap_or(u64::MAX);
        self.evicted = self.evicted.saturating_add(entries);
    }

    /// Removes the profile entry at `at` and answers the bytes that frees: none where another entry
    /// holds the same profile, which takes the charge over.
    fn without_the_profile(&mut self, at: usize) -> usize {
        let gone = self.profiles.remove(at);
        let ColourSpace::Icc { profile } = &gone.space else {
            return gone.bytes;
        };
        let heir = self.profiles.iter_mut().find(|entry| entry.holds(profile));
        match heir {
            Some(heir) => {
                heir.bytes = heir.bytes.max(gone.bytes);
                0
            }
            None => gone.bytes,
        }
    }

    /// Evicts the least recently used entries, of any kind, until `bytes` more fit `budget`.
    fn make_room(&mut self, bytes: usize, budget: usize) {
        while self.bytes.saturating_add(bytes) > budget {
            let Some(((_, serial), slot)) = self.order.pop_first() else {
                return;
            };
            let freed = match slot {
                Slot::Raster(key) => take(&mut self.rasters, key, |entry| entry.serial == serial)
                    .map(|entry| {
                        let key = (&entry.colour_spaces, entry.fill, &entry.into);
                        self.lend(Lent::of(
                            &entry.stream,
                            key,
                            (&entry.parts, None),
                            entry.bytes,
                        ));
                        entry.bytes
                    }),
                Slot::Reported(key) => {
                    take(&mut self.reported, key, |entry| entry.serial == serial)
                        .map(|entry| entry.bytes)
                }
                Slot::Profile => self
                    .profiles
                    .iter()
                    .position(|entry| entry.serial == serial)
                    .map(|at| self.without_the_profile(at)),
            };
            // not a repair: an order entry whose record is already gone frees nothing; the memo's
            // own bookkeeping, not a value the file states.
            self.bytes = self.bytes.saturating_sub(freed.unwrap_or(0));
            self.evicted = self.evicted.saturating_add(1);
        }
    }
}

/// Removes the entry under `key` that `which` picks, and the list it leaves empty.
fn take<T>(map: &mut HashMap<usize, Vec<T>>, key: usize, which: impl Fn(&T) -> bool) -> Option<T> {
    let entries = map.get_mut(&key)?;
    let at = entries.iter().position(which)?;
    let entry = entries.remove(at);
    if entries.is_empty() {
        map.remove(&key);
    }
    Some(entry)
}

/// Marks an entry found by a lookup as used at `clock`, moving it in the order of use; `None`, a
/// read ahead's lookup, marks nothing (ADR 4228).
fn used_again(
    order: &mut BTreeMap<(u64, u64), Slot>,
    used: &mut u64,
    serial: u64,
    clock: Option<u64>,
    slot: Slot,
) {
    let Some(clock) = clock else {
        return;
    };
    order.remove(&(*used, serial));
    *used = clock;
    order.insert((clock, serial), slot);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    use pdf_syntax::{Document, ObjectId};

    use super::{DocumentMemo, ProfileKey};
    use crate::colour::ColourSpace;
    use crate::icc::Profile;

    /// ADR 10475: two streams that share a profile are both kept in a budget
    /// that holds it once, and the charge passes on when the one that bears it leaves.
    #[test]
    fn a_profile_two_streams_share_is_charged_once_while_either_is_kept() {
        let data = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../data/icc/sRGB2014.icc"
        ));
        let profile = Arc::new(Profile::parse(data).expect("the profile this project ships"));
        let bytes = profile.held_bytes();
        let budget = Arc::new(AtomicUsize::new(bytes.saturating_add(bytes / 2)));
        let memo = DocumentMemo::new(budget);
        let document = Document::open(
            b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n"
                .to_vec(),
        )
        .expect("recovered");
        let keys = [5, 6].map(|number| ProfileKey::Space(ObjectId::new(number, 0), None));
        for key in keys {
            let space = ColourSpace::Icc {
                profile: profile.of_its_own(),
            };
            memo.keep_profile(&document, key, &space, &[]);
        }
        assert_eq!((memo.report().profiles, memo.report().bytes), (2, bytes));

        // The first bears the charge. What its leaving frees is nothing, and the other bears it.
        let mut held = memo.held();
        assert_eq!(held.without_the_profile(0), 0);
        assert_eq!(held.profiles[0].bytes, bytes);
        assert_eq!(held.without_the_profile(0), bytes);
    }
}
