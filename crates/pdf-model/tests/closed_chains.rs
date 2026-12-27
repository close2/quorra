//! A content stream that invokes itself is read once and named, by every route a stream reaches
//! another by; a stream that only looks like itself, and a deep or a much repeated one, is read
//! whole (3364-N01, ADR 10506).
//!
//! ISO 32000-2 §8.10.1 says a form "produces the same results each time, subject only to the
//! graphics state at the time it is invoked", so a form inside itself in the same state has no
//! finite results. Every fixture that closes does so **twice** in each stream: once would be read
//! to the nesting bound and end, and twice is two to the power of it, so a build without the cut
//! does not fail these tests, it never finishes them. They are therefore read under an allowance,
//! and the count of streams entered is what is asserted.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a malformed fixture should fail loudly, and the sums number its objects"
)]

use std::fmt::Write as _;

use pdf_model::Interpretation;
use pdf_model::view::ViewState;
use pdf_syntax::{Document, Limits};

/// Nested content streams a fixture may enter before its reading is stopped: far more than any
/// here needs, and few enough that a reading of every path ends the test instead of hanging it.
const ALLOWANCE: u64 = 20_000;

/// `/Resources` and the operators of a page, then its objects from number 5 on.
fn document(resources: &str, operators: &str, objects: &[String]) -> Document {
    document_with(resources, operators, "", objects)
}

/// The same, with `entries` beside the page's own.
fn document_with(resources: &str, operators: &str, entries: &str, objects: &[String]) -> Document {
    let mut every = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << {resources} >> \
             /Contents 4 0 R {entries} >>"
        ),
        stream("", operators),
    ];
    every.extend_from_slice(objects);
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in every.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index + 1);
    }
    let at = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n",
        offsets.len() + 1
    );
    Document::open_with_limits(out.into_bytes(), Limits::DEFAULT).expect("the fixture opens")
}

/// A stream object of `entries` holding `operators`.
fn stream(entries: &str, operators: &str) -> String {
    format!(
        "<< {entries} /Length {} >>\nstream\n{operators}\nendstream",
        operators.len()
    )
}

/// A form over the page, with `resources` of its own.
fn form(resources: &str, operators: &str) -> String {
    group(resources, "", operators)
}

/// A form with `entries` beside the ones every form states.
fn group(resources: &str, entries: &str, operators: &str) -> String {
    stream(
        &format!(
            "/Type /XObject /Subtype /Form /BBox [0 0 100 100] {entries} \
             /Resources << {resources} >>"
        ),
        operators,
    )
}

/// A coloured tiling pattern, with `resources` of its own.
fn pattern(resources: &str, operators: &str) -> String {
    stream(
        &format!(
            "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 10 10] \
             /XStep 10 /YStep 10 /Resources << {resources} >>"
        ),
        operators,
    )
}

/// A Type 3 font whose one glyph, `A`, is object `glyph`.
fn type3(glyph: usize, resources: &str) -> String {
    format!(
        "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 10 10] /FontMatrix [0.1 0 0 0.1 0 0] \
         /FirstChar 65 /LastChar 65 /Widths [10] /Encoding << /Differences [65 /a] >> \
         /CharProcs << /a {glyph} 0 R >> /Resources << {resources} >> >>"
    )
}

/// The page's reading under [`ALLOWANCE`].
fn read(document: &Document) -> Interpretation {
    let page = pdf_model::Pages::new(document).get(0).expect("a page");
    let mut state = ViewState::of(document);
    state.set_form_entry_allowance(Some(ALLOWANCE));
    pdf_model::content::interpret_with(document, &page, &state)
}

/// Asserts that `document`'s chain is cut where it closes, within `entered` streams, by name, and
/// that what is painted outside the cut is painted.
fn closes(what: &str, document: &Document, entered: u64) {
    let read = read(document);
    let said = format!("{:?}", read.unsupported);
    assert!(
        read.past_form_entry_allowance().is_none() && read.form_entries <= entered,
        "{what}: {} streams entered, {said}",
        read.form_entries
    );
    assert!(said.contains("NestingCycle"), "{what}: {said}");
    assert!(
        !read.display_list.commands().is_empty(),
        "{what}: its own marks are drawn"
    );
}

/// The form of the finding, in the states that keep it from being decided unread: it sets a
/// colour, it marks before or after placing itself, it selects a graphics state, it is a group.
#[test]
fn a_form_placing_itself_twice_is_read_once() {
    let itself = "/XObject << /F 5 0 R >>";
    let mark = "0 0 9 9 re f";
    for (what, entries, operators) in [
        ("a colour", "", format!("0 g /F Do /F Do {mark}")),
        ("marks first", "", format!("{mark} /F Do /F Do")),
        ("a graphics state", "", format!("/G gs /F Do /F Do {mark}")),
        (
            "a group",
            "/Group << /S /Transparency >>",
            format!("0 g /F Do /F Do {mark}"),
        ),
        (
            "a smaller copy each time",
            "",
            format!("{mark} q .5 0 0 .5 0 0 cm /F Do Q q .5 0 0 .5 50 50 cm /F Do Q"),
        ),
    ] {
        let resources = format!("{itself} /ExtGState << /G << /LW 2 >> >>");
        let document = document(itself, "/F Do", &[group(&resources, entries, &operators)]);
        closes(what, &document, 1);
    }
}

/// §8.7.3.1's cell, §9.6.4's description, §11.6.5.2's group and §12.5.5's appearance, each
/// invoking itself.
#[test]
fn every_other_kind_of_stream_invoking_itself_is_read_once() {
    let cell = "/Pattern << /P 5 0 R >>";
    let fills = "/Pattern cs /P scn 0 0 9 9 re f 0 0 5 5 re f 0 g 0 0 2 2 re f";
    closes(
        "a tiling pattern",
        &document(cell, fills, &[pattern(cell, fills)]),
        4,
    );
    let font = "/Font << /T 5 0 R >>";
    closes(
        "a glyph description",
        &document(
            font,
            "BT /T 10 Tf (A) Tj ET",
            &[
                type3(6, font),
                stream("", "10 0 d0 0 g BT /T 1 Tf (AA) Tj ET 0 0 9 9 re f"),
            ],
        ),
        1,
    );
    let masked = "/ExtGState << /M << /SMask << /S /Luminosity /G 5 0 R >> >> >>";
    closes(
        "a soft mask's group",
        &document(
            masked,
            "/M gs 0 0 50 50 re f",
            &[group(
                masked,
                "/Group << /S /Transparency /CS /DeviceGray >>",
                "/M gs 0 0 9 9 re f /M gs 0 0 5 5 re f",
            )],
        ),
        1,
    );
    closes(
        "an appearance",
        &document_with(
            "",
            "",
            "/Annots [5 0 R]",
            &[
                "<< /Type /Annot /Subtype /Stamp /F 4 /Rect [0 0 90 90] /AP << /N 6 0 R >> >>"
                    .to_owned(),
                form("/XObject << /F 6 0 R >>", "0 g /F Do /F Do 0 0 9 9 re f"),
            ],
        ),
        1,
    );
}

/// The kinds through one another: each chain passes through two or three of them before it closes.
#[test]
fn a_chain_closing_through_streams_of_other_kinds_is_cut_where_it_closes() {
    let form_first = "/XObject << /F 5 0 R >>";
    let mark = "0 g 0 0 2 2 re f";
    closes(
        "a form, a pattern",
        &document(
            form_first,
            "/F Do",
            &[
                form(
                    "/Pattern << /P 6 0 R >>",
                    &format!("/Pattern cs /P scn 0 0 9 9 re f 0 0 5 5 re f {mark}"),
                ),
                pattern(form_first, &format!("{mark} /F Do /F Do")),
            ],
        ),
        16,
    );
    closes(
        "a form, a soft mask",
        &document(
            form_first,
            "/F Do",
            &[
                form(
                    "/ExtGState << /M << /SMask << /S /Luminosity /G 6 0 R >> >> >>",
                    "0 0 50 50 re f /M gs 0 0 9 9 re f",
                ),
                group(
                    form_first,
                    "/Group << /S /Transparency /CS /DeviceGray >>",
                    &format!("{mark} /F Do /F Do"),
                ),
            ],
        ),
        16,
    );
    closes(
        "a form, a glyph, a pattern",
        &document(
            form_first,
            "/F Do",
            &[
                form(
                    "/Font << /T 6 0 R >>",
                    &format!("{mark} BT /T 10 Tf (AA) Tj ET"),
                ),
                type3(7, "/Pattern << /P 8 0 R >>"),
                stream("", "10 0 d0 /Pattern cs /P scn 0 0 9 9 re f 0 0 5 5 re f"),
                pattern(form_first, &format!("{mark} /F Do /F Do")),
            ],
        ),
        64,
    );
}

/// What a form invokes depends on the state it is begun in, so a form met again in another state is
/// not itself: here it fills with the pattern in force, whose cell draws the form in black, and
/// both ends are drawn with nothing reported (ADR 0793's own fixture, twice in the cell).
#[test]
fn a_form_met_again_in_another_state_is_read_again() {
    let document = document(
        "/XObject << /F 5 0 R >> /Pattern << /P 6 0 R >>",
        "/Pattern cs /P scn /F Do",
        &[
            form("", "0 0 10 10 re f"),
            pattern("/XObject << /F 5 0 R >>", "0 g /F Do 0.5 g /F Do"),
        ],
    );
    let read = read(&document);
    assert!(read.unsupported.is_empty(), "{:?}", read.unsupported);
    assert_eq!(read.form_entries, 4, "the form, the cell, the form twice");
    assert_ne!(
        read.display_list.command_count(),
        0,
        "the squares are drawn"
    );
}

/// Sixty forms nested one in the next, none of them in itself: read whole, every mark drawn.
#[test]
fn a_deep_nesting_of_different_forms_is_read_whole() {
    const DEEP: usize = 60;
    let forms: Vec<String> = (0..DEEP)
        .map(|level| {
            if level + 1 == DEEP {
                form("", "0 0 9 9 re f")
            } else {
                form(
                    &format!("/XObject << /F {} 0 R >>", level + 6),
                    "0 0 9 9 re f /F Do",
                )
            }
        })
        .collect();
    let document = document("/XObject << /F 5 0 R >>", "/F Do", &forms);
    let read = read(&document);
    assert!(read.unsupported.is_empty(), "{:?}", read.unsupported);
    assert_eq!(read.form_entries, 60);
    assert_eq!(read.display_list.commands().len(), DEEP);
}

/// One form placed ten thousand times on a page: every placement is read and drawn.
#[test]
fn one_form_placed_ten_thousand_times_is_drawn_every_time() {
    let mut placements = String::new();
    for index in 0..10_000 {
        let _ = write!(
            placements,
            "q 1 0 0 1 {} {} cm /F Do Q ",
            index % 100,
            index / 100
        );
    }
    let document = document(
        "/XObject << /F 5 0 R >>",
        &placements,
        &[form("", "0 0 1 1 re f")],
    );
    let read = read(&document);
    assert!(read.unsupported.is_empty(), "{:?}", read.unsupported);
    assert_eq!(read.form_entries, 10_000);
    assert_eq!(read.display_list.commands().len(), 10_000);
}

/// A page of distinct forms, each placing the next twice, closes nowhere: 2^40 placements over
/// forty streams. A reader nobody watches refuses it by name and hands back no page
/// (`pdf_model::content::interpret_unwatched`, ADR 10507).
#[test]
fn a_fan_out_of_different_forms_is_refused_to_a_reader_nobody_watches() {
    let forms: Vec<String> = (0..40)
        .map(|level| {
            if level == 39 {
                form("", "0 0 9 9 re f")
            } else {
                form(
                    &format!("/XObject << /F {} 0 R >>", level + 6),
                    "0 g /F Do /F Do",
                )
            }
        })
        .collect();
    let document = document("/XObject << /F 5 0 R >>", "/F Do", &forms);
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    let refusal = pdf_model::content::interpret_unwatched(&document, &page)
        .expect_err("a page past the allowance is no page");
    assert_eq!(refusal.allowance, pdf_model::content::HEADLESS_FORM_ENTRIES);
    let (read, _) = pdf_model::content::interpret_ledgered(&document, &page);
    assert!(read.past_form_entry_allowance().is_some());
}
