//! The print panel, as the card this window draws for itself (ADR 8998).
//!
//! **The archive card's shape**: a keyboard-driven card over the dimmed page, because this window
//! has no window manager behind its chrome and no toolkit print dialogue. What it shows is
//! [`viewer_host::print_route::panel::Panel::lines`] unchanged — the queues this machine's CUPS
//! listed, the job, and what the panel last said — so every sentence is the host's and this card
//! only places it. A question too long for the window is shown from the line the person scrolled to, and the
//! card says how many lines it does not show: what a yes does and the keys are always in the window
//! (ADR 10656).

use pdf_font::shaping::Label;
use pdf_render::DisplayList;
use viewer_host::print_route::panel::{A_PAGE, Line, LineLook, Panel};

use super::{
    CARD_INK, CARD_PADDING, CARD_PAPER, Chrome, DIMMED, RESTRICTION_CURSOR, Style, TEXT_SIZE,
    dimmed, rectangle, wrap,
};

/// How wide the card is, in logical pixels: the archive card's width, room for a queue's name and
/// its description on one line.
const PRINT_WIDTH: f32 = 640.0;

/// How far one row is from the next, in letters' sizes.
const STEP: f32 = 1.4;

/// The heading's style.
const BOLD: Style = Style {
    bold: true,
    italic: false,
};

/// A card's rows, as [`rows`] lays them out.
struct Rows {
    /// Each row and how it is drawn.
    laid: Vec<(Label, LineLook)>,
    /// How many of the scrolled lines are among them whole.
    whole: usize,
    /// How many rows the scrolled lines had, one of them for the count of those that are not shown.
    room: usize,
}

/// The panel's `lines` wrapped to `inner`, as many of the scrolled ones as leave the rest within `fit` rows,
/// with a row that says how many more there are. Lines past that are not laid out: a list may have
/// thousands.
fn rows(chrome: &Chrome, lines: &[Line], size: f32, inner: f32, fit: usize) -> Rows {
    let wrapped = |line: &Line| -> Vec<(Label, LineLook)> {
        let rows = wrap(chrome, &line.text, size, inner);
        rows.into_iter().map(|row| (row, line.look)).collect()
    };
    let is_scrolled = |line: &&Line| line.look == LineLook::Scrolled;
    let of_those = lines.iter().filter(is_scrolled).count();
    let at = lines
        .iter()
        .position(|line| line.look == LineLook::Scrolled)
        .unwrap_or(lines.len());
    let (above, from) = lines.split_at(at);
    let (scrolled, below) = from.split_at(of_those);
    let mut out: Vec<_> = above.iter().flat_map(wrapped).collect();
    let below: Vec<_> = below.iter().flat_map(wrapped).collect();
    let room = fit.saturating_sub(out.len().saturating_add(below.len()));
    let mut shown: Vec<(Label, LineLook)> = Vec::new();
    // How many lines are shown whole, and in how many rows, where one more row says that others are not.
    let (mut whole, mut in_rows) = (0_usize, 0_usize);
    for line in scrolled {
        shown.extend(wrapped(line));
        if shown.len() > room {
            break;
        }
        if shown.len() < room {
            (whole, in_rows) = (whole.saturating_add(1), shown.len());
        }
    }
    if shown.len() <= room {
        whole = of_those;
    }
    if shown.len() > room {
        // The first line at least begins, in a window too low for the whole of it.
        shown.truncate(in_rows.max(1));
        out.append(&mut shown);
        let more = format!(
            "… {} more: Page Down shows them …",
            of_those.saturating_sub(whole)
        );
        out.push((Label::new(&more), LineLook::Quiet));
    } else {
        out.append(&mut shown);
    }
    out.extend(below);
    Rows {
        laid: out,
        whole,
        room,
    }
}

/// How the card is laid out in a window.
struct Measures {
    /// The size of its letters.
    size: f32,
    /// How far its rows are from its edges.
    pad: f32,
    /// How wide it is.
    wide: f32,
    /// How wide its rows are.
    inner: f32,
    /// How many rows the window has room for.
    fit: usize,
}

impl Measures {
    /// Those of a window `tall` device pixels high.
    fn of(tall: f32, scale: f32) -> Self {
        let size = TEXT_SIZE * scale;
        let pad = CARD_PADDING * scale;
        let wide = PRINT_WIDTH * scale;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a count of rows in a window, never negative"
        )]
        let fit = ((tall - pad * 2.0) / (size * STEP)).max(0.0) as usize;
        Self {
            size,
            pad,
            wide,
            inner: (wide - pad * 2.0).max(0.0),
            fit,
        }
    }
}

/// How many lines Page Down moves `panel` by in a window `tall` device pixels high, or Page Up where not
/// `down`: as many of a question's lines as the card shows whole, going down, or as many of those above it as
/// it would, going up, and one at least. So no line is passed over that was never in the window
/// (ADR 10656). A list of queues moves by [`A_PAGE`].
#[must_use]
pub fn a_page(chrome: &Chrome, panel: &Panel, tall: u32, scale: f32, down: bool) -> isize {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a window's extent, thousands at most"
    )]
    let measures = Measures::of(tall as f32, scale);
    lines_a_page(chrome, &panel.lines(), panel.above(), &measures, down)
}

/// [`a_page`] of a card's `lines`, with the question's lines `above` the first of them that it shows.
fn lines_a_page(
    chrome: &Chrome,
    lines: &[Line],
    above: &[String],
    measures: &Measures,
    down: bool,
) -> isize {
    if !lines.iter().any(|line| line.look == LineLook::Scrolled) {
        return if down { A_PAGE } else { -A_PAGE };
    }
    let shown = rows(chrome, lines, measures.size, measures.inner, measures.fit);
    let by = if down {
        shown.whole
    } else {
        let mut taken = 0_usize;
        above
            .iter()
            .rev()
            .take_while(|line| {
                let in_rows = wrap(chrome, line, measures.size, measures.inner).len();
                taken = taken.saturating_add(in_rows);
                taken < shown.room
            })
            .count()
    };
    let by = isize::try_from(by.max(1)).unwrap_or(isize::MAX);
    if down { by } else { by.saturating_neg() }
}

/// The panel's `lines` as a card over the page, each wrapped to the card's width; the chosen
/// queue on the restrictions card's cursor.
#[must_use]
pub fn print_card(
    chrome: &Chrome,
    lines: &[Line],
    width: u32,
    height: u32,
    scale: f32,
) -> DisplayList {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a window's extent, thousands at most"
    )]
    let (wide, tall) = (width as f32, height as f32);
    let Measures {
        size,
        pad,
        wide: card_wide,
        inner,
        fit,
    } = Measures::of(tall, scale);
    let step = size * STEP;
    let wrapped = rows(chrome, lines, size, inner, fit).laid;
    #[expect(
        clippy::cast_precision_loss,
        reason = "a line count, thousands at most"
    )]
    let card_tall = pad * 2.0 + wrapped.len() as f32 * step;
    let mut list = dimmed(wide, tall);
    let (left, top) = (
        (wide - card_wide).max(0.0) / 2.0,
        (tall - card_tall).max(0.0) / 2.0,
    );
    rectangle(&mut list, (left, top, card_wide, card_tall), CARD_PAPER);
    let mut baseline = top + pad + size;
    for (label, look) in &wrapped {
        if *look == LineLook::Chosen {
            rectangle(
                &mut list,
                (left, baseline - size, card_wide, step),
                RESTRICTION_CURSOR,
            );
        }
        let (style, colour) = match look {
            LineLook::Title | LineLook::Chosen => (BOLD, CARD_INK),
            LineLook::Body | LineLook::Scrolled | LineLook::Offered => (Style::default(), CARD_INK),
            LineLook::Quiet => (Style::default(), DIMMED),
        };
        chrome.label(
            &mut list,
            label,
            (left + pad, baseline),
            size,
            style,
            colour,
        );
        baseline += step;
    }
    list
}

#[cfg(test)]
mod tests {
    use viewer_host::print_route::panel::{Line, LineLook};

    use super::{
        CARD_PADDING, Chrome, Label, Measures, PRINT_WIDTH, TEXT_SIZE, lines_a_page, print_card,
        rows, wrap,
    };

    /// Finding 3423-C07: a question of more lines than the window has rows keeps what stands under them, the
    /// keys last, and says how many lines are not shown; one that fits is shown whole.
    #[test]
    fn a_long_question_keeps_its_answers_in_the_window() {
        let chrome = Chrome::new().expect("the compiled-in faces load");
        let line = |text: &str, look| Line {
            text: text.to_owned(),
            look,
        };
        let asks = |count: usize| {
            let mut lines = vec![line("Print", LineLook::Title)];
            let kind = "an annotation was not drawn ".repeat(14);
            lines.extend((0..count).map(|_| line(&kind, LineLook::Scrolled)));
            lines.push(line("What a yes does.", LineLook::Quiet));
            lines.push(line("Enter, Escape", LineLook::Quiet));
            lines
        };
        let inner = PRINT_WIDTH - CARD_PADDING * 2.0;
        let of = |count: usize, fit: usize| {
            let rows = rows(&chrome, &asks(count), TEXT_SIZE, inner, fit).laid;
            rows.into_iter().map(|(row, _)| row).collect::<Vec<Label>>()
        };
        let each = wrap(&chrome, &asks(1)[1].text, TEXT_SIZE, inner).len();
        assert!(each > 1, "a line of the list takes several rows");
        let more = |left: usize| Label::new(&format!("… {left} more: Page Down shows them …"));
        let shown = of(300, 34);
        assert!(shown.len() <= 34, "{}", shown.len());
        assert_eq!(shown[shown.len() - 1], Label::new("Enter, Escape"));
        assert_eq!(shown[shown.len() - 2], Label::new("What a yes does."));
        let whole = (34 - 4) / each;
        assert_eq!(shown[shown.len() - 3], more(300 - whole));
        assert_eq!(shown.len(), 4 + whole * each);
        // To the row: one fewer than the whole takes leaves a line out.
        assert_eq!(of(2, 3 + 2 * each).len(), 3 + 2 * each);
        let short = of(2, 2 + 2 * each);
        assert_eq!(short[short.len() - 3], more(1));
        assert!(short.len() <= 2 + 2 * each);
        // A window too low for anything of the list still says that there is one.
        let lowest = of(2, 2);
        assert_eq!(lowest[lowest.len() - 3], more(2));
    }

    /// Finding 3442-C04: whatever the lines' length, going down by pages shows every line whole once at
    /// least, and going up does.
    #[test]
    fn a_page_passes_over_no_line() {
        let chrome = Chrome::new().expect("the compiled-in faces load");
        let measures = Measures::of(500.0, 1.0);
        let says: Vec<String> = (0..60)
            .map(|at| {
                format!(
                    "{at}: {}",
                    "a word ".repeat(if at % 7 == 0 { 2 } else { 85 })
                )
            })
            .collect();
        let card = |from: usize| {
            let line = |text: &str, look| Line {
                text: text.to_owned(),
                look,
            };
            let mut lines = vec![line("Print", LineLook::Title)];
            lines.extend(
                says[from..]
                    .iter()
                    .map(|said| line(said, LineLook::Scrolled)),
            );
            lines.push(line("Enter, Escape", LineLook::Quiet));
            lines
        };
        let whole_at = |from: usize| {
            let shown = rows(
                &chrome,
                &card(from),
                measures.size,
                measures.inner,
                measures.fit,
            );
            from..from + shown.whole
        };
        let page = |from: usize, down: bool| {
            let by = lines_a_page(&chrome, &card(from), &says[..from], &measures, down);
            from.saturating_add_signed(by).min(says.len() - 1)
        };
        for down in [true, false] {
            let mut seen = vec![false; says.len()];
            let mut from = if down { 0 } else { says.len() - 1 };
            loop {
                for at in whole_at(from) {
                    seen[at] = true;
                }
                let to = page(from, down);
                if to == from {
                    break;
                }
                assert!(from.abs_diff(to) < 20, "a page is what the window shows");
                from = to;
            }
            assert!(seen.iter().all(|seen| *seen), "down {down}: {seen:?}");
        }
    }

    /// The card is drawn over the dimmed page, and the chosen queue alone carries the cursor: a
    /// card whose queue is chosen draws one rectangle more than the same card with none chosen.
    #[test]
    fn the_chosen_queue_carries_the_cursor() {
        let chrome = Chrome::new().expect("the compiled-in faces load");
        let card = |look| {
            let lines = [
                Line {
                    text: "Print".to_owned(),
                    look: LineLook::Title,
                },
                Line {
                    text: "Office".to_owned(),
                    look,
                },
            ];
            print_card(&chrome, &lines, 800, 600, 1.0).commands().len()
        };
        assert_eq!(card(LineLook::Chosen), card(LineLook::Offered) + 1);
    }
}
