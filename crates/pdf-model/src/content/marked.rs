//! Marked-content sections: §8.11's optional-content visibility and §14.9's accessibility
//! entries.
//!
//! A `BMC`/`BDC` … `EMC` section hangs three independent things off one nesting — whether
//! what follows marks the page, what a reader copies from it, and what a screen reader says
//! about it — and the types here are that nesting's state.

use pdf_render::display_list::Command;
use pdf_render::geom::{Point, Rect, Transform};
use pdf_render::paint::Color;
use std::collections::BTreeSet;
use std::sync::Arc;

use pdf_syntax::{Dictionary, Object, ObjectId};

use super::ledger::Marks;
use super::report::Unsupported;
use super::{GraphicsState, Interpreter};
use crate::transfer::Transfer;

/// §14.9.4's replacement text, with the §7.9.2.2.2 languages its escapes state, each beside the
/// byte offset in the text from which it governs.
pub(super) type Replacement = (String, Vec<(usize, String)>);

/// One open marked-content section, `BMC`/`BDC` to `EMC`.
///
/// Three independent things hang off the same nesting, which is why this is a struct rather
/// than a counter: §8.11.3.2's optional content decides whether what follows *marks the page*,
/// §14.9.4's replacement text decides what a reader *reads back* from it, and §14.9.3's and
/// §14.9.5's decide what a screen reader *says* about it. A section may be any, all or none.
#[derive(Debug, Clone, Default)]
pub(super) struct Marked {
    /// Whether this section's optional content is turned off.
    pub(super) hides: bool,
    /// Whether everything the section encloses is hidden: it [`Self::hides`], or it opened inside
    /// a section that does. Read only where the section states an `/MCID`, for
    /// [`super::report::MarkedSpan::presence`].
    pub(super) presence: super::report::Presence,
    /// Where in the readback this section's text began, for the two rules that need its extent.
    pub(super) starts_at: usize,
    /// §14.9.4's `/ActualText`, which replaces what the section reads back.
    pub(super) actual_text: Option<String>,
    /// The languages §7.9.2.2.2's escape sequences state inside [`Self::actual_text`], each with
    /// the byte offset in it from which the language governs; empty where it states none.
    pub(super) actual_text_languages: Vec<(usize, String)>,
    /// Where the page's records stood when the section opened, where it states an `/ActualText`:
    /// what was recorded since is what the replacement restates.
    pub(super) records: Option<super::text::RecordsMark>,
    /// Where the replacement before this section ended when the section opened: the one §14.9.4
    /// may make consecutive with this section's own. Kept from the opening because a section
    /// inside this one ends a replacement of its own, which this one's then takes the place of.
    pub(super) follows: Option<usize>,
    /// The structure element whose `/ActualText` [`Self::actual_text`] is, where it came from
    /// one that is an indirect object: §14.9.4 substitutes for the content the element
    /// encloses, once, so the second of its content items a page meets is replaced by nothing.
    pub(super) actual_text_owner: Option<ObjectId>,
    /// §14.9.3's `/Alt` and §14.9.5's `/E`, which replace what it is *spoken* as, and
    /// §14.9.2's `/Lang`, which says in what language.
    ///
    /// `None` where the section states none of the three, which is what keeps an untagged page
    /// from allocating anything.
    pub(super) described: Option<Accessible>,
    /// How many of the page's descriptions were recorded when a section with
    /// [`Self::described`] opened: those recorded since are inside it, which the ranges do not
    /// say where the section encloses no text.
    pub(super) descriptions_before: usize,
    /// How many elements' phrases the page had spoken when the section opened, as
    /// [`Self::descriptions_before`] counts the descriptions.
    pub(super) described_elements_before: usize,
    /// §14.8.2.2's `/Artifact` tag, with Table 363's property list where the section has one.
    pub(super) artifact: Option<crate::structure::Artifact>,
    /// §14.13.5's `/AF` tag: the files associated with the graphics objects it encloses.
    ///
    /// Empty for every other section, which is all of them in 967 of the 974 corpus documents.
    pub(super) associated: Vec<crate::attachment::Attachment>,
    /// §14.7.5.2's `/MCID`, where this section's property list states one.
    ///
    /// The identifier is what ties a run of page content to a structure element, and therefore
    /// to §14.8.2.5.1's logical content order — which is a different order from the one this
    /// interpreter reads the stream in, and the only reason it is recorded.
    pub(super) mcid: Option<i64>,
    /// Whether this section's tag is §14.8.2.5.3's `ReversedChars`.
    ///
    /// A flag per section rather than one on the interpreter, because the sections nest and
    /// what has to be undone at `EMC` is this one's contribution.
    pub(super) reversed: bool,
}

impl Marked {
    /// Whether the section records nothing but whether it hides: no `/MCID`, `/ActualText`,
    /// description, artifact, associated file or `ReversedChars` — so that where it opens and
    /// where it closes may fall in two pieces of a divided stream, with nothing between them that
    /// a join would have to carry (ADR 1894).
    pub(super) fn records_nothing(&self) -> bool {
        self.mcid.is_none()
            && self.actual_text.is_none()
            && self.described.is_none()
            && self.artifact.is_none()
            && self.associated.is_empty()
            && !self.reversed
    }
}

/// The structure elements whose one substitution a page's readback already carries, in the order
/// they were met.
///
/// ISO 32000-2 §14.9.3 and §14.9.4 substitute for all an element encloses at once, so the first of
/// its content items a page meets carries the text and the rest nothing. The order is what lets a
/// replaced section take back the substitutions made inside it: the text that carried them is gone,
/// so an item of such an element that stands outside the section is the first again (ADR 9713).
#[derive(Debug, Clone, Default)]
pub(super) struct ElementsMet {
    /// The elements, for the question whether one has been met.
    met: BTreeSet<ObjectId>,
    /// The same elements in the order they were met.
    order: Vec<ObjectId>,
}

impl ElementsMet {
    /// Whether `element` is met here for the first time.
    pub(super) fn insert(&mut self, element: ObjectId) -> bool {
        let first = self.met.insert(element);
        if first {
            self.order.push(element);
        }
        first
    }

    /// How many have been met.
    pub(super) fn len(&self) -> usize {
        self.order.len()
    }

    /// Forgets every element met after the first `len`.
    pub(super) fn truncate(&mut self, len: usize) {
        for element in self.order.drain(len.min(self.order.len())..) {
            self.met.remove(&element);
        }
    }
}

/// What [`Interpreter::clip_extent`] has worked out about one of the display list's clips.
///
/// Three states rather than two nested `Option`s, because the middle one is the surprising one:
/// **a clip chain that admits nothing is an answer** — §8.5.4 makes each `W` intersect what is
/// already there, so two paths that do not meet leave no pixel — and it is worth keeping so that
/// the walk is not repeated for every command inside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ClipExtent {
    /// No command inside a marked-content sequence has been clipped by this one yet.
    Unasked,
    /// The region it admits, or `None` where it admits none.
    Known(Option<Rect>),
}

/// One open marked-content sequence that stated an `/MCID`.
///
/// The two fields are the two questions §14.8.3.3 turns out to ask of a sequence, and they are
/// kept together because the second is only meaningful over the first's lifetime: what the
/// enclosed content *drew*, and whether any of what it enclosed this program **declined** to
/// draw. See [`Closed`] for why the second one is worth carrying.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct OpenSequence {
    /// §14.8.3.3's content rectangle so far, or `None` for a sequence that has drawn nothing.
    pub(super) extent: Option<Rect>,
    /// [`Interpreter::notes_raised`] at the moment this sequence opened.
    ///
    /// A high-water mark rather than a flag: a note raised anywhere between here and the `EMC`
    /// was raised *inside* this sequence, and one raised before it was not.
    notes_at_open: usize,
    /// Whether it is a content item of the structure (§14.7.5), and not a sequence whose extent is
    /// kept only because a ledger asks where its replacement's marks are.
    pub(super) item: bool,
    /// Whether a mark was made in it that its clip left nothing of.
    clipped: bool,
    /// Where the images lie that this reader could not draw, kept for a ledger alone.
    refused: Option<Rect>,
}

/// What one marked-content sequence turned out to be, at its `EMC`.
///
/// # Why the second field exists
///
/// §14.8.3.3 derives a structure element's content rectangle "from the shape of the enclosed
/// content", so an element whose enclosed content this program refused to draw has **no**
/// rectangle — not because the producer stated nothing and not because the sequence was empty,
/// but because the drawing did not happen. Those are three different facts and the extent alone
/// reports all three as `None`.
///
/// It is not a hypothetical distinction: with `pdf-sandbox-worker` absent, `issue5481.pdf`'s
/// `JPXDecode` image is refused, nine of its structure elements lose the only place they had, and
/// every instrument that counted them counted a smaller number with nothing able to say why
/// (ADR 0557, `doc/traps/instruments-and-reports.md` trap 16). ADR 0573.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Closed {
    /// §14.8.3.3's content rectangle, `[x0, y0, x1, y1]`, or `None` where nothing was drawn.
    pub(super) drawn: Option<[f32; 4]>,
    /// Whether any content the sequence enclosed produced an [`super::report::Unsupported`].
    pub(super) enclosed_a_refusal: bool,
    /// Whether a mark was made in it that its clip left nothing of.
    clipped: bool,
    /// Where the images lie that this reader could not draw, `[x0, y0, x1, y1]`.
    refused: Option<[f32; 4]>,
}

impl Closed {
    /// What the sequence's marks came to, for the text that stands for them.
    pub(super) fn marks(&self) -> Marks {
        match (self.drawn, self.refused) {
            (Some(drawn), _) => Marks::Within(drawn),
            (None, Some(place)) => Marks::Refused(Some(place)),
            (None, None) if self.clipped => Marks::ClippedAway,
            (None, None) if self.enclosed_a_refusal => Marks::Refused(None),
            (None, None) => Marks::Nothing,
        }
    }
}

/// §14.9's three spoken-form entries as one section states them.
#[derive(Debug, Clone, Default)]
pub(super) struct Accessible {
    /// §14.9.3's `/Alt`, with the languages its §7.9.2.2.2 escapes state.
    pub(super) alt: Option<Replacement>,
    /// §14.9.5's `/E`, with the languages its §7.9.2.2.2 escapes state.
    pub(super) expansion: Option<Replacement>,
    /// §14.9.2's `/Lang`, already resolved through a structure element's ancestry; `Some("")`
    /// is §14.9.2.2's stated unknown language.
    pub(super) language: Option<String>,
    /// The structure element whose `/Alt` — or `/E`, where no `/Alt` is spoken — this section is
    /// spoken as, where the phrase came from the element rather than the property list: the
    /// identity that lets the page speak it once over all the element encloses.
    pub(super) phrase_owner: Option<ObjectId>,
}

impl Accessible {
    /// `None` where nothing was stated, so that a section with no accessibility entries costs
    /// no allocation and produces no span.
    fn or_nothing(self) -> Option<Self> {
        let stated = self.alt.is_some() || self.expansion.is_some() || self.language.is_some();
        stated.then_some(self)
    }
}

impl Interpreter<'_> {
    /// One elementary mark, with the §11.7.5.2 function in force when it was painted.
    ///
    /// The transfer is *not* applied to the mark's colour: ISO 32000-2 §11.7.5.3's NOTE puts the
    /// mapping "only when all colour compositing has been completed", and §11.7.5.2 chooses the
    /// function by the topmost object covering a point rather than by the object whose colour is
    /// being made. So the function rides on the mark instead, and a backend applies it once over
    /// the finished raster — `pdf_render::resolve_transfers`, ADR 1125.
    ///
    /// **Not recorded from inside a soft mask's group.** §11.7.5.2 is addressed throughout to
    /// "any given point on the page", and §11.5.3 makes such a group's result a luminosity, so no
    /// mark inside one is the topmost object anywhere on the page — it neither chooses a function
    /// nor occludes one (`Interpreter::transfer_for_mark` withholds the function for the same
    /// reason, ADR 0570).
    ///
    /// # A mark painted with overprinting that keeps a backdrop component
    ///
    /// §11.7.5.2's last paragraph:
    ///
    /// > If a graphics object is painted with overprinting enabled -that is, if the applicable
    /// > (stroking or nonstroking) overprint parameter in the graphics state is true -the
    /// > halftone and transfer function to use at a given point shall be determined
    /// > independently for each colour component. An object is opaque for a given component only
    /// > if overprinting yields the source colour (not the backdrop colour) for that component.
    ///
    /// Overprinting yields a backdrop component in this tree exactly where the mark carries
    /// §11.7.4.3's special mode, [`pdf_render::BlendMode::Overprint`]: a page or isolated group
    /// composited in `DeviceCMYK`, `OPM` 1 and a zero tint among the four
    /// (`Interpreter::overprint_blend`). Everywhere else §8.6.7 NOTE 1 has the parameter ignored
    /// on this device, which yields the source colour for every component.
    ///
    /// **On the screen**, an RGB device, the components §10.5's function maps are the device's
    /// three, and §11.7.4.2 says the group's four "are not the device's actual process
    /// colourants": each device component is converted from all four through §10.3's route — a
    /// profile's table, or the ink cube standing in for one, in which each of the four inks moves
    /// all three device components — so a component taken from the backdrop reaches all three.
    /// Asked independently for each, the answer is the same for all of them — opaque for none —
    /// and the page's default is used wherever such a mark is topmost. It still occludes, because
    /// its shape is unchanged. ADR 1279.
    ///
    /// **On §10.8.3's simulated press**, a CMYK device, the four *are* the device's components and
    /// a component taken from the backdrop is that one component alone, so the clause's answer
    /// differs per component: opaque for the components the mark paints, and not for the one it
    /// keeps. So the press's overprint decision says which components the mark is opaque for
    /// (`Interpreter::overprint_opaque_for`, set where the decision is made), and the channel
    /// carries that beside the mark's function: on the press each component it paints takes the
    /// function and each it keeps takes the page's default, and on the screen the mark is opaque
    /// for none, as above (ADR 3806).
    ///
    /// Asked only of a mark that carries a function, so a page that states none pays the one
    /// `Option` test it already paid.
    pub(super) fn draw_mark(&mut self, command: Command, transfer: Option<Arc<Transfer>>) {
        // A mark with no function on a page where none has been stated yet decides nothing: every
        // pixel it could occlude already takes the default. Asked before anything about the mark
        // is, so that the pages that state no transfer — all but a handful — pay two tests per
        // mark and not the per-component reading below; the launch gate's `opt_demo.pdf` counts
        // the difference in its first frame (`frame_kinstructions`).
        let recording = transfer.is_some() || self.transfers.is_live();
        if self.soft_mask_depth == 0 && recording {
            let overprinting = matches!(command.blend(), pdf_render::BlendMode::Overprint(_));
            let stroking = matches!(command, Command::Stroke { .. });
            let decided = self
                .overprint_opaque_for
                .get(usize::from(stroking))
                .and_then(Option::as_ref);
            let (transfer, opaque_for) = match (overprinting, decided) {
                (false, _) => (transfer, None),
                // The components the press's overprint decision found this mark opaque for.
                (true, Some(opaque_for)) => (transfer, Some(Arc::clone(opaque_for))),
                // An overprint no press decided — the screen's — is opaque for none.
                (true, None) => (None, None),
            };
            let map = transfer.map(|transfer| self.transfer_map(&transfer));
            self.transfers.push_opaque_for(map, opaque_for, &command);
        }
        self.draw(command);
    }

    /// One [`pdf_render::TransferMap`] per distinct [`Transfer`] the page has stated.
    ///
    /// §10.5's functions are evaluated here, at every eight-bit input, so that neither backend
    /// evaluates a PDF function and the two cannot disagree about what one means — the same
    /// bargain [`pdf_render::Ramp`] and `pdf_render::Transfer` strike. The sampling is *exact*:
    /// the value a map is asked about is one byte of a finished raster, and the table holds every
    /// byte there is.
    ///
    /// Memoised against the `Arc` the graphics state holds, because a page states a handful of
    /// transfers and paints thousands of marks under them.
    pub(super) fn transfer_map(
        &mut self,
        transfer: &Arc<Transfer>,
    ) -> Arc<pdf_render::TransferMap> {
        if let Some((_, map)) = self
            .transfer_maps
            .iter()
            .find(|(stated, _)| Arc::ptr_eq(stated, transfer))
        {
            return Arc::clone(map);
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 0..=255 before the cast, and NaN clamps to the low bound"
        )]
        // not a repair: a colour this reader computed, clamped to a byte, not a value the file
        // states.
        let byte = |out: f32| (out * 255.0).clamp(0.0, 255.0).round() as u8;
        let mut additive = [[0_u8; 256]; 3];
        let mut process = [[0_u8; 256]; 4];
        let mut nonprimary = [0_u8; 256];
        for index in 0..256_usize {
            #[expect(
                clippy::cast_precision_loss,
                reason = "an index of a 256-entry table is exactly representable in f32"
            )]
            let value = index as f32 / 255.0;
            let mapped = transfer.apply(Color {
                r: value,
                g: value,
                b: value,
                a: 1.0,
            });
            for (table, out) in additive.iter_mut().zip([mapped.r, mapped.g, mapped.b]) {
                if let Some(slot) = table.get_mut(index) {
                    *slot = byte(out);
                }
            }
            for (table, colourant) in process.iter_mut().zip(crate::transfer::Process::ALL) {
                if let Some(slot) = table.get_mut(index) {
                    *slot = byte(transfer.on_the_press(colourant, value));
                }
            }
            if let Some(slot) = nonprimary.get_mut(index) {
                *slot = byte(transfer.on_a_spot_colourant(value));
            }
        }
        let named = transfer
            .named_spot_colourants()
            .iter()
            .map(|(name, function)| {
                let mut table = [0_u8; 256];
                for (index, slot) in table.iter_mut().enumerate() {
                    #[expect(
                        clippy::cast_precision_loss,
                        reason = "an index of a 256-entry table is exactly representable in f32"
                    )]
                    let value = index as f32 / 255.0;
                    *slot = byte(Transfer::through(function.as_ref(), value));
                }
                (Arc::clone(name), table)
            })
            .collect();
        let map = Arc::new(
            pdf_render::TransferMap::from_samples(additive, process, nonprimary)
                .with_named_spots(named),
        );
        self.transfer_maps
            .push((Arc::clone(transfer), Arc::clone(&map)));
        map
    }

    /// Appends a drawing command, and records what it contributes to the sequence enclosing it.
    ///
    /// **The one route from the interpreter into the display list.** ISO 32000-2 §14.8.3.3 gives
    /// every block- and inline-level structure element a content rectangle and says where it comes
    /// from:
    ///
    /// > The content rectangle shall be derived from the shape of the enclosed content and defines
    /// > the bounds used for the layout of any included child elements.
    ///
    /// §14.8.5.4.5 states the derivation for the two cases that are marks rather than layout — a
    /// table cell's is "determined from the bounding box of all graphics objects in the cell's
    /// content", an illustration's the same — so unioning each command's bound as it is emitted is
    /// the standard's own construction and not an invention of this program. What it yields is
    /// recorded as [`super::report::MarkedSpan::drawn`], which is a *derived* extent and stays
    /// separate from Table 379's `/BBox`, the producer's own statement.
    ///
    /// # Two things the union is narrowed by, and one it is not
    ///
    /// The command's bound is intersected with its clip chain, because §14.8.5.4.3's rectangle
    /// encloses "visible" content and a mark outside the clip is painted nowhere. It is **not**
    /// narrowed by the page boundary here: §14.11.2.1's crop box is a fact about the page rather
    /// than about the command, and `viewer_core` already applies it to the stated rectangle in the
    /// one place that holds both (ADR 0301).
    ///
    /// And it is a **bound**: [`Command::device_bounds`] counts a curve's control points and a
    /// mitre's reach, so the rectangle is never smaller than the ink. That is the direction a
    /// focus ring has to err in.
    ///
    /// # What it costs
    ///
    /// One `std::vec::Vec::is_empty` per command on an untagged page, which is nearly every page, and that
    /// is the whole of what 885 of the corpus's 974 documents pay.
    ///
    /// On a tagged one it is a rectangle per command, and the A/B is this function with its body
    /// short-circuited, rebuilt, under callgrind — a stopwatch is the wrong instrument for a
    /// change this size (ADR 0312). Fifty interpretations of ISO 32000-2's page 101, a dense
    /// tagged page of text and vector graphics: **1236.7 M instructions without it and 1294.3 M
    /// with**, which is **1.15 M per page, 4.7% of what interpreting that page costs**. The same
    /// page interpreted once is 184.7 M against 185.8 M, and page *one* of the same document —
    /// the launch page, and the number `CLAUDE.md`'s startup rules bind — is 170.69 M against
    /// 170.93 M, **+0.14%**.
    ///
    /// Two thirds of the 1.15 M is the command's own bound and one third was the clip chain,
    /// before [`Interpreter::clip_extent`] stopped re-walking one that three hundred consecutive
    /// runs of a page share: with the chain walked per command it was 1.46 M rather than 1.15 M.
    /// The walk under both is [`pdf_render::geom::Path::hull`], computed once per distinct path
    /// and kept, so a page repeating one glyph outline pays for it once.
    pub(super) fn draw(&mut self, command: Command) {
        if !self.marking.is_empty() {
            let bounds = command.device_bounds(Transform::IDENTITY);
            let seen = match (bounds, command.clip()) {
                (Some(bounds), Some(clip)) => self
                    .clip_extent(clip)
                    .and_then(|region| bounds.intersection(region)),
                (bounds, _) => bounds,
            };
            if let Some(seen) = seen {
                if let Some(slot) = self.marking.last_mut() {
                    slot.extent = Some(match slot.extent {
                        None => seen,
                        Some(open) => open.union(seen),
                    });
                }
            } else if bounds.is_some()
                && let Some(slot) = self.marking.last_mut()
            {
                slot.clipped = true;
            }
        }
        self.list.push(command);
    }

    /// [`pdf_render::DisplayList::clip_bounds`], answered once per clip rather than per command.
    ///
    /// A clipping region is immutable once `add_clip` has returned its identifier and the table
    /// only grows, so an answer is good for the rest of the page — and a page states far fewer
    /// clips than it does commands: ISO 32000-2's page 6 wraps `q`/`W n`/`Q` around **303** text
    /// runs and states **one** region between them (ADR 0132 measured the same ratio for a
    /// different reason). Without this the chain was walked and mapped once per command, which
    /// was a third of what [`Interpreter::draw`] costs on a tagged page.
    ///
    /// Indexed rather than keyed, because [`pdf_render::ClipId`] *is* an index into that table.
    pub(super) fn clip_extent(&mut self, id: pdf_render::ClipId) -> Option<Rect> {
        let index = id.index();
        if self.clip_extents.len() <= index {
            self.clip_extents
                .resize(index.saturating_add(1), ClipExtent::Unasked);
        }
        if let Some(&ClipExtent::Known(known)) = self.clip_extents.get(index) {
            return known;
        }
        let answer = self.list.clip_bounds(id);
        if let Some(slot) = self.clip_extents.get_mut(index) {
            *slot = ClipExtent::Known(answer);
        }
        answer
    }

    /// Opens a sequence's extent, where the sequence stated an `/MCID` or where a ledger is to say
    /// where the marks a replacement stands for are ([`super::ledger::Replaced`]).
    pub(super) fn open_marking(&mut self, mcid: Option<i64>, is_replaced: bool) {
        let item = mcid.is_some();
        if item || self.asks_where(is_replaced) {
            self.marking.push(OpenSequence {
                extent: None,
                notes_at_open: self.notes_raised,
                item,
                clipped: false,
                refused: None,
            });
        }
    }

    /// Whether a ledger keeps where the marks of a sequence are, which it does where a replacement
    /// stands for them.
    const fn asks_where(&self, is_replaced: bool) -> bool {
        self.ledger.is_some() && is_replaced
    }

    /// Closes it, and hands the enclosing sequence what this one enclosed.
    ///
    /// The inner extent goes to the outer one because §14.8.3.3's rectangle is derived from *the
    /// enclosed* content, and a sequence that encloses another encloses its marks. §14.7.5.1.1
    /// forbids that nesting between two structure content items, so on a conforming file this
    /// branch never runs; it is what keeps a file that does it anyway from losing the marks.
    ///
    /// The refusal travels the same way and needs no propagation of its own: an enclosing
    /// sequence opened *before* the inner one, so a note raised inside the inner one is already
    /// past the outer one's mark.
    pub(super) fn close_marking(&mut self, mcid: Option<i64>, is_replaced: bool) -> Option<Closed> {
        (mcid.is_some() || self.asks_where(is_replaced))
            .then(|| self.close_extent())
            .flatten()
    }

    /// Opens the extent of a §14.7.5.3 object content item drawn by `Do`: a form or image
    /// `XObject` whose own `/StructParent` the structure tree claims.
    ///
    /// The same record a sequence with an `/MCID` keeps, because §14.8.3.3's content rectangle is
    /// derived "from the shape of the enclosed content" whichever of §14.7.5's routes made the
    /// content an element's, and a sequence inside the form encloses into it as into any other.
    pub(super) fn open_object_item(&mut self) {
        self.marking.push(OpenSequence {
            extent: None,
            notes_at_open: self.notes_raised,
            item: true,
            clipped: false,
            refused: None,
        });
    }

    /// Closes what [`Self::open_object_item`] opened.
    pub(super) fn close_object_item(&mut self) -> Option<Closed> {
        self.close_extent()
    }

    /// Pops the innermost open extent, handing what it enclosed to the one around it.
    fn close_extent(&mut self) -> Option<Closed> {
        let mine = self.marking.pop()?;
        if let Some(slot) = self.marking.last_mut() {
            let both = |one: Option<Rect>, other: Option<Rect>| match (one, other) {
                (Some(one), Some(other)) => Some(one.union(other)),
                (one, other) => one.or(other),
            };
            slot.extent = both(slot.extent, mine.extent);
            slot.refused = both(slot.refused, mine.refused);
            slot.clipped |= mine.clipped;
        }
        let sides = |rect: Rect| [rect.min.x, rect.min.y, rect.max.x, rect.max.y];
        Some(Closed {
            drawn: mine.extent.map(sides),
            enclosed_a_refusal: self.notes_raised > mine.notes_at_open,
            clipped: mine.clipped,
            refused: mine.refused.map(sides),
        })
    }

    /// Reports the image `name`, which this reader could not draw because of `error`, and keeps where
    /// it lies.
    #[cold]
    pub(super) fn image_refused(
        &mut self,
        name: &str,
        error: &dyn std::fmt::Display,
        state: &GraphicsState,
    ) {
        self.note(Unsupported::Image {
            name: format!("{name}: {error}"),
        });
        self.image_left_out(state);
    }

    /// Keeps, for a ledger, where an image lies that this reader could not draw: the unit square of
    /// ISO 32000-2 section 8.9.5 under `state`, as the clip leaves it. The text that stands for the
    /// image is all that is left of it, and this is where it stood (ADR 10066).
    #[cold]
    pub(super) fn image_left_out(&mut self, state: &GraphicsState) {
        if self.ledger.is_none() || self.marking.is_empty() || self.is_hidden() {
            return;
        }
        let whole =
            Rect::from_corners(Point::new(0.0, 0.0), Point::new(1.0, 1.0)).mapped(state.transform);
        let seen = match state.clip {
            None => Some(whole),
            Some(clip) => self
                .clip_extent(clip)
                .and_then(|region| whole.intersection(region)),
        };
        if let Some(slot) = self.marking.last_mut() {
            match seen {
                Some(seen) => {
                    slot.refused = Some(slot.refused.map_or(seen, |open| open.union(seen)));
                }
                None => slot.clipped = true,
            }
        }
    }

    /// Whether the content being interpreted right now belongs to a hidden layer.
    ///
    /// What this suppresses is *marking the page*, and nothing else. §8.11.3.1 is explicit
    /// that hiding changes what is drawn and not what the graphics state becomes: colour,
    /// transformation and clipping "shall still be applied", the text position is updated
    /// "even for text wrapped in optional content", and the state after the section is the
    /// same whether it was drawn or not. Suppressing at the point a command enters the
    /// display list is what makes that true by construction rather than by care.
    pub(super) fn is_hidden(&self) -> bool {
        self.hidden > 0
    }

    /// Whether content governed by `oc` is drawn, reporting what cannot be decided.
    ///
    /// `oc` is what a `BDC /OC`'s name finds in the page's `/Properties`, or the `/OC` entry
    /// of an `XObject` or an annotation — **as written**, reference and all. An optional
    /// content group is identified by which object it is (§8.11.2.2), so resolving it before
    /// this point loses the only identity it has.
    pub(super) fn shows_optional_content(&mut self, oc: &Object) -> bool {
        use crate::optional_content::Visibility;

        let Some(optional_content) = &self.optional_content else {
            // §8.11.4.2: with no `/OCProperties`, "a PDF processor shall ignore any optional
            // content structures in the document".
            return true;
        };
        match optional_content.visibility(self.document, oc) {
            Visibility::Visible => true,
            Visibility::Hidden => false,
            Visibility::TooDeep => {
                self.note(Unsupported::OptionalContent {
                    detail: "a /VE visibility expression nested past the interpreter's bound"
                        .to_owned(),
                });
                true
            }
            Visibility::Malformed(what) => {
                self.note(Unsupported::OptionalContent {
                    detail: what.to_owned(),
                });
                true
            }
        }
    }

    /// §14.9's four entries for a marked-content sequence, from either place each may live.
    ///
    /// The clause puts `/ActualText` (§14.9.4), `/Alt` (§14.9.3), `/E` (§14.9.5) and `/Lang`
    /// (§14.9.2.1) on a `Span` property list *and* on a structure element, and says the same
    /// thing of both. A sequence carrying an `/MCID` names its element through §14.7.5.4's
    /// parent tree, so both are reachable from a `BDC`; **the property list is asked first for
    /// each entry independently**, because it is the more specific statement — attached to
    /// this sequence rather than to the element the sequence belongs to — and because a file
    /// may put one entry in each place. Falling back per entry rather than per dictionary is
    /// what makes §14.9.3's own example legal: `/Span <</Lang (en-us) /Alt (six-point star)>>`
    /// beside an element that states only the language.
    ///
    /// The element is resolved at most once, and only for a sequence that named one. That
    /// matters: `structure.rs` records that following every entry of the specification's own
    /// first page costs 96 M instructions, so a lookup per entry would pay it four times.
    pub(super) fn accessibility(
        &self,
        list: Option<&Dictionary>,
    ) -> (Option<(Replacement, Option<ObjectId>)>, Option<Accessible>) {
        let Some(list) = list else {
            return (None, None);
        };
        // §7.9.2.2.2: a Unicode text string may carry "an escape sequence using a language tag
        // indicating the language of the text and overriding the prevailing Lang entry", so each
        // substituted string keeps the languages its escapes state beside the text they leave —
        // `/ActualText`'s for extraction and speech, `/Alt`'s and `/E`'s for speech (ADR 2976).
        let decoded = |bytes: &[u8]| {
            (
                pdf_syntax::text_string(bytes),
                pdf_syntax::text_string_languages(bytes),
            )
        };
        // §14.9.4 makes `/ActualText` replacement *character content*, and the empty string is
        // a present value replacing the content with nothing — the clause's own way to drop a
        // discretionary hyphen — so it is kept, unlike an absent entry (ADR 2976).
        let replacement = |value: Object| match value {
            Object::String(bytes) => Some(decoded(&bytes)),
            _ => None,
        };
        // An empty `/Alt` or `/E` states no phrase, and is read as none: speaking nothing in
        // place of an item is not what either clause describes.
        let phrase = |value: Object| match value {
            Object::String(bytes) => Some(decoded(&bytes)).filter(|(text, _)| !text.is_empty()),
            _ => None,
        };
        // §14.9.2.2: the empty identifier is a statement — "the language is unknown" — so it
        // is kept as `Some("")`, which shadows every enclosing language (ADR 2976).
        let language = |value: Object| match value {
            Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
            _ => None,
        };
        let mut actual_text =
            replacement(self.document.get_key(list, "ActualText")).map(|text| (text, None));
        let mut described = Accessible {
            alt: phrase(self.document.get_key(list, "Alt")),
            expansion: phrase(self.document.get_key(list, "E")),
            language: language(self.document.get_key(list, "Lang")),
            phrase_owner: None,
        };

        // The structure element supplies only what the property list did not state, and is
        // read only where one of the four is still missing *and* an `/MCID` names it.
        let missing = actual_text.is_none()
            || described.alt.is_none()
            || described.expansion.is_none()
            || described.language.is_none();
        let mcid = missing
            .then(|| self.marked_content_identifier(list))
            .flatten();
        // §14.9's four change what the page reads back and are spoken as, and no mark: a reading
        // wanted for its marks first leaves the element unread, and says it did, so that the
        // readback is taken from a reading that asked (ADR 3285). Fetching the element is the
        // expensive half — its object stream, and `/P` to the structure root.
        if self.view.structure_deferred() {
            if mcid.is_some_and(|mcid| self.structure.names(mcid)) {
                self.structure_deferred.set(true);
            }
            return (actual_text, described.or_nothing());
        }
        if let Some(mcid) = mcid
            && let Some(element) = self.structure.element(self.document, mcid)
        {
            let document = self.document;
            // `/Lang` is inherited from the nearest ancestor that states one (§14.9.2.3), and
            // `/ActualText`, `/Alt` and `/E` cover everything their element encloses (§14.9.4,
            // Table 355, §14.9.5), so all are read in one walk up `/P` — see
            // `structure::Enclosing`.
            let enclosing = crate::structure::enclosing(
                document,
                &element,
                self.structure.element_id(self.document, mcid),
                &mut self.enclosing.borrow_mut(),
            );
            if actual_text.is_none() {
                actual_text = enclosing
                    .actual_text
                    .map(|(owner, bytes)| (decoded(&bytes), owner));
            }
            if described.alt.is_none()
                && let Some((owner, bytes)) = enclosing.alt
            {
                described.alt = Some(decoded(&bytes));
                described.phrase_owner = owner;
            }
            if described.expansion.is_none()
                && let Some((owner, bytes)) = enclosing.expansion
            {
                described.expansion = Some(decoded(&bytes));
                // `Described::phrase` speaks `/Alt` over `/E`, so `/E`'s element owns the phrase
                // only where no `/Alt` is spoken.
                if described.alt.is_none() {
                    described.phrase_owner = owner;
                }
            }
            // §14.9.2.3: a `Span`'s language covers its text "except for nested marked-content
            // that is contained in the structure hierarchy (in which case the structure
            // element's language applies)". This sequence is so contained, so where no element
            // of its chain states a language, the catalog's default is the element's — stated
            // here, because an enclosing `Span`'s would otherwise be in force when it is spoken.
            described.language = described
                .language
                .or(enclosing.language)
                .or_else(|| Some(self.enclosing.borrow_mut().document_language(document)));
        }
        (actual_text, described.or_nothing())
    }

    /// Swaps in a content stream's own §14.7.5.4 parent tree, for as long as that stream runs.
    ///
    /// The clause makes the route back from a mark to its element **per stream** by construction:
    ///
    /// > The tree shall contain an entry for each object that is a content item of
    ///
    /// and Errata Collection 3's Issue #343, `/State` `Review` `Completed`, writes the rest as *a
    /// structure element and for each content stream containing at least one marked-content
    /// sequence that is a content item*: an entry per object that is a content item of a
    /// structure element, and one per content stream with such a sequence. The population is the
    /// same under the printed quantifier and the amended one: what makes the route per stream is
    /// the clause's second half and Table 359, not the quantifier on its first.
    ///
    /// and Table 359 puts the key on the stream itself:
    ///
    /// > Depending on the type of content item, this entry may appear in the page object of a page
    /// > containing marked-content sequences, in the stream dictionary of a form or image XObject,
    /// > or in an annotation dictionary.
    ///
    /// So a form's `/MCID 3` indexes the *form's* array, and reading the page's array with it
    /// answers with whatever element happens to sit at index 3 of somebody else's content.
    ///
    /// A stream stating no `/StructParents` has no array of its own, and its identifiers index
    /// nothing (ADR 8669). §14.7.5.2's *first* method is the only one under which such a form
    /// belongs to the structure at all, and it forbids the form, in turn, any marked-content
    /// sequence associated with this or any other structure element.
    ///
    /// The enclosing sequence's element still covers the form, because that sequence stays open
    /// on the marked-content stack while the form runs; what the form may not do is name an
    /// element of its own through the enclosing stream's array, which is indexed by the
    /// enclosing stream's identifiers and not by the form's. So the empty tree is in force.
    ///
    /// Answers what to hand [`Self::leave_stream_structure`], and `None` where nothing was
    /// swapped — which is every stream of every untagged document and costs one dictionary lookup.
    pub(super) fn enter_stream_structure(
        &mut self,
        named: Option<ObjectId>,
        dict: &Dictionary,
    ) -> Option<Arc<crate::structure::ParentTree>> {
        // Table 359 makes it "[t]he integer key of this object's entry", and a number tree's
        // keys are what §7.9.7 admits; a negative one names nothing, and taking it as "no entry"
        // is the same reading `ParentTree::for_page` gives a missing one.
        let stated = self
            .document
            .integer(
                &self.document.get_key(dict, "StructParents"),
                named.map_or(pdf_syntax::Site::WholeFile, pdf_syntax::Site::Object),
            )
            .filter(|key| *key >= 0);
        if stated.is_none() {
            // Where the enclosing tree is already empty there is nothing to hide, which keeps an
            // untagged document at the one lookup above.
            if self.structure.is_empty() {
                return None;
            }
            return Some(std::mem::take(&mut self.structure));
        }
        // A form drawn a hundred times states the same `/StructParents` a hundred times, and the
        // tree behind it is a number-tree walk plus an array copy. Memoised by the object the
        // stream is, which is exactly what makes two drawings of one form the same stream.
        let known = named.and_then(|object| self.stream_structures.get(&object));
        let read = if let Some(known) = known {
            Arc::clone(known)
        } else {
            let read = Arc::new(crate::structure::ParentTree::for_page(self.document, dict));
            if let Some(object) = named {
                self.stream_structures.insert(object, Arc::clone(&read));
            }
            read
        };
        Some(std::mem::replace(&mut self.structure, read))
    }

    /// Puts back what [`Self::enter_stream_structure`] took away.
    pub(super) fn leave_stream_structure(
        &mut self,
        outer: Option<Arc<crate::structure::ParentTree>>,
    ) {
        if let Some(outer) = outer {
            self.structure = outer;
        }
    }

    /// The files §14.13.5 associates with an `AF`-tagged section, in either form its named
    /// resource takes.
    ///
    /// `list` is the property list the operand resolved to — inline, or a dictionary under
    /// `/Properties` — and is read by `attachment::associated_in_property_list`. Where the
    /// operand resolved to none, a named resource that is itself the array of file
    /// specifications, which is §14.13.10's EXAMPLE 2, is read by
    /// `attachment::associated_in_array`: a resource is a dictionary or an array, never both.
    /// That array is the printed §14.13.5's form, which Issue #374 retires — the named resource
    /// "shall specify this dictionary", the one whose `MCAF` holds the array — so reading it is a
    /// repair, and `begin_marked_properties` reports it as `model/property-list-unresolved`,
    /// whose sentence says the files were kept (ADR 8728).
    pub(super) fn associated_files(
        &self,
        resources: &Dictionary,
        operand: Option<&Object>,
        list: Option<&Dictionary>,
    ) -> Vec<crate::attachment::Attachment> {
        if let Some(list) = list {
            return crate::attachment::associated_in_property_list(self.document, list);
        }
        if let Some(Object::Name(name)) = operand
            && let Some(entry) = self.resource(resources, "Properties", name)
            && let Some(items) = self.document.resolve(&entry).as_array()
        {
            return crate::attachment::associated_in_array(self.document, items);
        }
        Vec::new()
    }

    /// The property list a `BDC` operand names, inline or through `/Properties`.
    ///
    /// §14.6.2 gives the operand two forms, and which one a producer may use is decided by the
    /// values: a list of direct objects "may be written inline in the content stream as a
    /// direct object", and one holding an indirect reference "shall be defined as a named
    /// resource in the Properties subdictionary". Both are read here, which is what lets
    /// §14.9.4's `/ActualText` be found wherever a producer put it —
    /// §8.11.3.2's optional content is the one caller that cannot use this, because it needs
    /// the group's *identity* rather than its value.
    pub(super) fn property_list(
        &self,
        resources: &Dictionary,
        operand: Option<&Object>,
    ) -> Option<Dictionary> {
        match operand? {
            Object::Dictionary(list) => Some(list.clone()),
            Object::Name(name) => self
                .resource(resources, "Properties", name)
                .and_then(|list| list.as_dict().cloned()),
            _ => None,
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::cell::Cell;

    use pdf_syntax::Document;

    thread_local! {
        /// How many recorded entries closing a replaced section has looked at on this thread.
        static LOOKED_AT: Cell<usize> = const { Cell::new(0) };
        /// How many steps between shows cutting the readback has looked at on this thread.
        static STEPPED_OVER: Cell<usize> = const { Cell::new(0) };
    }

    /// Counts `entries` as looked at.
    pub(in crate::content) fn look_at(entries: usize) {
        LOOKED_AT.set(LOOKED_AT.get().saturating_add(entries));
    }

    /// Counts one step as looked at.
    pub(in crate::content) fn step_over() {
        STEPPED_OVER.set(STEPPED_OVER.get().saturating_add(1));
    }

    /// How many entries closing the sections of `content` looks at, and how many steps.
    fn looked_at(content: &str) -> (usize, usize) {
        let body = format!(
            "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>\nendobj\n\
             4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
             5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
             trailer\n<< /Root 1 0 R >>\n%%EOF\n",
            content.len()
        );
        // No cross-reference table: §7.5.4's is rebuilt from the objects, which the count is not
        // about.
        let document = Document::open(body.into_bytes()).expect("the fixture opens");
        let page = crate::Pages::new(&document).get(0).expect("one page");
        LOOKED_AT.set(0);
        STEPPED_OVER.set(0);
        drop(crate::interpret(&document, &page));
        (LOOKED_AT.get(), STEPPED_OVER.get())
    }

    /// ISO 32000-2 §14.9.4's replacement is of what its own section encloses, so closing one looks
    /// at what was recorded since it opened and at nothing before. Sections that read back as
    /// nothing all stand at one byte of the page's text; found by where they stand, the n-th would
    /// look at the n - 1 before it (ADR 9841).
    #[test]
    fn closing_a_replaced_section_looks_at_what_it_encloses_and_no_more() {
        let inner = "/Span <</ActualText()>> BDC /Artifact BMC EMC EMC\n";
        let shown = "/Span <</ActualText()>> BDC (x) Tj EMC\n";
        for sections in [10, 400] {
            assert_eq!(looked_at(&inner.repeat(sections)).0, sections);
            let shown = format!("BT /F1 12 Tf 10 10 Td\n{}ET", shown.repeat(sections));
            assert_eq!(looked_at(&shown).0, sections);
        }
    }

    /// The same cut takes back the spaces inferred inside the section, and looks for them among the
    /// steps between shows: at each once, and once more at the one that still holds its space.
    #[test]
    fn cutting_a_replaced_section_looks_at_each_step_once() {
        // A step too short to read as a space: Helvetica's `x` is half an em wide.
        let shown = "/Span <</ActualText()>> BDC 1 0 0 1 10 10 Tm (x) Tj 6.3 0 Td (y) Tj EMC\n";
        for before in ["", "(a) Tj 40 0 Td (b) Tj\n"] {
            steps_stay_linear(before, shown);
        }
    }

    /// A section inside another stops at the space the outer one still holds, and the outer one
    /// then takes that space back too: neither forgets what the sections before them looked at.
    #[test]
    fn cutting_a_replaced_section_inside_another_looks_at_each_step_once() {
        steps_stay_linear(
            "",
            "/Span <</ActualText()>> BDC 1 0 0 1 10 10 Tm (a) Tj 40 0 Td (b) Tj \
             /Span <</ActualText()>> BDC (x) Tj EMC EMC\n",
        );
    }

    /// A space shown between two replaced sections goes with the word break, and what was recorded
    /// over it is found from the end of each list.
    #[test]
    fn a_space_taken_away_between_sections_looks_at_its_own_records_and_no_more() {
        let shown = "/Span <</ActualText(a)>> BDC (x) Tj EMC ( ) Tj\n";
        for sections in [10, 400] {
            let content = format!("BT /F1 12 Tf 10 10 Td\n{}ET", shown.repeat(sections));
            let looked = looked_at(&content).0;
            assert!(
                (sections..=sections.saturating_mul(4)).contains(&looked),
                "{looked} records for {sections} sections"
            );
        }
    }

    /// Asserts that the steps looked at for a row of `shown` sections after `before` stay within a
    /// small multiple of the sections, however many.
    fn steps_stay_linear(before: &str, shown: &str) {
        for sections in [10, 400] {
            let content = format!(
                "BT /F1 12 Tf 10 10 Td\n{before}{}ET",
                shown.repeat(sections)
            );
            let (_, steps) = looked_at(&content);
            assert!(
                (sections..=sections.saturating_mul(4)).contains(&steps),
                "{steps} steps for {sections} sections"
            );
        }
    }
}
