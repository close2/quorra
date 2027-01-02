//! What a frame answer carries as its picture: raster, marks or window, and the lists a host holds.
//!
//! The bytes are unchanged by the split that made this module (ADR 2256).

use std::collections::BTreeSet;

use pdf_render::{Raster, RasterFormat};
use viewer_core::Command;

use super::changes;
use super::display_list;
use super::error::ProtocolError;
use super::query::FrameHeld;
use super::wire::Reader;

/// Reads one page's pixels off a frame.
pub(super) fn decode_raster_payload(reader: &mut Reader<'_>) -> Result<Raster, ProtocolError> {
    let width = reader.u32("a raster width")?;
    let height = reader.u32("a raster height")?;
    let format = match reader.u8("a raster format")? {
        0 => RasterFormat::Rgba8,
        value => {
            return Err(ProtocolError::Unrecognised {
                what: "a raster format",
                value: u32::from(value),
            });
        }
    };
    let data = reader.owned_bytes("a raster")?;
    // The worker is the untrusted side, so its dimensions are checked against the bytes it
    // actually sent rather than believed — the same rule `pdf_sandbox`'s parent applies to a
    // decoded image, and for the same reason.
    let expected = usize::try_from(width)
        .ok()
        .zip(usize::try_from(height).ok())
        .and_then(|(width, height)| width.checked_mul(height))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(ProtocolError::Overlong {
            what: "a raster",
            claimed: usize::MAX,
            available: data.len(),
        })?;
    if data.len() != expected {
        return Err(ProtocolError::Overlong {
            what: "a raster",
            claimed: expected,
            available: data.len(),
        });
    }
    Ok(Raster {
        width,
        height,
        format,
        data,
    })
}

/// The decoded lists a host was last handed, one per page, so the same bytes come back as the
/// same `Arc` (ADR 0725), and the pages the last turn left, so a turn back does too (ADR 4269).
///
/// **This is what makes [`crate::Payload::List`]'s sharing promise true across two frames.** The
/// worker holds one *encoded* list per page and re-sends those same bytes on every
/// [`Query::Frame`](viewer_core::Query::Frame) until a re-render replaces them — but a decode that allocated a fresh
/// `Arc<pdf_render::DisplayList>` per reply gave a host a new identity for an unchanged page on every scroll,
/// so everything keyed by `Arc` identity on the host side — the confined screen's
/// same-drawing-moved reuse, `render-raster`'s retained scenes — missed on every frame. The
/// promise was written down twice and kept only inside unit tests that shared the `Arc` by hand.
///
/// The key is the page and the test is the encoded bytes themselves, compared whole: the worker
/// is the untrusted side, so nothing short of byte equality may stand in for "the same list", and
/// a hit skips the decode as well as the allocation. It lives on the *host* side of the pipe,
/// outside the worker's address-space ceiling.
///
/// **What is held is the frame on hand and the pages the worker keeps of those it left.** The
/// worker keeps the page a reader just left — one spread, inside the budget the host set for the
/// document's memo (`viewer-core`'s `open/kept.rs`, ADR 4228) — and re-sends its unchanged bytes on
/// the turn back. A host that forgot the page with the frame that left it decoded those bytes into
/// new `Arc`s, and every device cache keyed by them uploaded the page whole again: 8 to 19 ms of a
/// turn back the in-process window does not pay (ADR 4256). So the pages that left the last frame
/// they were in are held as the worker holds them: the most recent spread only, and only while
/// their bytes fit the same budget, which a host that turned the memo off has set to nothing. A
/// page that crosses as pixels is forgotten outright, as before.
#[derive(Debug)]
pub(crate) struct HeldLists {
    /// Per page on hand: the encoded bytes as they crossed, and what they decoded to. The target
    /// is deliberately not held — a zoom re-encodes the *same* marks under a new target, and the
    /// target's own decode is a few fields where the list's is the page.
    by_page: Pages,
    /// The pages the last frame to leave any left, held as [`Self::by_page`] holds them.
    left: Pages,
    /// Whether the worker may name the pages of [`Self::left`]: not where the answer that last carried
    /// them was lost, because it forgot them with it.
    left_nameable: bool,
    /// What [`Command::MemoBudget`] last said, [`pdf_model::content::MEMO_BUDGET`] until one does:
    /// the bound on [`Self::left`]'s bytes. **Charged the encoded bytes**, which is what this side
    /// can count without a second statement of the format's size; the decoded list is larger, and
    /// what keeps it bounded is that no more pages are held than the worker keeps, one spread.
    memo_budget: usize,
    /// Whether the host this is held for has ever said it draws a page past [`viewer_core::MAX_PIXELS`] from
    /// its marks, at the size of its window ([`Command::Oversize`]), which is what admits a list
    /// whose target is past the bound ([`decode_list_payload`], ADR 1944) and a window the worker
    /// drew of any page ([`decode_window_payload`], ADR 2016).
    past_the_bound: bool,
    /// Which frame answer the pages on hand are of, counted by the worker from one; zero while no
    /// whole one is held. The next question states it, so that the worker names a page only against
    /// an answer this side took (ADR 10210).
    answer: u64,
    /// Per page of that answer that crossed as pixels, whole or a window: what it crossed as. Shared
    /// with the host that shows them, so holding them costs no second raster.
    pixels: std::collections::BTreeMap<usize, crate::Payload>,
    /// The outlines, samples and shading kinds of the lists decoded before, found again by their
    /// bytes, so that a page the host never held is handed the `Arc`s it shares with the pages the
    /// host holds and every device cache keyed by them hits (ADR 4289).
    shared: display_list::Shared,
}

/// Per page, the encoded bytes as they crossed and what they decoded to.
type Pages = std::collections::BTreeMap<usize, (Vec<u8>, std::sync::Arc<pdf_render::DisplayList>)>;

impl Default for HeldLists {
    fn default() -> Self {
        Self {
            by_page: Pages::new(),
            left: Pages::new(),
            left_nameable: false,
            memo_budget: pdf_model::content::MEMO_BUDGET,
            past_the_bound: false,
            answer: 0,
            pixels: std::collections::BTreeMap::new(),
            shared: display_list::Shared::default(),
        }
    }
}

impl HeldLists {
    /// Takes in what a command the host sends says about the targets it draws and the pages it
    /// keeps: a [`Command::Oversize`] admits a list whose target is past the bound from then on, and a
    /// [`Command::MemoBudget`] what the pages left may hold.
    pub(crate) fn told(&mut self, command: &Command) {
        match command {
            Command::Oversize(oversize) => {
                // A page that was asked for so stands until it is drawn again, whatever the host says of the
                // next ones, and every frame until then carries it or names it (ADR 11809).
                self.past_the_bound |= matches!(oversize, viewer_core::Oversize::Listed);
            }
            Command::MemoBudget(bytes) => {
                self.memo_budget = *bytes;
                self.left.clear();
            }
            _ => {}
        }
    }

    /// The held list for `page`, on hand or left, if `bytes` are exactly what it decoded from. A page
    /// that was left is on hand again from here, because the frame being read carries it and the next
    /// one may name it as the one last sent.
    fn same(
        &mut self,
        page: usize,
        bytes: &[u8],
    ) -> Option<std::sync::Arc<pdf_render::DisplayList>> {
        if let Some(back) = self.left.remove(&page)
            && back.0 == bytes
        {
            self.by_page.insert(page, back);
        }
        self.by_page
            .get(&page)
            .filter(|(held, _)| held == bytes)
            .map(|(_, list)| std::sync::Arc::clone(list))
    }

    /// Records what `page` decoded from and to, replacing whatever was held for it.
    fn keep(&mut self, page: usize, bytes: &[u8], list: &std::sync::Arc<pdf_render::DisplayList>) {
        self.left.remove(&page);
        self.by_page
            .insert(page, (bytes.to_vec(), std::sync::Arc::clone(list)));
    }

    /// What this side holds that the next frame answer may name, which the question states.
    pub(crate) fn held(&self) -> FrameHeld {
        FrameHeld {
            answer: self.answer,
            left: self.left_nameable && !self.left.is_empty(),
        }
    }

    /// A frame answer was taken whole: `frames` are its pages, and what a page may be named as from
    /// now on.
    pub(super) fn took(&mut self, answer: u64, frames: &[crate::Framed]) {
        self.answer = answer;
        self.pixels = frames
            .iter()
            .filter(|framed| !matches!(framed.payload, crate::Payload::List { .. }))
            .map(|framed| (framed.page, framed.payload.clone()))
            .collect();
    }

    /// A frame answer did not arrive or could not be read: this side holds no whole one, so the next
    /// question asks for every page whole.
    pub(crate) fn lost_the_answer(&mut self) {
        self.answer = 0;
        self.left_nameable = false;
        self.pixels.clear();
    }

    /// The pixels the last answer carried of `page`, for a worker that says they are unchanged.
    ///
    /// The claim is the untrusted side's, and this is where it is checked: a page this side holds no
    /// pixels of is a refusal and never a picture of something else.
    pub(super) fn pixels_again(&self, page: usize) -> Result<crate::Payload, ProtocolError> {
        self.pixels.get(&page).cloned().ok_or(NOT_HELD)
    }

    /// The marks the last answer carried of `page`, or those of a page turned away from, which is on
    /// hand again from here (ADR 11198). Checked as [`Self::pixels_again`] is.
    fn list_again(
        &mut self,
        page: usize,
    ) -> Result<std::sync::Arc<pdf_render::DisplayList>, ProtocolError> {
        if self.left_nameable
            && let Some(back) = self.left.remove(&page)
        {
            self.by_page.insert(page, back);
        } else if self.answer == 0 {
            return Err(NOT_HELD);
        }
        let (_, list) = self.by_page.get(&page).ok_or(NOT_HELD)?;
        Ok(std::sync::Arc::clone(list))
    }

    /// Reads the boxes of pixels that changed since the last answer's of `page`, over a copy of those
    /// ([`changes`], ADR 11199). The pixels held stay whole where the boxes are refused.
    pub(super) fn pixels_changed(
        &self,
        page: usize,
        reader: &mut Reader<'_>,
    ) -> Result<crate::Payload, ProtocolError> {
        let over = |before: &viewer_core::PagePixels, reader: &mut Reader<'_>| {
            let mut pixels = before.clone();
            let extent = (pixels.width, pixels.height);
            changes::read_over(reader, pixels.rows_mut(), extent)?;
            Ok(std::sync::Arc::new(pixels))
        };
        match self.pixels.get(&page).ok_or(NOT_HELD)? {
            crate::Payload::Raster(before) => Ok(crate::Payload::Raster(over(before, reader)?)),
            crate::Payload::Window {
                target,
                corner,
                raster,
            } => Ok(crate::Payload::Window {
                target: *target,
                corner: *corner,
                raster: over(raster, reader)?,
            }),
            crate::Payload::List { .. } => Err(NOT_HELD),
        }
    }

    /// Closes a frame: `listed` are the pages whose marks it carried and `shown` every page it
    /// carried. A page that crossed as pixels or a window is forgotten; the pages that left the
    /// frame replace the pages left before them, where their bytes fit the memo's budget.
    pub(super) fn retain(&mut self, listed: &BTreeSet<usize>, shown: &BTreeSet<usize>) {
        let (kept, gone): (Pages, Pages) = std::mem::take(&mut self.by_page)
            .into_iter()
            .partition(|(page, _)| listed.contains(page));
        self.by_page = kept;
        let gone: Pages = gone
            .into_iter()
            .filter(|(page, _)| !shown.contains(page))
            .collect();
        self.left.retain(|page, _| !shown.contains(page));
        if !gone.is_empty() {
            let charged = gone
                .values()
                .fold(0_usize, |sum, (bytes, _)| sum.saturating_add(bytes.len()));
            self.left = if charged <= self.memo_budget {
                gone
            } else {
                Pages::new()
            };
            // The answer being closed is not taken yet, so this is the one before it.
            self.left_nameable = self.answer != 0;
        }
        self.shared.forget_unheld();
    }
}

/// What a worker is told, by being ended, of a page it names as the one last sent where the last
/// answer this side took carried no such thing.
const NOT_HELD: ProtocolError = ProtocolError::Unbuildable {
    what: "a page named as the one last sent",
    why: "no frame answer this side holds carried it in that form",
};

/// Reads the target a page's marks are to be drawn at, where the marks are the ones the last answer
/// carried and do not cross (ADR 10210). Checked as [`HeldLists::pixels_again`] is.
pub(super) fn decode_list_again(
    reader: &mut Reader<'_>,
    page: usize,
    held: &mut HeldLists,
) -> Result<crate::Payload, ProtocolError> {
    let target = read_target(reader, held)?;
    let list = held.list_again(page)?;
    Ok(crate::Payload::List { list, target })
}

/// Reads one page's marks off a frame, and the target the host is to draw them at (ADR 0607).
///
/// **The target is where this arm's own allocation lives, and it is eight bytes.** Every other
/// length on this boundary is checked against bytes the sender actually wrote — a raster's
/// samples, a display list's tables — so a claim costs the sender what it costs the reader. A
/// target does not: two `u32`s become however many pixels the *host* asks its allocator for when
/// it draws, which is 719's finding in a new place, and the frame carrying them can be nine
/// bytes long. So they are refused here against the bounds that produced them.
///
/// [`viewer_core::MAX_PIXELS`] is the bound a tier-1 host's render request is held to, and the
/// confined worker is one — so an honest worker cannot have produced a larger target, and this
/// refuses exactly what it cannot have sent. **Unless the host said it draws such a page from its
/// marks** ([`Command::Oversize`], ADR 1944): then the worker asks for it at its whole target and
/// the host allocates a window of it, never the target, so the target's pixels are no allocation
/// of this side's and only its extent is checked. [`pdf_render::MAX_EXTENT`] is the separate `f32`
/// precision limit `TargetSpec::for_page` applies to each dimension whatever the tier, and a
/// dimension of zero is a target that cannot exist.
///
/// The transform's six numbers are *not* checked for finiteness, deliberately and for ADR 0626
/// section 7's reason: the three places in this tree that ask that question are in `pdf-render`, where a
/// device decision belongs, and a fourth answer in a codec would be a fourth place the confined
/// path and the in-process path could differ.
pub(super) fn decode_list_payload(
    reader: &mut Reader<'_>,
    page: usize,
    held: &mut HeldLists,
) -> Result<crate::Payload, ProtocolError> {
    let target = read_target(reader, held)?;
    let bytes = reader.bytes("a display list")?;
    // The same bytes hand back the same `Arc` — see [`HeldLists`]. Byte equality first, because
    // the worker is the untrusted side and nothing weaker may stand in for "the same list"; on a
    // hit the decode is skipped too, which is most of this arm's cost on an unchanged page.
    let list = if let Some(list) = held.same(page, bytes) {
        list
    } else {
        let list = std::sync::Arc::new(display_list::decode_sharing_within(
            reader,
            bytes,
            &mut held.shared,
        )?);
        held.keep(page, bytes, &list);
        list
    };
    Ok(crate::Payload::List { list, target })
}

/// Reads the target a page's marks or window crossed under, refused against the bounds that
/// produced it — [`decode_list_payload`]'s reasoning, which is this function's.
fn read_target(
    reader: &mut Reader<'_>,
    held: &HeldLists,
) -> Result<pdf_render::TargetSpec, ProtocolError> {
    let width = reader.u32("a target width")?;
    let height = reader.u32("a target height")?;
    if width == 0 || height == 0 {
        return Err(ProtocolError::Unbuildable {
            what: "a render target",
            why: "a dimension of zero is a target nothing can be drawn into",
        });
    }
    if width > pdf_render::MAX_EXTENT || height > pdf_render::MAX_EXTENT {
        return Err(ProtocolError::Unbuildable {
            what: "a render target",
            why: "a dimension past what an f32 resolves to a fraction of a pixel",
        });
    }
    if u64::from(width).saturating_mul(u64::from(height)) > viewer_core::MAX_PIXELS
        && !held.past_the_bound
    {
        return Err(ProtocolError::Unbuildable {
            what: "a render target",
            why: "more pixels than a render request is held to, so no worker asked for it",
        });
    }
    let transform = display_list::read_transform(reader, "a target transform")?;
    Ok(pdf_render::TargetSpec {
        width,
        height,
        transform,
    })
}

/// Reads a window of a page, drawn by the worker (ADRs 1986, 2016).
///
/// **Only for a host that said it places one** ([`Command::Oversize`]): the worker draws a window
/// of a page past the bound, and of a page under it where the toolkit windows' rule held, only for
/// such a host, so a window sent to any other is nothing an honest worker sends. The rule's share
/// of commands is a question of the list, which only the worker holds of a page that crosses as
/// pixels, so it is not asked again here; what a window could cost this side is its pixels, and
/// those are checked against the bytes sent as every raster's are, so the allocation is the
/// sender's to pay for. The window must be a part of its target and hold a pixel.
pub(super) fn decode_window_payload(
    reader: &mut Reader<'_>,
    held: &HeldLists,
) -> Result<crate::Payload, ProtocolError> {
    let target = read_target(reader, held)?;
    if !held.past_the_bound {
        return Err(ProtocolError::Unbuildable {
            what: "a window of a page",
            why: "a window crosses only to a host that said it places one",
        });
    }
    let corner = (
        reader.u32("a window's first column")?,
        reader.u32("a window's first row")?,
    );
    let raster = decode_raster_payload(reader)?;
    let inside = |first: u32, length: u32, extent: u32| {
        length > 0 && u64::from(first).saturating_add(u64::from(length)) <= u64::from(extent)
    };
    if !inside(corner.0, raster.width, target.width)
        || !inside(corner.1, raster.height, target.height)
    {
        return Err(ProtocolError::Unbuildable {
            what: "a window of a page",
            why: "a window holds at least one pixel and lies inside its page",
        });
    }
    Ok(crate::Payload::Window {
        target,
        corner,
        raster: std::sync::Arc::new(raster.into()),
    })
}
