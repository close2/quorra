//! The print panel, as the card this window draws for itself (ADR 8998).
//!
//! **The archive card's shape**: a keyboard-driven card over the dimmed page, because this window
//! has no window manager behind its chrome and no toolkit print dialogue. What it shows is
//! [`viewer_host::print_route::panel::Panel::lines`] unchanged — the queues this machine's CUPS
//! listed, the job, and what the panel last said — so every sentence is the host's and this card
//! only places it.

use pdf_render::DisplayList;
use viewer_host::print_route::panel::{Line, LineLook};

use super::{
    CARD_INK, CARD_PADDING, CARD_PAPER, Chrome, DIMMED, RESTRICTION_CURSOR, Style, TEXT_SIZE,
    dimmed, rectangle, wrap,
};

/// How wide the card is, in logical pixels: the archive card's width, room for a queue's name and
/// its description on one line.
const PRINT_WIDTH: f32 = 640.0;

/// The heading's style.
const BOLD: Style = Style {
    bold: true,
    italic: false,
};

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
    let size = TEXT_SIZE * scale;
    let pad = CARD_PADDING * scale;
    let step = size * 1.4;
    let card_wide = PRINT_WIDTH * scale;
    let inner = (card_wide - pad * 2.0).max(0.0);
    let wrapped: Vec<(pdf_font::shaping::Label, LineLook)> = lines
        .iter()
        .flat_map(|line| {
            wrap(chrome, &line.text, size, inner)
                .into_iter()
                .map(move |label| (label, line.look))
        })
        .collect();
    #[expect(
        clippy::cast_precision_loss,
        reason = "a line count and a window's extent, both thousands at most"
    )]
    let (wide, tall, rows) = (width as f32, height as f32, wrapped.len() as f32);
    let card_tall = pad * 2.0 + rows * step;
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
            LineLook::Body | LineLook::Offered => (Style::default(), CARD_INK),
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

    use super::{Chrome, print_card};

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
