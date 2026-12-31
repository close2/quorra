//! Where the plates stand: beside what they are tied to, never one over another, and the rest at the
//! foot (ADR 11427).

use super::{Of, Plate, Room, Said, Shape, Shown, Tone};

/// How wide the strip is where it has words, in logical pixels.
pub const WIDE: f32 = 176.0;
/// How wide it is where it has shapes alone: room for a finger (WCAG 2.2, success criterion 2.5.8 asks
/// for 24).
pub const NARROW: f32 = 44.0;
/// The page's area and the strip together have to be as wide as this for the strip to have words, in
/// logical pixels.
pub const ROOM_FOR_WORDS: f32 = 900.0;

/// How tall a plate is with words and without, and how far apart two are.
const TALL: f32 = 56.0;
const SHORT: f32 = 36.0;
const APART: f32 = 6.0;

/// `length` as a whole number of pixels.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a strip's width in pixels: positive and small"
)]
pub(super) fn whole(length: f32) -> u32 {
    length.max(0.0).round() as u32
}

/// `count` plates as a length.
#[expect(
    clippy::cast_precision_loss,
    reason = "as many plates as a window has room for"
)]
fn times(count: usize, step: f32) -> f32 {
    count as f32 * step
}

/// How many steps go into `length`, one at least.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a window's height over a plate's: positive and small"
)]
fn fit(length: f32, step: f32) -> usize {
    ((length / step).max(1.0)) as usize
}

/// Left, top, right and bottom of the rectangle round a shape.
pub(super) fn round(quad: [f32; 8]) -> [f32; 4] {
    quad.as_chunks::<2>().0.iter().fold(
        [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ],
        |[left, top, right, bottom], [x, y]| {
            [left.min(*x), top.min(*y), right.max(*x), bottom.max(*y)]
        },
    )
}

/// The upright rectangle `by` outside the one round `quad`.
pub(super) fn outside(quad: [f32; 8], by: f32) -> [f32; 8] {
    let [left, top, right, bottom] = round(quad);
    let [left, top, right, bottom] = [left - by, top - by, right + by, bottom + by];
    [left, top, right, top, right, bottom, left, bottom]
}

/// The marks as plates in `room`, beside a strip `now` device pixels wide.
///
/// `passed` counts the presses on *more*, and is brought back into what there is.
pub(super) fn laid_out(said: &[Said], room: Room, now: u32, passed: &mut usize) -> Shown {
    let scale = if room.scale > 0.0 { room.scale } else { 1.0 };
    #[expect(clippy::cast_precision_loss, reason = "a window's extent in pixels")]
    let (across, height) = (
        // Both together, so that the strip's own coming and going does not decide its width.
        room.viewport.0.saturating_add(now) as f32 / scale,
        room.viewport.1 as f32 / scale,
    );
    let wide = across >= ROOM_FOR_WORDS;
    let tall = if wide { TALL } else { SHORT };
    let step = tall + APART;
    let in_sight = |mark: &&Said| {
        mark.quad.is_some_and(|quad| {
            let [left, top, right, bottom] = round(quad);
            #[expect(clippy::cast_precision_loss, reason = "a window's extent in pixels")]
            let (wide, high) = (room.viewport.0 as f32, room.viewport.1 as f32);
            right > 0.0 && left < wide && bottom > 0.0 && top < high
        })
    };
    let mut tied: Vec<(f32, &Said)> = said
        .iter()
        .filter(in_sight)
        .filter_map(|mark| {
            let [_, top, _, bottom] = round(mark.quad?);
            Some((f32::midpoint(top, bottom) / scale - tall / 2.0, mark))
        })
        .collect();
    tied.sort_by(|one, other| one.0.total_cmp(&other.0));
    let mut foot: Vec<&Said> = said.iter().filter(|mark| !in_sight(mark)).collect();
    let slots = fit(height - APART, step);
    // The foot has what the ties leave, and a third of the strip at least where it has anything.
    let kept = if foot.is_empty() {
        0
    } else {
        foot.len().min(slots.div_ceil(3))
    };
    let beside = slots.saturating_sub(kept).max(1);
    if tied.len() > beside {
        let keep = beside.saturating_sub(usize::from(foot.is_empty()));
        foot.extend(tied.drain(keep.min(tied.len())..).map(|(_, mark)| mark));
    }
    let slots = slots.saturating_sub(tied.len()).max(1);
    let (first, many) = if foot.len() > slots {
        let many = slots.saturating_sub(1).max(1);
        let turns = foot.len().div_ceil(many);
        *passed = passed.checked_rem(turns).unwrap_or(0);
        (passed.saturating_mul(many), many)
    } else {
        *passed = 0;
        (0, foot.len())
    };
    let more = foot.len().saturating_sub(many);
    let at_the_foot: Vec<&Said> = foot.iter().copied().skip(first).take(many).collect();
    let rows = at_the_foot
        .len()
        .saturating_add(usize::from(more > 0 && slots > 1));
    let foot_begins = height - times(rows, step);

    let mut plates = Vec::new();
    let mut free = APART;
    for (index, (wanted, mark)) in tied.iter().enumerate() {
        let after = tied.len().saturating_sub(index);
        let latest = (foot_begins - times(after, step)).max(free);
        let top = wanted.clamp(free, latest);
        free = top + step;
        plates.push(plate(mark, true, (top, tall), scale));
    }
    let mut top = foot_begins;
    for mark in at_the_foot {
        plates.push(plate(mark, in_sight(&mark), (top, tall), scale));
        top += step;
    }
    if more > 0 && slots > 1 {
        plates.push(Plate {
            of: Of::More,
            top,
            height: tall,
            shape: Shape::More,
            tone: Tone::Quiet,
            dashed: false,
            heading: format!("{more} more"),
            under: "Show them here".to_owned(),
            sentence: format!("{more} more are not shown here. Press to see them."),
            frame: None,
            elsewhere: None,
        });
    }
    Shown {
        width: if wide { WIDE } else { NARROW },
        wide,
        plates,
    }
}

/// `mark` as a plate at this top and this tall, tied to its place where that is `seen`.
fn plate(mark: &Said, seen: bool, (top, height): (f32, f32), scale: f32) -> Plate {
    let frame = mark
        .quad
        .filter(|_| seen)
        .map(|quad| outside(quad, super::OUTSIDE * scale));
    let elsewhere = mark.page.filter(|_| frame.is_none());
    Plate {
        of: mark.of,
        top,
        height,
        shape: mark.shape,
        tone: mark.tone,
        dashed: matches!(mark.of, Of::LooksSigned(_)),
        heading: mark.heading.clone(),
        under: match elsewhere {
            Some(page) => format!("{}, on {}", mark.under, super::on_page(page)),
            None => mark.under.clone(),
        },
        sentence: mark.sentence.clone(),
        frame,
        elsewhere,
    }
}
