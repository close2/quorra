//! The bytes one interpretation may keep — its display list and what is read off it — and what
//! each mark costs.
//!
//! # Why this, and not a count, is what bounds a run
//!
//! A content stream is a program, and what it can exhaust is memory: time it can only spend, and
//! spending time is the person's to stop (ADR 0657, ADR 0241). So no count of operators refuses a
//! page (ADR 1809), and this budget is the one that has to see every route by which a run keeps
//! something. An operator's cost in memory is not one thing: a `re f` is one command; a tiling
//! cell is replayed once per site, and each copy carries the cell's clips; a form invoked a million
//! times builds its path a million times; and a Type 3 glyph inside a Type 3 glyph inside a tiling
//! pattern multiplies all of them. The corpus's `ContentStreamCycleType3insideType3.pdf` builds
//! 3.93 million commands and **2.05 million clips**, 1.15 GiB of list for a 2440-byte file (ADR
//! 1507). Principle 3 asks for "\[e]xplicit memory and time budgets" against "pathological
//! content", and a bound in the unit of the work is the memory one.
//!
//! # What is charged, and when
//!
//! The loop compares its operator count against [`ListBudget::next_check`], and only when it is
//! reached does the slow path run — every [`CHECK_EVERY`] operators. So an ordinary operator pays
//! nothing for this bound beyond that one comparison, and no mark pays anything as it is drawn
//! (ADR 1507 section 2). The slow path charges, from the list's and the readback's own counts:
//!
//! - **each command added since the last check**, at a command's own size, and each stroke's dash
//!   array, which the stroke cloned when it was made — counted by the list as it is given the
//!   stroke, so a dash set and restored between two checks is charged (ADR 5848). What is counted is every command the list
//!   was ever given (`DisplayList::commands_pushed`), so a run wrapped into one group, a soft mask
//!   or a knockout is charged for each of its elements and for the group, whether or not a check
//!   fell while they were drawn (ADR 5607);
//! - **each clip added since**, at its own size and its path's, which it owns and which a
//!   tiling's copy clones — walking the table from where the last check stopped, so neither the
//!   places that add one nor the copies a cell's replication makes can miss a route;
//! - **what the readback gained since**: the text, one placement per code shown, and one span per
//!   marked-content section closed with something to record, with the strings a span copies out of
//!   its property list — none of which is a mark, and all of which a run re-reading one form
//!   keeps once per reading (ADR 1810).
//!
//! **A glyph's outline is charged at its first show on the page** (ADR 10662): every show after it
//! shares the one path, so a page of text pays each outline once however many glyphs it shows and
//! however many fonts it names. A stroked glyph is stroked from a path of its own, and each is charged.
//!
//! Two charges are made where the thing is made rather than at the check, because one operator can
//! be the whole budget: **a painted path's segments**, at the painting operator, once however many
//! commands share the path (`Interpreter::charge_painted`); and **a tiling's copies**, every
//! command and every element inside each, before the next copy is made — or, where its sites are
//! joined into blocks, every segment of a row of them before the row is laid (ADR 10202). A third operator can be
//! the whole budget too — **a show string**, one `TJ` holding any number of glyphs — so a show asks
//! the bound every [`CHECK_EVERY`] glyphs, counted across its strings, and stops where it is spent
//! (ADR 5607).
//!
//! **What the run holds outside the list is asked at every check** ([`held_bytes`]): the path under
//! construction and the text object's clip, which become marks or a clip only at an operator that
//! may never come. They are asked as bytes about to be added, not charged, since a path ended by
//! `n` keeps nothing.
//!
//! A run may therefore pass the bound by what [`CHECK_EVERY`] operators or glyphs add before it is
//! asked — one tiling copy at most, since replication asks before every copy.
//!
//! **The presses a page names are charged to the same bound** (ADR 2532). A press is a megabyte
//! and a half of grids ([`crate::colour::PRESS_BYTES`]) and, for a profile that converts in, whatever
//! that profile can hold, and a page may
//! name a profile per group, so what they hold is one more thing a page can exhaust. They are
//! not part of [`ListBudget::charged`], which stays the list's and the readback's; `list_past`
//! adds what [`crate::colour::Presses::bytes_held`] answers to it, so a page whose list and
//! presses together pass [`MAX_LIST_BYTES`] is refused by the same [`Unsupported::ListBytes`],
//! whose `charged` then counts both. The meshes the page's shadings hold — triangles, patches and the lattices a
//! bending patch's colours are converted at — are charged the same way, from
//! `shading::Cache::mesh_bytes_held` (ADR 2546). The presses are also refused one by one at admission, by
//! `Presses::within`, so that a press which would not fit is never sampled.
//!
//! Image samples are not charged to this line: they are shared through an `Arc` by every copy, and
//! each distinct raster is charged once to its own line of the page's resident account
//! (`super::resident`, ADR 4486), which this bound's check asks beside it. What is charged is an estimate of the
//! allocation, not the allocator's own count, and it is a function of the document alone, which
//! is what lets the refusal be the same on every machine — `interpret` stays a pure function of
//! the bytes (`CLAUDE.md`, "`pdf_syntax::Document` stays immutable").

use std::mem::size_of;

use pdf_render::display_list::Clip;
use pdf_render::geom::PathCommand;
use pdf_render::{ClipId, Command, JoinedCell, Paint};

use super::Interpreter;
use super::report::Unsupported;

/// Most bytes one interpretation may keep in its display list and its readback (ADRs 1507, 1810):
/// the cap of the list's line in the page's resident account (ADR 4485, `super::resident`).
///
/// **The value is the confined worker's, and it is half of it.** The worker that interprets a
/// page runs under `pdf_sandbox`'s `INTERPRETER_ADDRESS_SPACE_LIMIT` of 4 GiB, which is the
/// machine's answer to "is this a resource problem": a list that fits under it can be drawn, and
/// one that does not kills the worker. Two gibibytes leaves the other half for what is alive
/// beside the list at its largest — the frame or the encoded list that crosses to the host (ADR
/// 0607), or a second interpretation where a check keeps two. What else the page keeps alive beside
/// the list — its rasters, its fonts, its colour tables and its saved states — is not left to that
/// half: it is charged to the same account as the list, whose total is the worker's ceiling less a
/// stated headroom ([`super::resident::RESIDENT_BYTES`]), so a page the worker could not hold is
/// refused by name before the kill whichever of them fills it.
///
/// **What it admits, measured.** The project owner's A1 engineering drawing,
/// `demo_heavy_engineering_A1.pdf` (28 992 250 operators in one stream, 4 408 405 commands),
/// charges 740.1 MiB with its painted paths counted, and stood at 504.7 MiB of the earlier 512 MiB
/// with them uncounted — under it by 1.4%, and only because a path's segments were left to an
/// operator count (ADR 1810). Its interpretation peaks at 1.23 GiB resident.
/// `examples/display_list_census` over the first page of 90 150 documents found the largest list
/// a corpus page builds inside every other bound at 214.3 MiB, uncounted paths again (ADR 1507).
/// The cycle this budget exists for is refused at it, with the same report.
///
/// A charge past the bound stops the run — every enclosing stream stops at its next operator, and a
/// tiling stops before its next copy — and is reported once, as [`Unsupported::ListBytes`] with
/// the charge and the bound.
pub const MAX_LIST_BYTES: usize = 2 << 30;

thread_local! {
    /// The bound a caller lowered for the interpretations it makes on this thread.
    static LOWERED: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// A bound on the list below [`MAX_LIST_BYTES`], in force for every interpretation a caller makes
/// on its own thread inside [`ListBound::during`] (ADR 5607).
///
/// **It can only lower the bound**: a value above [`MAX_LIST_BYTES`] is that bound, so nothing a
/// host does with it admits a list the worker could not hold. What it is for is a test that asks
/// what the bound does at its edge with a fixture of megabytes rather than gibibytes — the shape
/// of [`super::divide::Division::during`]. A divided read's pieces run on other threads and do
/// not see it, so such a test reads the page whole ([`super::divide::Division::NEVER`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListBound(pub usize);

impl ListBound {
    /// Runs `run` with this bound in force on this thread, and restores the one before after.
    pub fn during<T>(self, run: impl FnOnce() -> T) -> T {
        struct Restore(Option<usize>);
        impl Drop for Restore {
            fn drop(&mut self) {
                let previous = self.0;
                // A thread being torn down has no slot to restore.
                let _ = LOWERED.try_with(|slot| slot.set(previous));
            }
        }
        // not a repair: a thread being torn down has no previous bound, and none is restored.
        let _restore = Restore(
            LOWERED
                .try_with(|slot| slot.replace(Some(self.0)))
                .ok()
                .flatten(),
        );
        run()
    }
}

/// The bound in force: [`MAX_LIST_BYTES`], or what a [`ListBound`] lowered it to.
fn bound() -> usize {
    // not a repair: a thread-local setting of this reader's caller, not a value the file states.
    LOWERED
        .try_with(std::cell::Cell::get)
        .ok()
        .flatten()
        .map_or(MAX_LIST_BYTES, |lowered| lowered.min(MAX_LIST_BYTES))
}

/// A command's own size, before anything it carries.
pub(super) const COMMAND_BYTES: usize = size_of::<Command>();

/// How many operators run between two charges of the list.
///
/// Small enough that the overshoot is a few kilobytes on an honest page, and large enough that the
/// slow path runs for one operator in sixty-four (ADR 1507 section 2).
const CHECK_EVERY: usize = 64;

/// How far a text object's clip may grow, in segments, before a show asks the bound again
/// whatever its glyph count: a mebibyte of [`PathCommand`]s.
///
/// §9.3.6 Table 104's modes 4 to 7 copy each glyph's whole outline into the clip, transformed, and
/// one outline may be a hundred thousand segments, so [`CHECK_EVERY`] glyphs between two asks could
/// add 64 such outlines, past a hundred megabytes, uncharged (review 2498's R14). Asked as the clip
/// passes each mebibyte, one show passes the bound by at most a mebibyte and one glyph's outline.
/// An honest text clip of a few thousand glyphs grows by kilobytes between glyph checks and never
/// reaches this; one that does pays one ask per mebibyte it copied, against the copy itself
/// (ADR 8784).
const CLIP_SEGMENTS_BETWEEN_ASKS: usize = (1 << 20) / size_of::<PathCommand>();

/// How large one glyph's outline is before the bound is asked for it alone: 16 KiB, so that
/// [`CHECK_EVERY`] glyphs under it add a mebibyte at most.
const GLYPH_BYTES_ASKED_AT: usize = 16 << 10;

/// What one interpretation has charged to its display list.
///
/// `Copy` so that a checkpoint (`Interpreter::checkpoint`) carries it as it carries the operator
/// count: a run rolled back to the end of its content stream has charged what it had charged
/// there.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ListBudget {
    /// Bytes charged so far.
    charged: usize,
    /// How many commands the list had ever been given ([`pdf_render::DisplayList::commands_pushed`])
    /// when it was last charged — a count that wrapping a run into a group never lowers, so a
    /// group's elements are charged whether or not a check fell while they were drawn (ADR 5607).
    commands_seen: usize,
    /// How many dash-array elements the list's strokes had carried
    /// ([`pdf_render::DisplayList::dash_elements_pushed`]) when it was last charged: each stroke's
    /// own dash, charged once (review 2491's Q11, ADR 5848).
    dash_seen: usize,
    /// Glyphs shown since the last check, so that one show string — or one `TJ` of many — asks
    /// the bound every [`CHECK_EVERY`] glyphs as the loop asks it every [`CHECK_EVERY`] operators
    /// (ADR 5607).
    glyphs_since_check: usize,
    /// How many entries of the list's clip table have been charged — the table only grows.
    clips_charged: usize,
    /// How many segments the text clip under construction held when a show last asked the bound,
    /// so that a clip growing by outlines past [`CLIP_SEGMENTS_BETWEEN_ASKS`] asks before
    /// [`CHECK_EVERY`] glyphs have passed (ADR 8784).
    clip_at_ask: usize,
    /// The operator count at which the loop next asks this bound.
    next_check: usize,
    /// How much of each part of the readback has been charged, which only ever grows but for
    /// `truncate_readback` — and a readback that shrank is charged again only past where it was.
    readback_seen: Readback,
    /// Whether the refusal has been reported, so it is reported once.
    reported: bool,
    /// The share of [`MAX_LIST_BYTES`] the other pieces of a divided read hold, which this one
    /// may not spend (ADR 1880); zero for a run that is the whole page.
    held_back: usize,
}

impl ListBudget {
    /// Bytes charged so far — [`crate::Interpretation::list_bytes`].
    pub(super) const fn charged(self) -> usize {
        self.charged
    }

    /// The operator count at which the loop next asks this bound.
    pub(super) const fn next_check(self) -> usize {
        self.next_check
    }

    /// The budget of one of `pieces` pieces of a page's stream, whose list begins with `clips`
    /// clips another piece charged (ADR 1880).
    ///
    /// Each piece may spend its share of the bound and no more, so that `pieces` lists built at
    /// once cannot together hold more than one page's bound; a piece that reaches its share
    /// ends the division and the page is read whole, where the bound is the page's again.
    pub(super) fn for_piece(pieces: usize, clips: usize) -> Self {
        // not a repair: an arithmetic guard on this reader's own budget, not a value the file
        // states.
        let share = MAX_LIST_BYTES.checked_div(pieces).unwrap_or(MAX_LIST_BYTES);
        Self {
            clips_charged: clips,
            held_back: MAX_LIST_BYTES.saturating_sub(share),
            ..Self::default()
        }
    }

    /// Whether this charge, the share the other pieces hold back, the `presses` the page has
    /// named and `more` bytes about to be added pass [`MAX_LIST_BYTES`] (ADR 2532).
    fn passes(self, presses: usize, more: usize) -> bool {
        self.charged
            .saturating_add(self.held_back)
            .saturating_add(presses)
            .saturating_add(more)
            > bound()
    }

    /// Counts one glyph shown, and answers whether the bound is to be asked before the next:
    /// once every [`CHECK_EVERY`] glyphs, however the show strings divide them, and sooner where
    /// the text clip under construction, `clip` segments now, has grown by
    /// [`CLIP_SEGMENTS_BETWEEN_ASKS`] since the last ask (ADR 8784).
    pub(super) const fn glyph_due(&mut self, clip: usize) -> bool {
        self.glyphs_since_check = self.glyphs_since_check.saturating_add(1);
        // A clip shorter than at the last ask is a later text object's, which starts its own
        // count.
        if clip < self.clip_at_ask {
            self.clip_at_ask = clip;
        }
        if self.glyphs_since_check < CHECK_EVERY
            && clip.saturating_sub(self.clip_at_ask) < CLIP_SEGMENTS_BETWEEN_ASKS
        {
            return false;
        }
        self.glyphs_since_check = 0;
        self.clip_at_ask = clip;
        true
    }

    /// Whether the bound was reached.
    pub(super) const fn reached(self) -> bool {
        self.reported
    }

    /// Adds a later piece's charge to this one's, less `returned` bytes of clips and glyph
    /// outlines the joined list already held, and takes the joined list's lengths as seen (ADR 1880): its commands and
    /// their dash elements ever pushed, and its clips.
    pub(super) fn absorb(
        &mut self,
        piece: Self,
        returned: usize,
        (commands, dash): (usize, usize),
        clips: usize,
    ) {
        self.charged = self
            .charged
            .saturating_add(piece.charged)
            .saturating_sub(returned);
        self.commands_seen = commands;
        self.dash_seen = dash;
        self.clips_charged = clips;
        self.held_back = 0;
        // The readback a piece charged is moved with it (the last piece's text), so what it saw
        // is seen.
        let seen = piece.readback_seen;
        let own = &mut self.readback_seen;
        own.text = own.text.max(seen.text);
        own.placed = own.placed.max(seen.placed);
        own.described = own.described.max(seen.described);
        own.artifacts = own.artifacts.max(seen.artifacts);
        own.marked = own.marked.max(seen.marked);
        own.associated = own.associated.max(seen.associated);
    }
}

/// How long each part of an interpretation's readback is: its text in bytes, and its placements
/// and spans in entries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Readback {
    text: usize,
    placed: usize,
    described: usize,
    artifacts: usize,
    marked: usize,
    associated: usize,
}

/// An `Arc`'s two reference counts, which sit in front of what it shares.
const ARC_COUNTS: usize = elements(2, size_of::<usize>());

/// What a run holds outside its list between two checks: a path under construction, and a text
/// object's clip with one entry per glyph it composited (ADR 5607) — `path` and `clip` in
/// segments, `composited` in glyphs.
pub(super) const fn held_bytes(path: usize, clip: usize, composited: usize) -> usize {
    elements(path.saturating_add(clip), size_of::<PathCommand>()).saturating_add(elements(
        composited,
        size_of::<Option<pdf_render::geom::Rect>>(),
    ))
}

/// The page's memory as it would stand with some bytes more ([`Interpreter::list_with`]).
struct ListWith {
    /// What the presses and the shadings' meshes hold beside the list.
    presses: usize,
    /// The page's whole resident account.
    lines: super::resident::ResidentLines,
    /// Whether the list's own bound is passed.
    past_the_list: bool,
    /// Whether the account's total is.
    past_the_account: bool,
}

/// `count` elements of `size` bytes each.
const fn elements(count: usize, size: usize) -> usize {
    count.saturating_mul(size)
}

/// A stroke's dash array, which every copy of the command clones.
fn dash_bytes(stroke: &pdf_render::Stroke) -> usize {
    elements(stroke.dash_array.len(), size_of::<f32>())
}

/// A command a tiling's replication has copied: its own size and every element it carries.
///
/// The copy shares its paths with the cell; it clones a group's elements, and it makes a new
/// shading wherever the paint is one, displaced with the geometry.
fn copied_bytes(command: &Command) -> usize {
    match command {
        Command::Fill { paint, .. } => COMMAND_BYTES.saturating_add(shading_bytes(paint)),
        Command::Stroke { paint, stroke, .. } => COMMAND_BYTES
            .saturating_add(shading_bytes(paint))
            .saturating_add(dash_bytes(stroke)),
        Command::Group { commands, .. } => commands.iter().fold(COMMAND_BYTES, |total, element| {
            total.saturating_add(copied_bytes(element))
        }),
        Command::Shaped { object, shape } => COMMAND_BYTES
            .saturating_add(copied_bytes(object))
            .saturating_add(copied_bytes(shape)),
        // An image's samples are shared by every copy, and a kind added later costs itself.
        _ => COMMAND_BYTES,
    }
}

/// The new shading a copy's paint carries, where it is one.
fn shading_bytes(paint: &Paint) -> usize {
    match paint {
        Paint::Shading(_) => ARC_COUNTS.saturating_add(size_of::<pdf_render::shading::Shading>()),
        _ => 0,
    }
}

/// A glyph's outline behind its `Arc`.
pub(super) fn outline_bytes(outline: &pdf_render::geom::Path) -> usize {
    ARC_COUNTS
        .saturating_add(size_of::<pdf_render::geom::Path>())
        .saturating_add(elements(outline.commands().len(), size_of::<PathCommand>()))
}

/// A clip and the path it owns.
pub(super) fn clip_bytes(clip: &Clip) -> usize {
    size_of::<Clip>().saturating_add(elements(
        clip.path.commands().len(),
        size_of::<PathCommand>(),
    ))
}

impl Interpreter<'_> {
    /// Charges a path about to be painted: its segments, which the command that keeps it holds.
    ///
    /// Charged at the painting operator rather than at the check, because a command does not say
    /// whether its path is the one a glyph's every occurrence shares, which is charged at the
    /// glyph's first show ([`Self::charge_outline`]), or one this run just built, which is every
    /// path that comes here. `B` and `b` paint one path twice and charge it once. A path under hidden
    /// optional content is charged and then not kept, which errs towards refusing sooner.
    pub(super) fn charge_painted(&mut self, path: &pdf_render::geom::Path) {
        let bytes = elements(path.commands().len(), size_of::<PathCommand>());
        self.list_budget.charged = self.list_budget.charged.saturating_add(bytes);
    }

    /// Charges a glyph's outline, at its first show on this page ([`Interpreter::outline_of`]).
    pub(super) fn charge_outline(&mut self, outline: &pdf_render::geom::Path) {
        self.charge_glyph(outline_bytes(outline));
    }

    /// Charges the copy of a glyph's outline a stroke is made of: in user space, so that every
    /// stroked glyph has its own (§9.3.6, ADR 10662).
    pub(super) fn charge_stroked_glyph(&mut self, stroked: &pdf_render::geom::Path) {
        self.charge_glyph(outline_bytes(stroked));
    }

    /// Charges `bytes` a glyph adds to the list, and asks the bound at once where they are many.
    ///
    /// One outline may be a hundred thousand segments, so [`CHECK_EVERY`] glyphs between two asks
    /// could add a hundred megabytes, as they could to a text clip ([`CLIP_SEGMENTS_BETWEEN_ASKS`]).
    /// An honest glyph is a few kilobytes and pays the comparison.
    fn charge_glyph(&mut self, bytes: usize) {
        self.list_budget.charged = self.list_budget.charged.saturating_add(bytes);
        if bytes > GLYPH_BYTES_ASKED_AT {
            // Spent stays spent: the show stops before its next glyph (`glyph_spent_the_list`).
            let _refused = self.list_past(0);
        }
    }

    /// What a block of joined sites is charged: its segments, as though no other block shared its
    /// path, since each is drawn wherever the path is kept (ADR 10202).
    pub(super) const fn joined_bytes(segments: usize) -> usize {
        elements(segments, size_of::<PathCommand>())
    }

    /// The most that laying `sites` sites of `joined` in at most `blocks` blocks adds to the charge.
    ///
    /// The sites' segments ([`Self::joined_bytes`]), and what the list is then found to have
    /// gained: a block's commands, its clips and the paths those own. An image is counted a
    /// command a site, which is what a block the fill's edge crosses lays.
    pub(super) fn laid_bytes(joined: &JoinedCell, sites: usize, blocks: usize) -> usize {
        let holds = joined.holds();
        let segments = joined.segments().max(1).saturating_add(holds.clip_segments);
        let a_block = elements(holds.commands, COMMAND_BYTES)
            .saturating_add(elements(holds.clips, size_of::<Clip>()));
        Self::joined_bytes(sites.saturating_mul(segments))
            .saturating_add(elements(sites.saturating_mul(holds.images), COMMAND_BYTES))
            .saturating_add(blocks.saturating_mul(a_block))
    }

    /// Charges the sites a tiling is about to state as joined paths ([`Self::joined_bytes`]).
    pub(super) fn charge_joined(&mut self, segments: usize) {
        let bytes = Self::joined_bytes(segments);
        self.list_budget.charged = self.list_budget.charged.saturating_add(bytes);
    }

    /// Charges the last `copied` commands of the list, which a tiling's replication just made.
    pub(super) fn charge_copied(&mut self, copied: usize) {
        let commands = self.list.commands();
        let from = commands.len().saturating_sub(copied);
        // The copies' own top-level dashes, which the list counted as they were pushed.
        // not a repair: a slice of this reader's own command list, not a value the file states.
        let dashes =
            commands
                .get(from..)
                .unwrap_or_default()
                .iter()
                .fold(0_usize, |total, command| match command {
                    Command::Stroke { stroke, .. } => total.saturating_add(stroke.dash_array.len()),
                    _ => total,
                });
        // not a repair: a slice of this reader's own command list, not a value the file states.
        let bytes = commands
            .get(from..)
            .unwrap_or_default()
            .iter()
            .fold(0_usize, |total, command| {
                total.saturating_add(copied_bytes(command))
            });
        let budget = &mut self.list_budget;
        budget.charged = budget.charged.saturating_add(bytes);
        // Charged here in full, so the next check does not charge them again as drawn.
        budget.commands_seen = budget.commands_seen.saturating_add(copied);
        budget.dash_seen = budget.dash_seen.saturating_add(dashes);
    }

    /// The loop's slow path: charges what the list gained since the last check and says whether
    /// it has spent [`MAX_LIST_BYTES`], reporting the refusal the first time it has.
    ///
    /// `held` is what the run holds that is not in the list yet ([`held_bytes`]): the path under
    /// construction and the text object's clip, each of which grows by an operator or a glyph and
    /// is charged only when it is painted or becomes a clip — an operator that may never come.
    /// They are asked as bytes about to be added rather than charged, because a path ended by `n`
    /// is freed and keeps nothing (review 2491's Q02, ADR 5607).
    pub(super) fn list_spent(&mut self, held: usize) -> bool {
        self.charge_gained();
        self.list_budget.next_check = self.operations.saturating_add(CHECK_EVERY);
        self.list_past(held)
    }

    /// Whether the read ahead this run is ([`crate::progress::Speculation`]) has been cancelled,
    /// asked on the loop's slow path beside the list's budget. A cancelled run stops as a spent
    /// one does — every operator after this one, here and in every enclosing stream, stops at once
    /// — and reports nothing: its caller cancelled it and drops what it made (ADR 4227).
    pub(super) fn abandoned(&mut self) -> bool {
        if !crate::progress::abandoned() {
            return false;
        }
        self.list_budget.next_check = 0;
        true
    }

    /// Charges what the list gained after the run's last check, so that
    /// [`crate::Interpretation::list_bytes`] is the whole list's charge. The run is over and cut
    /// nothing, so there is no refusal to report here.
    pub(super) fn settle_list_charge(&mut self) {
        self.charge_gained();
    }

    /// Charges the commands and clips the list gained since the last charge.
    fn charge_gained(&mut self) {
        let count = self.list.commands_pushed();
        let dash = self.list.dash_elements_pushed();
        let budget = &mut self.list_budget;
        let added = count.saturating_sub(budget.commands_seen);
        let dashes = dash.saturating_sub(budget.dash_seen);
        budget.charged = budget
            .charged
            .saturating_add(elements(added, COMMAND_BYTES))
            .saturating_add(elements(dashes, size_of::<f32>()));
        budget.commands_seen = count;
        budget.dash_seen = dash;
        self.charge_clips();
        self.charge_readback();
    }

    /// Charges what the readback gained since the last charge: each part's new entries at their
    /// own size, and a described span's strings, which it copies out of its property list on every
    /// reading of the stream that states it.
    fn charge_readback(&mut self) {
        let seen = self.list_budget.readback_seen;
        let now = self.readback();
        // not a repair: a slice of this reader's own list, not a value the file states.
        let strings = self
            .described
            .get(seen.described..)
            .unwrap_or_default()
            .iter()
            .fold(0_usize, |total, described| {
                [&described.alt, &described.expansion, &described.language]
                    .into_iter()
                    .flatten()
                    .fold(total, |total, string| total.saturating_add(string.len()))
            });
        let gained =
            |now: usize, seen: usize, size: usize| elements(now.saturating_sub(seen), size);
        let bytes = [
            gained(now.text, seen.text, 1),
            gained(now.placed, seen.placed, size_of::<super::Placed>()),
            gained(
                now.described,
                seen.described,
                size_of::<crate::accessibility::Described>(),
            ),
            gained(
                now.artifacts,
                seen.artifacts,
                size_of::<super::ArtifactSpan>(),
            ),
            gained(now.marked, seen.marked, size_of::<super::MarkedSpan>()),
            gained(
                now.associated,
                seen.associated,
                size_of::<(std::ops::Range<usize>, crate::attachment::Attachment)>(),
            ),
            strings,
        ]
        .into_iter()
        .fold(0_usize, usize::saturating_add);
        let budget = &mut self.list_budget;
        budget.charged = budget.charged.saturating_add(bytes);
        // A part that shrank is charged again only past its longest, which is what was allocated.
        budget.readback_seen = Readback {
            text: seen.text.max(now.text),
            placed: seen.placed.max(now.placed),
            described: seen.described.max(now.described),
            artifacts: seen.artifacts.max(now.artifacts),
            marked: seen.marked.max(now.marked),
            associated: seen.associated.max(now.associated),
        };
    }

    /// How long each part of the readback is now.
    fn readback(&self) -> Readback {
        Readback {
            text: self.text.len(),
            placed: self.text_layer.len(),
            described: self.described.len(),
            artifacts: self.artifacts.len(),
            marked: self.marked.len(),
            associated: self.associated.len(),
        }
    }

    /// What the page would hold with `more` bytes on top of what is charged, and which of its two
    /// bounds that passes.
    fn list_with(&self, more: usize) -> ListWith {
        // The presses this page has named are held beside its list and are charged to the same
        // bound (ADR 2532). A table the presses poisoned is read as holding nothing: the poison
        // is reported by the colour paths that meet it, and a figure that cannot be read must
        // not stop a page on its account.
        // The meshes its shadings hold are charged beside them, for the same reason: each is
        // bounded alone and a page can paint many (ADR 2546).
        // not a repair: this reader's own byte count, not a value the file states.
        let presses = self
            .presses
            .bytes_held()
            .unwrap_or(0)
            .saturating_add(self.shadings.mesh_bytes_held());
        // The list's line and the rest of the page's resident account, asked together: the list
        // keeps its own cap, and every line together keeps the account's total (ADR 4485).
        // The account holds back its own share for the other pieces of a divided read, so the
        // list's line here is this piece's own charge (ADR 1880).
        let lines = self
            .resident
            .own_lines(self.list_budget.charged.saturating_add(more), presses);
        ListWith {
            presses,
            lines,
            past_the_list: self.list_budget.passes(presses, more),
            past_the_account: self.resident.passes(lines),
        }
    }

    /// Whether [`Self::list_past`] would refuse `more` bytes, asked without spending the page: a
    /// joined tiling asks it row by row for how many rows there is room for.
    pub(super) fn list_would_pass(&self, more: usize) -> bool {
        let with = self.list_with(more);
        with.past_the_list || with.past_the_account
    }

    /// Whether `more` bytes on top of what is charged would pass [`MAX_LIST_BYTES`] — asked
    /// before a tiling's next copy, so the copy that would cross the bound is not made.
    pub(super) fn list_past(&mut self, more: usize) -> bool {
        let budget = self.list_budget;
        let ListWith {
            presses,
            lines,
            past_the_list,
            past_the_account,
        } = self.list_with(more);
        if !past_the_list && !past_the_account {
            return false;
        }
        // Spent stays spent: every operator after this one, in this stream and in every stream
        // enclosing it, takes the slow path and stops at once.
        self.list_budget.next_check = 0;
        if !budget.reported {
            self.list_budget.reported = true;
            if past_the_list {
                self.note(Unsupported::ListBytes {
                    charged: budget.charged.saturating_add(presses).saturating_add(more),
                    bound: bound(),
                });
            } else {
                self.refuse_resident(lines);
            }
        }
        true
    }

    /// Charges every clip the table has gained since the last charge.
    fn charge_clips(&mut self) {
        let count = self.list.clip_count();
        while self.list_budget.clips_charged < count {
            let index = self.list_budget.clips_charged;
            // not a repair: an index into this reader's clip table, not a value the file states.
            let bytes = u32::try_from(index)
                .ok()
                .and_then(|index| self.list.clip(ClipId::new(index)))
                .map_or(0, clip_bytes);
            let budget = &mut self.list_budget;
            budget.charged = budget.charged.saturating_add(bytes);
            budget.clips_charged = index.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ListBudget, MAX_LIST_BYTES};

    /// The presses a page named count against the bound the list is held to: presses that fill
    /// it alone pass it with one more byte, and the same bytes in a list do the same.
    #[test]
    fn the_presses_a_page_named_are_charged_to_the_same_bound_as_its_list() {
        let list = ListBudget {
            charged: MAX_LIST_BYTES / 2,
            ..ListBudget::default()
        };
        assert!(
            !list.passes(MAX_LIST_BYTES / 2, 0),
            "exactly the bound is inside it"
        );
        assert!(
            list.passes(MAX_LIST_BYTES / 2, 1),
            "one byte more is past it"
        );
        assert!(
            list.passes(MAX_LIST_BYTES / 2 + 1, 0),
            "a press charge alone moves the verdict"
        );
        assert!(!ListBudget::default().passes(MAX_LIST_BYTES, 0));
        assert!(ListBudget::default().passes(MAX_LIST_BYTES, 1));
    }

    /// A divided read's held-back share is still counted beside the presses.
    #[test]
    fn a_pieces_held_back_share_counts_beside_the_presses() {
        let piece = ListBudget::for_piece(4, 0);
        let share = MAX_LIST_BYTES / 4;
        assert!(!piece.passes(share, 0));
        assert!(piece.passes(share + 1, 0));
    }
}
