//! §12.5.6.14's popup windows: the furniture Qt places, and Table 172's `/RC` as the runs a
//! `QTextDocument` is built from (ADRs 1466, 1722).

use crate::bridge::ffi::{QtPopup, QtRichParagraph, QtRichRun, QtTab};

use super::{Host, level, packed};

impl Host {
    /// §12.5.6.14's open popup windows, as the furniture Qt places.
    ///
    /// The clause gives a popup "no appearance stream or associated actions of its own", so there
    /// is nothing of it in the page's pixels and a window is the platform's to draw. The three
    /// texts and the box are `viewer_host::popup`'s, so this host and `viewer-gtk` say the same
    /// thing about one clause.
    pub(crate) fn popups(&self, base: f32) -> Vec<QtPopup> {
        // Qt answers -1 for a font sized in pixels, which has no point size to scale by; ten
        // points is then the base, which is a common label size and only a stand-in.
        let base = if base > 0.0 { base } else { 10.0 };
        let placed = viewer_host::popup::windows(&self.popups_shown);
        placed
            .iter()
            .map(|window| {
                let (x, y, width, height) = window.place;
                let colour = window
                    .colour
                    .map(|colour| (level(colour.r), level(colour.g), level(colour.b)));
                QtPopup {
                    x,
                    y,
                    width,
                    height,
                    title: window.title.to_owned(),
                    modified: viewer_host::popup::modified(window).unwrap_or_default(),
                    text: window.text.to_owned(),
                    thread: viewer_host::popup::thread(window),
                    rich: window
                        .rich
                        .map_or_default(|note| rich_paragraphs(note, base, width)),
                    not_drawn: window
                        .rich
                        // The window sets both font scales and measures a space for a spacing
                        // given as a share of one; what Qt's tab positions cannot say is said
                        // (ADRs 1654, 1666).
                        .and_then(|note| {
                            viewer_host::popup::not_drawn(
                                note,
                                &viewer_host::popup::toolkit_unapplied(note, true),
                            )
                        })
                        .unwrap_or_default(),
                    rich_thread: viewer_host::popup::thread_html(window, base).unwrap_or_default(),
                    coloured: colour.is_some(),
                    red: colour.map_or(0, |rgb| rgb.0),
                    green: colour.map_or(0, |rgb| rgb.1),
                    blue: colour.map_or(0, |rgb| rgb.2),
                    paper: packed(viewer_host::popup::PAPER),
                    edge: packed(viewer_host::popup::EDGE),
                    number: window.annotation.number,
                    generation: window.annotation.generation,
                }
            })
            .collect()
    }
}

/// Table 172's `/RC` as the popup window's `QTextDocument` is built from it, paragraph by paragraph
/// and run by run (ADR 1666).
///
/// `base` is the window's text size in points and `room` its width, which bounds how many default
/// tab stops a paragraph is handed. A list tag is wrapped in a left-to-right isolate, UAX #9's
/// LRI and PDI, so that it reads as one label at the paragraph's start edge and takes no part in
/// its order; a paragraph whose tabs advance by nothing has its tab characters taken out, so that
/// Qt's own default stops are not used where the chapter sets none.
fn rich_paragraphs(
    note: &pdf_model::popup::RichNote,
    base: f32,
    room: f32,
) -> Vec<QtRichParagraph> {
    note.paragraphs
        .iter()
        .map(|paragraph| {
            let advances = viewer_host::popup::advances(paragraph);
            let tag = paragraph.tag.as_ref().map(|tag| {
                let mut run = rich_run(tag, base, true);
                run.text = format!("\u{2066}{}\u{2069} ", run.text);
                run
            });
            let runs = tag
                .into_iter()
                .chain(
                    paragraph
                        .runs
                        .iter()
                        .map(|run| rich_run(run, base, advances)),
                )
                .collect();
            QtRichParagraph {
                align: match paragraph.align {
                    None => 0,
                    Some(pdf_model::popup::RichAlign::Left) => 1,
                    Some(pdf_model::popup::RichAlign::Centre) => 2,
                    Some(pdf_model::popup::RichAlign::Right) => 3,
                    Some(pdf_model::popup::RichAlign::Justify) => 4,
                },
                right_to_left: viewer_host::popup::right_to_left(paragraph),
                indent: f32::from(paragraph.level) * base * 2.0,
                tagged: paragraph.tag.is_some(),
                runs,
                tabs: viewer_host::popup::tab_stops(paragraph, base, 1.0, room)
                    .into_iter()
                    .map(|stop| qt_tab(&stop))
                    .collect(),
            }
        })
        .collect()
}

/// One placed stop as the bridge carries it, its leader with it (ADR 1722).
fn qt_tab(stop: &viewer_host::popup::TabStop) -> QtTab {
    use pdf_model::popup::RichRuleStyle;
    use viewer_host::popup::LeaderPattern;
    let (leader, rule_style, rule_thickness, content) =
        match stop.leader.as_ref().map(|leader| &leader.pattern) {
            None => (0, 0, -1.0, String::new()),
            Some(LeaderPattern::Dots) => (1, 0, -1.0, String::new()),
            Some(LeaderPattern::Rule { style, thickness }) => (
                2,
                match style {
                    RichRuleStyle::Solid => 0,
                    RichRuleStyle::Dashed => 1,
                    RichRuleStyle::Dotted => 2,
                },
                thickness.unwrap_or(-1.0),
                String::new(),
            ),
            Some(LeaderPattern::Content(characters)) => (3, 0, -1.0, characters.clone()),
        };
    QtTab {
        side: match stop.side {
            viewer_host::popup::TabSide::Left => 0,
            viewer_host::popup::TabSide::Centre => 1,
            viewer_host::popup::TabSide::Right => 2,
            viewer_host::popup::TabSide::Decimal => 3,
        },
        at: stop.at,
        leader,
        leader_width: stop.leader.as_ref().map_or(0.0, |leader| leader.width),
        rule_style,
        rule_thickness,
        content,
    }
}

/// [`viewer_host::popup::reached_stop`] as the bridge hands it to `RichNoteView`, whose stops
/// are pixels from the paragraph's left margin: the stop's place, or −1 (ADR 1722).
pub(crate) fn reached_stop(positions: &[f32], from: f32, right_to_left: bool) -> i32 {
    viewer_host::popup::reached_stop(positions, from, right_to_left)
        .and_then(|reached| i32::try_from(reached).ok())
        .unwrap_or(-1)
}

/// [`viewer_host::popup::leader_cycles`], for the grid `RichNoteView` paints a leader on.
pub(crate) fn leader_cycles(from: f32, to: f32, margin: f32, cycle: f32) -> Vec<f32> {
    viewer_host::popup::leader_cycles(from, to, margin, cycle)
}

/// [`viewer_host::popup::rule_pieces`], each piece's left edge and width one after the other.
pub(crate) fn rule_pieces(style: u8, thickness: f32, from: f32, to: f32, margin: f32) -> Vec<f32> {
    use pdf_model::popup::RichRuleStyle;
    let style = match style {
        1 => RichRuleStyle::Dashed,
        2 => RichRuleStyle::Dotted,
        _ => RichRuleStyle::Solid,
    };
    viewer_host::popup::rule_pieces(style, thickness, (from, to), margin)
        .into_iter()
        .flat_map(|(left, width)| [left, width])
        .collect()
}

/// [`viewer_host::popup::rule_thickness`], a thickness below zero being none stated.
pub(crate) fn rule_thickness(stated: f32, em: f32) -> f32 {
    viewer_host::popup::rule_thickness((stated >= 0.0).then_some(stated), em)
}

/// One run as [`QtRichRun`] carries it: its size and stretch from
/// `viewer_host::popup::scaled_face`, its letter spacing under its horizontal scale, a `br` as
/// U+2028, which is Qt's line separator, and its tabs kept only where `tabs` says they advance.
fn rich_run(run: &pdf_model::popup::RichRun, base: f32, tabs: bool) -> QtRichRun {
    let size = viewer_host::popup::size(run, base, 1.0);
    let (points, stretch) = viewer_host::popup::scaled_face(run, size);
    let horizontal = stretch * points / size.max(f32::EPSILON) / 100.0;
    let raised = viewer_host::popup::rise(run, base, 1.0);
    let text = run
        .text
        .chars()
        .filter(|character| tabs || *character != '\t')
        .map(|character| {
            if character == '\n' {
                '\u{2028}'
            } else {
                character
            }
        })
        .collect();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a stretch is held to QFont's own range of 1 to 4000 before it is converted"
    )]
    let stretch = stretch.round().clamp(1.0, 4000.0) as i32;
    QtRichRun {
        text,
        family: viewer_host::popup::family(run)
            .unwrap_or_default()
            .to_owned(),
        points,
        stretch,
        bold: run.bold,
        italic: run.italic,
        coloured: run.colour.is_some(),
        colour: run.colour.map_or(0, packed),
        underlines: run.underlines,
        line_through: run.line_through,
        spacing: viewer_host::popup::letter_spacing(run, base, 1.0, None).unwrap_or_default()
            * horizontal,
        spacing_of_space: match run.letter_spacing {
            pdf_model::popup::RichSpacing::OfSpace(share) => share,
            pdf_model::popup::RichSpacing::Length(_) => 0.0,
        },
        spacing_bound: size * horizontal,
        rise: if raised > 0.0 {
            1
        } else if raised < 0.0 {
            -1
        } else {
            0
        },
    }
}
