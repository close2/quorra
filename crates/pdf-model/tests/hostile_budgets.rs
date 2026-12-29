//! What this program's resource bounds stop, and that each stops it *by name*.
//!
//! `CLAUDE.md` principle 3: "Memory safety is not enough. Explicit memory and time budgets
//! guard against decompression bombs, xref cycles, and pathological content — Rust does not
//! prevent resource exhaustion." The four bounds in `content.rs` are that guard, and **the
//! documents they stop have been opened** (ADR 0271): the survey of 65 944 crawled documents
//! reported 84 refusals over 83 of them.
//!
//! Two of the fixtures below are about a bound on *bytes* rather than on a count —
//! `Limits::max_stream_len`, and the total of a page's `/Contents` parts, which had no bound at
//! all until ADR 0306. They are here rather than beside `pdf-syntax`'s own filter tests because
//! what they assert is what the *page* reports, which is the thing a person sees.
//!
//! # A fixture whose two numbers agree measures neither
//!
//! A count of operators that read the lexer's turns would agree with one that read the operators
//! only on a stream of *zero-operand* operators, which is the one shape where tokens and operators
//! are the same number; §7.8.2 puts an operator after its operands, so a `c` is seven tokens and
//! one operator (ADR 0306). Every fixture here states operands for that reason.
//!
//! # What a count no longer does
//!
//! No count of operators refuses a page (ADR 1809): what a run can exhaust is memory, and the
//! bounds below are each in the unit of what they guard. A stream that only spends time —
//! `a_hundred_million_operators_are_run_to_the_end_of_their_stream` — ends where its bytes end,
//! and Table 31's `max_stream_len` is what ends a longer one, by name.
//!
//! # Where the standard is on a nested construct
//!
//! ISO 32000-2 leaves every one of these to the processor, and Annex C is where it says so.
//! §C.1: "In general, this PDF standard does not restrict the size or quantity of things
//! described in the PDF file format" — and §C.2's Table C.1 has a *Nested objects* row that
//! anticipates a bound like these outright:
//!
//! > As described in this PDF standard, many constructs can be nested including stitching
//! > functions, q / Q operators, XObjects, article threads, etc. However PDF processors may
//! > implement recursive algorithms which may cause issues for excessively nested constructs.
//!
//! and its NOTE gives the one figure the standard prints for any of them:
//!
//! > In previous versions of PDF, a maximum depth of graphics state nesting by q and Q
//! > operators was 28.
//!
//! Annex C is **informative**, so none of that binds; what it does is settle whether 256 is a
//! mean bound, and it is nine times the only number the standard names.
//!
//! # What each test is
//!
//! Every fixture is **generated**, so `doc/todo/03`'s promotion budget pays nothing, and each
//! hostile case is paired with a control just inside the bound — without one, a change that
//! refused *everything* would pass the hostile half and be a blank page. ADR 0271.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a malformed fixture should fail loudly, and the one sum here is an \
              index into a fixture of three objects"
)]

use std::fmt::Write as _;

use pdf_syntax::{Document, Limits};

/// A one-page PDF whose content stream is `operators`, with `extra` objects beside it.
///
/// `resources` is the page's `/Resources` dictionary, written out verbatim so that a fixture
/// can name a form or a pattern it also supplies through `extra`.
fn page(operators: &str, resources: &str, extra: &str) -> Document {
    let length = operators.len();
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources {resources} /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {length} >>\nstream\n{operators}\nendstream\nendobj\n{extra}"
    );
    assemble(&body, Limits::DEFAULT)
}

/// A one-page PDF whose `/Contents` is an array of `parts`, opened under `limits`.
///
/// Table 31 makes the array one stream, which is what gives the concatenation a bound.
fn page_of_parts(parts: &[String], limits: Limits) -> Document {
    let mut names = String::new();
    let mut objects = String::new();
    for (index, part) in parts.iter().enumerate() {
        let number = index + 4;
        let _ = write!(names, "{number} 0 R ");
        let _ = write!(
            objects,
            "{number} 0 obj\n<< /Length {} >>\nstream\n{part}\nendstream\nendobj\n",
            part.len()
        );
    }
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << >> /Contents [{names}] >>\nendobj\n{objects}"
    );
    assemble(&body, limits)
}

/// Wraps a body of objects in a header, a cross-reference table and a trailer.
fn assemble(body: &str, limits: Limits) -> Document {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    Document::open_with_limits(out.into_bytes(), limits).expect("the fixture opens")
}

/// What page one reported, as the survey and the corpus gate print it.
fn reported(document: &Document) -> String {
    let page = pdf_model::Pages::new(document)
        .get(0)
        .expect("the fixture has a page");
    format!("{:?}", pdf_model::interpret(document, &page).unsupported)
}

/// Whether this machine can stand in for the fixture's composite font at all.
///
/// A substituted composite font is reachable only by character (§9.7.4.2), so `pdf-font` takes
/// its substitute from an `sfnt` face the machine offers and never from the compiled-in faces.
/// A machine with none — a CI runner without a font package is one — refuses the font by name
/// before any `CMap` is read, and a bound's sentence cannot be tested on a page that draws no
/// text. That is a fact about the machine, not about the bound, so the tests that need a face
/// say so and skip, the way the corpus tests skip a submodule that is not checked out.
///
/// The question goes to `pdf-font`, which runs the search the load itself runs, rather than to
/// the report's prose: a predicate matching a refusal's *words* would also swallow a refusal the
/// code under test had started giving for some other reason, and a suite that cannot tell those
/// apart is measuring the instrument (`doc/habits/tests-gates-and-reports.md`, ADR 1154).
fn machine_offers_a_face_for(document: &Document) -> bool {
    // Object 5 is the `/Type0` font every fixture below states; a fixture that stopped putting it
    // there would answer `true` here and fail loudly, which is the right way round.
    let font = document.get(pdf_syntax::ObjectId {
        number: 5,
        generation: 0,
    });
    let Some(font) = font.as_dict() else {
        return true;
    };
    pdf_font::LoadedFont::machine_offers_a_substitute(document, font)
}

/// The sentence a test prints where this machine cannot stand in for the fixture's font.
const NO_FACE: &str = "skipped: no sfnt face on this machine can stand in for the fixture's font";

/// How many commands page one produced, for a control that has to actually draw.
fn commands(document: &Document) -> usize {
    let page = pdf_model::Pages::new(document)
        .get(0)
        .expect("the fixture has a page");
    pdf_model::interpret(document, &page)
        .display_list
        .commands()
        .len()
}

/// A stream nesting `q` past `MAX_STATE_DEPTH` is refused, and says which bound refused it.
///
/// Each `q` carries a fresh dash pattern, because what a saved state *costs* is the clone of
/// everything in it and `Stroke::dash_array` is the one field a content stream can make large:
/// this is the shape that turns depth into memory rather than into a counter.
///
/// **The web's one witness wants 337** — `0546285.pdf`, archive `0546` of `cc-main-2021-31`,
/// the only document of 65 944 to reach this bound — which is 12 times Table C.1's figure and
/// is why the bound stays at 256. ADR 0271.
#[test]
fn nesting_the_graphics_state_past_the_bound_is_refused_by_name() {
    let mut content = String::new();
    for index in 0..400 {
        let _ = writeln!(content, "[{} {}] 0 d q", index % 7 + 1, index % 5 + 1);
    }
    let document = page(&content, "<< >>", "");
    let reported = reported(&document);
    assert!(
        reported.contains("MAX_STATE_DEPTH"),
        "400 nested q must be refused by name, not silently truncated: {reported}"
    );
}

/// …and a stream nesting `q` to just inside the bound still draws.
///
/// The control. A guard that refused every `q` would pass the test above and turn the corpus
/// blank, which is `CLAUDE.md`'s trap 1 in one sentence.
#[test]
fn nesting_the_graphics_state_inside_the_bound_still_draws() {
    let mut content = String::new();
    for _ in 0..200 {
        content.push_str("q\n");
    }
    content.push_str("0 0 0 rg 10 10 100 100 re f\n");
    let document = page(&content, "<< >>", "");
    let reported = reported(&document);
    assert_eq!(reported, "[]", "200 nested q is inside the bound");
    assert!(
        commands(&document) > 0,
        "the square under 200 nested q is still drawn"
    );
}

/// A form `XObject` that draws itself is refused, and says which bound refused it.
///
/// **This is what the bound is for, and the web says so.** All four documents of 65 944 that
/// reach `MAX_FORM_DEPTH` are cycles: with the bound lifted sixteenfold to 256 in a scratch
/// build, every one of them reached 256 as well — `0915226.pdf`, `2268260.pdf`, `4974696.pdf`
/// and `6327929.pdf`. Nothing else stops this. The confined worker's address-space ceiling
/// cannot, because unbounded recursion exhausts the *stack* and Rust's guard page turns that
/// into an abort rather than into a report.
///
/// **The crawl's four are cycles; the bound is not argued from that.** The GHOSTSCRIPT
/// tracker's sixteen witnesses hold two finite nestings deeper than sixteen, and ADR 0793 makes
/// the bound what it is in fact — a bound on the stack, at 64, counting every one of §7.8.2's
/// kinds. The tests
/// below this one are that decision's: a cycle through a tiling cell, which the old bound
/// never saw, and a chain the witnesses' depth, which it refused.
#[test]
fn a_form_that_draws_itself_is_refused_by_name() {
    let form = "5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 612 792] \
                /Resources << /XObject << /Fx 5 0 R >> >> /Length 22 >>\n\
                stream\n0 0 0 rg /Fx Do\nendstream\nendobj\n";
    let document = page("/Fx Do", "<< /XObject << /Fx 5 0 R >> >>", form);
    let reported = reported(&document);
    assert!(
        reported.contains("NestingCycle") && reported.contains("/Fx"),
        "a form naming itself is a cycle and must be refused naming it (ADR 1411): {reported}"
    );
}

/// A tiling pattern whose cell is **empty** costs nothing however many sites the file states.
///
/// This fixture used to be the case that made a second constant, `MAX_TILES`, load-bearing:
/// every further site of a marking cell is a copy, charged to the tiling's `MAX_TILE_COPIES` and to
/// the page's `MAX_LIST_BYTES` — but an *empty* cell copies no command, so the loop over
/// `columns × rows` ran the number of times the file's `/XStep` and `/YStep` say and no budget
/// ever moved. **Measured rather
/// than reasoned about** (ADR 0271): with that constant lifted, an empty cell stepped to give
/// 1 000 000 sites interpreted in 889 ms reporting nothing — 0.89 µs a trip — and this fixture
/// states a `/XStep` of 0.001 over a 600-unit fill, 600 000 columns and as many rows,
/// 3.6 × 10¹¹ trips or about **four days** at that rate.
///
/// ADR 0810 retired the constant on the observation this test now pins: a cell with no marks
/// replicated any number of times is no marks, so §8.7.3.1's replication has nothing to do and
/// the loop is not entered. What "costs nothing" means here is that the test finishes — a trip
/// count of 3.6 × 10¹¹ is not a duration this harness would wait for — and that nothing is
/// reported, because nothing was refused: every one of the sites the file asked for is painted,
/// with nothing.
#[test]
fn a_tiling_whose_cell_is_empty_loops_nothing_and_reports_nothing() {
    let pattern = "5 0 obj\n<< /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 1 1] \
                   /XStep 0.001 /YStep 0.001 /Resources << >> /Length 0 >>\n\
                   stream\n\nendstream\nendobj\n";
    let document = page(
        "/Pattern cs /P0 scn 0 0 600 600 re f",
        "<< /Pattern << /P0 5 0 R >> >>",
        pattern,
    );
    let reported = reported(&document);
    assert_eq!(
        reported, "[]",
        "an empty cell stepped every thousandth of a unit paints nothing at every site and is \
         refused nowhere: {reported}"
    );
}

/// A tiling pattern whose cell **marks** is bounded by `MAX_TILE_COPIES`, and says so by name.
///
/// The lattice of the test above with one square in the cell, at a step of 1/1024 — exact in
/// binary, so the arithmetic below is the file's and not the rounding's: 3.8 × 10¹¹ sites of
/// one command each. The cell is 1024 steps across, so no two of its neighbours can share a path
/// (`pdf_render::joined_sites`) and its sites stay copies. Every copy is charged to the tiling's own 65 536 copies and to the page's
/// list bytes before it is made (`Interpreter::repeat_cell`), so what this fixture costs is the
/// tiling's budget and not one command more — `commands` is the copies plus the one site the cell
/// was interpreted at — and the page's budget is left for the operators after it.
#[test]
fn a_tiling_whose_cell_marks_is_bounded_by_its_own_budget() {
    let cell = "0 0 1 1 re f";
    let pattern = format!(
        "5 0 obj\n<< /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 1 1] \
         /XStep 0.0009765625 /YStep 0.0009765625 /Resources << >> /Length {} >>\nstream\n{cell}\nendstream\nendobj\n",
        cell.len()
    );
    let document = page(
        "/Pattern cs /P0 scn 0 0 600 600 re f",
        "<< /Pattern << /P0 5 0 R >> >>",
        &pattern,
    );
    let reported = reported(&document);
    assert!(
        reported.contains("MAX_TILE_COPIES") && !reported.contains("ListBytes"),
        "a marking cell stepped every thousandth of a unit must be refused by the tiling's own \
         budget, by name, and by nothing else: {reported}"
    );
    // A unit cell at a step of 1/1024 over 0..600 spans columns −1024 to 614 400 — 615 425 of
    // them, because a cell one unit wide reaches the fill from a whole unit to the left — so
    // one row alone is over the budget and the prefix is the row's own: 65 536 copies, and the
    // site the cell was interpreted at.
    let commands = commands(&document);
    assert_eq!(
        commands,
        65_536 + 1,
        "the sites laid down are the copies the tiling's budget affords, and the interpreted one"
    );
}

/// …and a lattice past the copies whose sites can be joined is drawn whole (ADR 10202).
///
/// A unit cell stepped every 1/8 over 0..64 spans columns −8 to 512, 521 columns by 521 rows, and
/// each of its 271 441 sites is a rectangle of five segments: past the copies' bound four times over
/// and a twenty-fifth of `MAX_JOINED_SEGMENTS`. The cell is eight steps across, so its sites fall
/// into eight classes a side.
#[test]
fn a_tiling_past_the_copies_is_joined_and_refuses_nothing() {
    let cell = "0 0 1 1 re f";
    let pattern = format!(
        "5 0 obj\n<< /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 1 1] \
         /XStep 0.125 /YStep 0.125 /Resources << >> /Length {} >>\nstream\n{cell}\nendstream\nendobj\n",
        cell.len()
    );
    let document = page(
        "/Pattern cs /P0 scn 0 0 64 64 re f",
        "<< /Pattern << /P0 5 0 R >> >>",
        &pattern,
    );
    assert_eq!(reported(&document), "[]", "every site is painted");
    assert_eq!(rectangles(&document), 521 * 521, "and each of them once");
    let commands = commands(&document);
    assert!(
        commands <= 64 * 9,
        "sixty-four classes of three blocks a side at most: {commands}"
    );
}

/// …and one past `MAX_JOINED_SEGMENTS` says so by name and keeps whole rows, on ADR 0477's
/// argument.
///
/// A cell of 1/64 at a step of 1/64 over 0..100 spans columns and rows −1 to 6400, 6402 of each:
/// forty-one million sites of five segments. The bound is 2²⁵ segments, 6 710 886 rectangles, which
/// is 1048 whole rows and not the 1049th.
#[test]
fn a_tiling_over_its_budget_keeps_whole_rows() {
    let cell = "0 0 0.015625 0.015625 re f";
    let pattern = format!(
        "5 0 obj\n<< /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 0.015625 0.015625] \
         /XStep 0.015625 /YStep 0.015625 /Resources << >> /Length {} >>\nstream\n{cell}\nendstream\nendobj\n",
        cell.len()
    );
    let document = page(
        "/Pattern cs /P0 scn 0 0 100 100 re f",
        "<< /Pattern << /P0 5 0 R >> >>",
        &pattern,
    );
    let reported = reported(&document);
    assert!(
        reported.contains("MAX_JOINED_SEGMENTS") && !reported.contains("ListBytes"),
        "forty-one million sites are over the tiling's budget and said so: {reported}"
    );
    let laid = rectangles(&document);
    assert_eq!(laid % 6402, 0, "whole rows of 6402 sites: {laid}");
    assert_eq!(laid / 6402, 1048, "as many as the budget affords");
}

/// …and a cell whose every mark lies past its box paints nothing, at any number of sites.
#[test]
fn a_tiling_whose_box_leaves_no_mark_lays_nothing_and_refuses_nothing() {
    let cell = "2 0 1 1 re f";
    let pattern = format!(
        "5 0 obj\n<< /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 0.125 0.125] \
         /XStep 0.125 /YStep 0.125 /Resources << >> /Length {} >>\nstream\n{cell}\nendstream\nendobj\n",
        cell.len()
    );
    let document = page(
        "/Pattern cs /P0 scn 0 0 64 64 re f",
        "<< /Pattern << /P0 5 0 R >> >>",
        &pattern,
    );
    assert_eq!(reported(&document), "[]", "nothing is wanted and missing");
    assert_eq!(rectangles(&document), 0, "and nothing is laid");
}

/// …and one past the *page's* bytes keeps the whole rows that fit, inside a block's height too
/// (3337-C06).
///
/// Cells of 1/8 over 600 by 8 units are rows of 4802 sites, 24 010 segments, and a block is 32
/// rows. The list is lowered to a bound that holds some rows of the first block and not all.
#[test]
fn a_tiling_past_the_pages_bytes_keeps_the_rows_that_fit() {
    let cell = "0 0 0.125 0.125 re f";
    let pattern = format!(
        "5 0 obj\n<< /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 0.125 0.125] \
         /XStep 0.125 /YStep 0.125 /Resources << >> /Length {} >>\nstream\n{cell}\nendstream\nendobj\n",
        cell.len()
    );
    let document = page(
        "/Pattern cs /P0 scn 0 0 600 8 re f",
        "<< /Pattern << /P0 5 0 R >> >>",
        &pattern,
    );
    let sites_a_row = 4802;
    let row_bytes = sites_a_row * 5 * size_of::<pdf_render::PathCommand>();
    for rows in [3, 5, 20] {
        // Half a row over: room for the blocks' own commands and not for another row.
        let interpretation = interpreted_under(row_bytes * rows + row_bytes / 2, &document);
        assert!(
            refused_by_the_list(&interpretation),
            "the rows left out are said: {:?}",
            interpretation.unsupported
        );
        assert_eq!(
            rectangles_of(&interpretation.display_list),
            sites_a_row * rows,
            "{rows} whole rows fit and are laid"
        );
    }
}

/// The rectangles the page's commands hold between them, a joined path's every one counted.
fn rectangles(document: &Document) -> usize {
    let page = pdf_model::Pages::new(document)
        .get(0)
        .expect("the fixture has a page");
    rectangles_of(&pdf_model::interpret(document, &page).display_list)
}

/// As [`rectangles`], of a list already made.
fn rectangles_of(list: &pdf_render::DisplayList) -> usize {
    list.commands()
        .iter()
        .filter_map(pdf_render::Command::path)
        .map(|path| path.commands().len() / 5)
        .sum()
}

/// A fill whose *edges* are the bomb: the reach scan is bounded by the page, not by the file.
///
/// `pdf_render::lattice_reach` cuts the lattice to the sites a fill's interior can touch, and asking costs one
/// pass over the path's edges **per row band**. A row that reaches no site copies nothing, so
/// neither `MAX_LIST_BYTES` nor `MAX_TILE_COPIES` sees it — which is exactly the shape ADR 0810
/// retired `MAX_TILES` for, one level in. This fixture is that shape: twenty thousand unit
/// squares stacked at the origin and one more six hundred units above them, so `span` states a
/// lattice of a million rows at `/YStep 0.0006` of which all but three thousand reach nothing,
/// against a path of a hundred thousand edges. Unbounded that is about 10^11 edge tests, which
/// is hours; `Interpreter::MAX_REACH_SCAN` stops the *asking* after four million of them and the
/// rows are then taken whole, so the copies budget ends the loop as it does anywhere else.
///
/// The assertion is that this returns at all, and that it returns saying which budget stopped
/// it. A test whose failure mode is the harness's timeout is still the test for a loop whose
/// defect is that it does not finish (ADR 0810).
#[test]
fn a_fill_of_many_edges_does_not_pay_for_the_rows_it_cannot_reach() {
    let cell = "0 0 1 1 re f";
    let pattern = format!(
        "5 0 obj\n<< /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 1 1] \
         /XStep 1 /YStep 0.0006 /Resources << >> /Length {} >>\nstream\n{cell}\nendstream\nendobj\n",
        cell.len()
    );
    let mut operators = String::from("/Pattern cs /P0 scn ");
    for _ in 0..20_000 {
        operators.push_str("0 0 1 1 re ");
    }
    operators.push_str("0 600 1 1 re f");
    let document = page(&operators, "<< /Pattern << /P0 5 0 R >> >>", &pattern);
    let reported = reported(&document);
    assert!(
        reported.contains("MAX_TILE_COPIES"),
        "a million rows of a lattice this fill barely touches must end at the copies budget, \
         by name: {reported}"
    );
    let commands = commands(&document);
    assert!(
        commands <= 65_536 + 20_002,
        "the copies are the tiling's budget and the rest is the fill's own path: {commands}"
    );
}

/// …and a tiling whose cell count is inside the bound still paints.
#[test]
fn a_tiling_inside_the_bound_still_paints() {
    let cell = "1 0 0 rg 0 0 10 10 re f";
    let pattern = format!(
        "5 0 obj\n<< /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 10 10] \
         /XStep 20 /YStep 20 /Resources << >> /Length {} >>\nstream\n{cell}\nendstream\nendobj\n",
        cell.len()
    );
    let document = page(
        "/Pattern cs /P0 scn 0 0 400 400 re f",
        "<< /Pattern << /P0 5 0 R >> >>",
        &pattern,
    );
    let reported = reported(&document);
    assert_eq!(reported, "[]", "20 x 20 cells over 400 units is 400 tiles");
    assert!(
        commands(&document) > 100,
        "four hundred cells each paint a square"
    );
}

/// A content stream of a hundred million operators is run to its end and refused nothing.
///
/// **No count refuses a page** (ADR 1809). The project owner's A1 drawing states 28 992 250
/// operators and an operator budget cut it, first at four million and then at forty; a count is a
/// bound on time, and time is the person's to stop rather than the program's to ration (ADR 0657).
/// So what ends this stream is its own end: every token spends at least a byte, and Table 31's
/// `max_stream_len` bounds the bytes, which the next test reaches by name. The square after the
/// hundred million `0 g` is what says the run got there.
///
/// `0 g` is §8.6.8's "set the colour space to `DeviceGray` … and set the gray level", two lexer
/// tokens and one operator, and it keeps nothing — the shape a memory budget cannot see, which is
/// why it is the one whose end is asserted. Its 400 MB are deflated into the fixture, so the file
/// is under a megabyte and the 400 MB are read through the window a few kilobytes at a time.
#[test]
fn a_hundred_million_operators_are_run_to_the_end_of_their_stream() {
    let document = deflated_page(
        &zero_g(100_000_000, "0 0 0 rg 10 10 100 100 re f\n"),
        Limits::DEFAULT,
    );
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.unsupported.is_empty(),
        "a hundred million operators are refused nothing: {:?}",
        interpretation.unsupported
    );
    assert_eq!(
        interpretation.display_list.command_count(),
        1,
        "and the square after them is drawn"
    );
}

/// …and the same stream past `max_stream_len` is ended by that bound, by name, with its prefix.
///
/// The bound is lowered to four megabytes rather than the stream raised past a gibibyte; what is
/// under test is which bound ends a stream that keeps nothing, and that it says so.
#[test]
fn a_stream_of_operators_past_its_byte_bound_is_ended_by_it_by_name() {
    let limits = Limits {
        max_stream_len: 4 << 20,
        ..Limits::DEFAULT
    };
    let document = deflated_page(&zero_g(2_000_000, "0 0 0 rg 10 10 100 100 re f\n"), limits);
    let reported = reported(&document);
    assert!(
        reported.contains("TooLarge") && reported.contains(&(4_usize << 20).to_string()),
        "eight megabytes against a bound of four are ended by `max_stream_len`, by name: {reported}"
    );
    assert_eq!(
        commands(&document),
        0,
        "and what is past the bound is not drawn"
    );
}

/// An image whose stream passes `max_stream_len` is refused as this reader's decline, naming the
/// bound and its figure, and not as a malformed image (ADR 8029).
///
/// ISO 32000-2 §7.4.1 has a filter "convert the information back to its original form"; a decode
/// stopped at a bound this reader sets had more of that form to give, so the report may not say
/// the image's bytes are at fault. `/Predictor 12` keeps the stream off the window that decodes an
/// image behind no codec only as far as its grid (ADR 3273), so the stage's own bound is what ends
/// it: 256 rows of a tag byte and 256 samples are 65 792 bytes against a bound of 16 384.
#[test]
fn an_image_past_its_stream_bound_is_declined_by_name_and_not_called_malformed() {
    let limits = Limits {
        max_stream_len: 16_384,
        ..Limits::DEFAULT
    };
    let document = image_page(limits);
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let unsupported = pdf_model::interpret(&document, &page).unsupported;
    let image = unsupported
        .iter()
        .find_map(|report| match report {
            pdf_model::content::Unsupported::Image { name } => Some((report, name)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the image is reported: {unsupported:?}"));
    assert_eq!(
        image.1,
        "Im0: its stream was not decoded: /FlateDecode decoded past this reader's bound of 16384 \
         bytes",
        "the bound is named with its figure"
    );
    assert!(
        !image.0.is_a_fault_of_the_images_own_bytes(),
        "and the decline is not the image's fault"
    );

    // The control: the same document under the default bound draws its image and reports nothing.
    let document = image_page(Limits::DEFAULT);
    assert_eq!(
        reported(&document),
        "[]",
        "inside the bound nothing is refused"
    );
    assert_eq!(commands(&document), 1, "and the image is drawn");
}

/// A one-page PDF drawing one 256 × 256 eight-bit grey image whose samples are zlib-deflated rows
/// under `/Predictor 12`, opened under `limits`.
fn image_page(limits: Limits) -> Document {
    use std::io::Write as _;
    let mut rows = Vec::with_capacity(256 * 257);
    for _ in 0..256 {
        // Table 9's PNG tag 2, Up: every row repeats the one above it, which starts at zero.
        rows.push(2);
        rows.extend(std::iter::repeat_n(0x80_u8, 256));
    }
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&rows).expect("writing to a vector");
    let deflated = encoder.finish().expect("finishing a vector");
    let mut hex = String::with_capacity(deflated.len() * 2 + 1);
    for byte in &deflated {
        let _ = write!(hex, "{byte:02x}");
    }
    hex.push('>');
    let operators = "q 100 0 0 100 10 10 cm /Im0 Do Q";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /XObject << /Im0 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{operators}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /XObject /Subtype /Image /Width 256 /Height 256 /ColorSpace /DeviceGray \
         /BitsPerComponent 8 /Length {} /Filter [/ASCIIHexDecode /FlateDecode] \
         /DecodeParms [null << /Predictor 12 /Columns 256 >>] >>\nstream\n{hex}\n\
         endstream\nendobj\n",
        operators.len(),
        hex.len()
    );
    assemble(&body, limits)
}

/// `count` lines of `0 g`, and `tail` after them, deflated by zlib.
fn zero_g(count: usize, tail: &str) -> Vec<u8> {
    use std::io::Write as _;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let chunk = "0 g\n".repeat(1 << 16);
    let mut left = count;
    while left > 0 {
        let lines = left.min(1 << 16);
        encoder
            .write_all(&chunk.as_bytes()[..lines * 4])
            .expect("writing to a vector cannot fail");
        left -= lines;
    }
    encoder
        .write_all(tail.as_bytes())
        .expect("writing to a vector cannot fail");
    encoder
        .finish()
        .expect("finishing into a vector cannot fail")
}

/// A one-page PDF whose content stream is `deflated`, carried as hexadecimal so that the body
/// stays text, opened under `limits`.
fn deflated_page(deflated: &[u8], limits: Limits) -> Document {
    let mut hex = String::with_capacity(deflated.len() * 2 + 1);
    for byte in deflated {
        let _ = write!(hex, "{byte:02x}");
    }
    hex.push('>');
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} /Filter [/ASCIIHexDecode /FlateDecode] >>\nstream\n{hex}\n\
         endstream\nendobj\n",
        hex.len()
    );
    assemble(&body, limits)
}

/// A form read again and again charges what it keeps every time it is read: its painted path's
/// segments and the strings its spans copy out of their property list (ADR 1810).
///
/// Neither is a mark the list's commands carry, and before ADR 1810 neither was charged: an
/// operator budget bounded them by counting the segments and the sections. With no count, a form
/// invoked through a fan-out of `Do`s builds its path and copies its `/Alt` once per invocation
/// at no cost to the operators of the page, so the budget has to see both. The fixture invokes
/// one form sixty-four times; the assertion is the floor the two charges alone make.
#[test]
fn a_form_read_again_and_again_charges_what_it_keeps_every_time() {
    const SEGMENTS: usize = 1000;
    const ALT: usize = 65_536;
    const READS: usize = 64;
    let mut form = String::from("/Span /P0 BDC EMC 0 0 m\n");
    form.push_str(&"1 1 l\n".repeat(SEGMENTS));
    form.push_str("f\n");
    let objects = format!(
        "5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 612 792] \
         /Resources << /Properties << /P0 6 0 R >> >> /Length {} >>\nstream\n{form}\nendstream\nendobj\n\
         6 0 obj\n<< /Alt ({}) >>\nendobj\n",
        form.len(),
        "a".repeat(ALT)
    );
    let document = page(
        &"/F Do\n".repeat(READS),
        "<< /XObject << /F 5 0 R >> >>",
        &objects,
    );
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.unsupported.is_empty(),
        "nothing is refused: {:?}",
        interpretation.unsupported
    );
    let segment = size_of::<pdf_render::geom::PathCommand>();
    let floor = READS * (SEGMENTS * segment + ALT);
    assert!(
        interpretation.list_bytes >= floor,
        "sixty-four reads charge sixty-four paths and sixty-four copies of the string: {} < {floor}",
        interpretation.list_bytes
    );
}

/// 2491-Q11: a stroke's dash array is charged where the stroke is made, from the stroke itself.
///
/// Each stroke clones the dash array in force when it is made (§8.4.3.6), so a form that sets a
/// long dash, strokes once and restores the state keeps one copy of the array per reading. The
/// budget charged the commands added since its check at the dash in force *at the check*, which
/// after `Q` is none, so sixty-four such strokes were charged as dashless (ADR 5848).
#[test]
fn a_dash_set_and_restored_around_each_stroke_is_charged_for_every_stroke() {
    const DASH: usize = 4096;
    const READS: usize = 64;
    let form = format!("q [{}] 0 d 0 0 m 100 100 l S Q\n", "1 ".repeat(DASH));
    let objects = format!(
        "5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 612 792] /Length {} >>\n\
         stream\n{form}\nendstream\nendobj\n",
        form.len()
    );
    let document = page(
        &"/F Do\n".repeat(READS),
        "<< /XObject << /F 5 0 R >> >>",
        &objects,
    );
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.unsupported.is_empty(),
        "nothing is refused: {:?}",
        interpretation.unsupported
    );
    let floor = READS * DASH * size_of::<f32>();
    assert!(
        interpretation.list_bytes >= floor,
        "sixty-four strokes charge sixty-four dash arrays: {} < {floor}",
        interpretation.list_bytes
    );
}

/// …and a stream of *many tokens and few operators* is not refused at all.
///
/// The shape of a hand-traced drawing, all cubic Béziers and no text: §7.8.2 puts an operator
/// after its operands, so `x1 y1 x2 y2 x3 y3 c` is seven tokens and one operator. The fixture
/// states **6.05 million lexer tokens and 1.65 million operators**, a curve and an `n` at a time,
/// so it keeps nothing a memory budget sees, and it is refused nothing (ADRs 0306, 1809). Its
/// curves each follow an `m`, because ISO 32000-2 §8.5.2.1 makes a curve with no current point an
/// error and `Unsupported::UndefinedCurrentPoint` would report it.
#[test]
fn a_stream_of_many_tokens_and_few_operators_still_draws() {
    // `m` gives §8.5.2.1 the current point the `c` after it starts from, `c` appends a cubic
    // Bézier — six operands, seven tokens — and `n` ends the path so that the fixture does not
    // accumulate half a million segments in one path object.
    let mut content = "0 0 0 rg 10 10 100 100 re f\n".to_owned();
    content.push_str(&"0 0 m 0 0 0 0 0 0 c\nn\n".repeat(550_000));
    let document = page(&content, "<< >>", "");
    let reported = reported(&document);
    assert_eq!(
        reported, "[]",
        "1.65 million operators and 6.05 million tokens are refused nothing: {reported}"
    );
    assert!(
        commands(&document) > 0,
        "and the square stated before the curves is still drawn"
    );
}

/// A page whose `/Contents` parts add up past `max_stream_len` says so, and names the bound.
///
/// **There was no total at all until ADR 0306.** One part was bounded and the concatenation was
/// not, and `/Contents` may hold `max_array_len` = 2²⁰ entries. ISO 32000-2 §7.7.3.3's Table 31
/// is what gives the concatenation a bound without inventing a second number:
///
/// > If the value is an array, the effect shall be as if all of the streams in the array were
/// > concatenated with at least one white-space character added between the streams' data, in
/// > order, to form a single stream.
///
/// So the array *is* one stream, and the bound one stream gets is the bound it gets. The
/// fixture moves the bound rather than building a gibibyte to reach it.
#[test]
fn contents_parts_adding_up_past_the_bound_are_refused_by_name() {
    let part = "0 g\n".repeat(100);
    let limits = Limits {
        max_stream_len: 1000,
        ..Limits::DEFAULT
    };
    let document = page_of_parts(&[part.clone(), part.clone(), part], limits);
    let reported = reported(&document);
    assert!(
        reported.contains("TooLarge"),
        "three parts of 400 bytes against a bound of 1000 must be refused by name: {reported}"
    );
}

/// …and parts adding up to less than the bound are one stream, drawn.
#[test]
fn contents_parts_inside_the_bound_are_one_stream() {
    let limits = Limits {
        max_stream_len: 1000,
        ..Limits::DEFAULT
    };
    let document = page_of_parts(
        &[
            "0 0 0 rg\n".to_owned(),
            "10 10 100 100 re\n".to_owned(),
            "f\n".to_owned(),
        ],
        limits,
    );
    let reported = reported(&document);
    assert_eq!(reported, "[]", "three short parts are inside the bound");
    assert!(
        commands(&document) > 0,
        "and the square, whose operator is in the third part and whose operands are in the \
         second, is drawn — which is what Table 31's concatenation means"
    );
}

/// **A `/Mask` that names an image mask carrying a mask of its own is refused, not followed.**
///
/// Found by the `page` fuzz target, and it is not a budget: `decode_parts` →
/// `apply_explicit_mask` → `decode` → `decode_parts` with **no bound at all** lets a stencil
/// naming itself overflow the stack. §C.2's *Nested objects* row above
/// anticipates exactly this — "PDF processors may implement recursive algorithms which may cause
/// issues for excessively nested constructs" — but the bound here needs no constant, because
/// Table 87 gives an image mask no `/Mask` and there is no depth beyond one to allow. ADR 0399.
///
/// The fixture is generated for the reason this file's header gives, and for a second one: the
/// artefact libFuzzer wrote is a mutation of a `SafeDocs` member of a Common Crawl archive, which
/// `.gitignore` and `doc/third-party-data.md` keep out of this history.
#[test]
fn an_image_mask_that_masks_itself_is_refused_by_name() {
    let document = page(
        "q 100 0 0 100 0 0 cm /Im Do Q",
        "<< /XObject << /Im 5 0 R >> >>",
        "5 0 obj\n<< /Type /XObject /Subtype /Image /Width 2 /Height 2 \
         /BitsPerComponent 8 /ColorSpace /DeviceGray /Mask 6 0 R /Length 4 >>\n\
         stream\n\x01\x02\x03\x04\nendstream\nendobj\n\
         6 0 obj\n<< /Type /XObject /Subtype /Image /Width 2 /Height 2 \
         /ImageMask true /Mask 6 0 R /Length 2 >>\nstream\n\x08\x40\nendstream\nendobj\n",
    );
    let reported = reported(&document);
    assert!(
        reported.contains("carrying a /Mask of its own"),
        "a stencil whose own /Mask is itself must be refused by name: {reported}"
    );
    assert!(
        commands(&document) > 0,
        "and the base image is still drawn, unmasked — Table 87's rule is about the mask"
    );
}

/// **The same door on §11.6.5.2's side**: an `/SMask` carrying a `/Mask` is refused, not followed.
///
/// Table 143 says of a soft-mask image's `/Mask` entry "Shall be absent", and the `/SMask`-inside-
/// `/SMask` half of that row was already guarded while this half was not — so `apply_soft_mask`
/// reached `apply_explicit_mask` and the descent was unbounded from there. ADR 0399.
#[test]
fn a_soft_mask_carrying_an_explicit_mask_is_refused_by_name() {
    let document = page(
        "q 100 0 0 100 0 0 cm /Im Do Q",
        "<< /XObject << /Im 5 0 R >> >>",
        "5 0 obj\n<< /Type /XObject /Subtype /Image /Width 2 /Height 2 \
         /BitsPerComponent 8 /ColorSpace /DeviceGray /SMask 6 0 R /Length 4 >>\n\
         stream\n\x01\x02\x03\x04\nendstream\nendobj\n\
         6 0 obj\n<< /Type /XObject /Subtype /Image /Width 2 /Height 2 \
         /BitsPerComponent 8 /ColorSpace /DeviceGray /Mask 6 0 R /Length 4 >>\n\
         stream\n\x10\x20\x30\x40\nendstream\nendobj\n",
    );
    let reported = reported(&document);
    assert!(
        reported.contains("carries a /Mask of its own"),
        "a soft mask whose own /Mask is itself must be refused by name: {reported}"
    );
    assert!(
        commands(&document) > 0,
        "and the base image is still drawn, opaque — Table 143's rule is about the mask"
    );
}

/// A tiling pattern whose cell fills with the pattern itself is refused by name.
///
/// **The counter lives in `Interpreter::run`, where every kind of nested stream passes** (ADR
/// 0793). A cell run at a fixed depth, so that a pattern reached from a pattern starts counting
/// again from there, bounds the nesting of cells not at all, and this seven-object file then
/// recurses until the guard page aborts the process (`fatal runtime error: stack overflow`).
#[test]
fn a_tiling_pattern_whose_cell_fills_with_itself_is_refused_by_name() {
    let pattern = "5 0 obj\n<< /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 612 792] \
                   /XStep 612 /YStep 792 /Resources << /Pattern << /P 5 0 R >> >> \
                   /Length 35 >>\nstream\n/Pattern cs /P scn 0 0 612 792 re f\nendstream\nendobj\n";
    let document = page(
        "/Pattern cs /P scn 0 0 612 792 re f",
        "<< /Pattern << /P 5 0 R >> >>",
        pattern,
    );
    let reported = reported(&document);
    assert!(
        reported.contains("NestingCycle"),
        "a cell filling with its own pattern is a cycle and must be refused by name: {reported}"
    );
}

/// A form filling with a pattern whose cell draws the form is refused by name.
///
/// The same hole from the form's side: the form counted one level, the cell reset the count,
/// and the two alternated until the stack was gone. §7.8.2 names both as content streams and
/// one counter now sees both.
#[test]
fn a_form_and_a_tiling_cell_that_reach_each_other_are_refused_by_name() {
    let objects = "5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 612 792] \
                   /Resources << /Pattern << /P 6 0 R >> >> /Length 35 >>\nstream\n\
                   /Pattern cs /P scn 0 0 612 792 re f\nendstream\nendobj\n\
                   6 0 obj\n<< /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 612 792] \
                   /XStep 612 /YStep 792 /Resources << /XObject << /F 5 0 R >> >> \
                   /Length 5 >>\nstream\n/F Do\nendstream\nendobj\n";
    let document = page("/F Do", "<< /XObject << /F 5 0 R >> >>", objects);
    let reported = reported(&document);
    assert!(
        reported.contains("NestingCycle"),
        "a form and a cell reaching each other are a cycle and must be refused by name: \
         {reported}"
    );
}

/// A `d0` glyph description filling with a pattern whose cell shows the glyph is refused by
/// name.
///
/// The corpus's `ContentStreamCycleType3insideType3.pdf` is this shape with a `d1` glyph, and
/// it terminated only because §8.6.8 makes a `d1` description ignore the `scn` that selects
/// the pattern — so the cycle was never entered and the hole never showed. A `d0` glyph keeps
/// its colour operators, enters the cycle, and until ADR 0793 overflowed the stack.
#[test]
fn a_coloured_glyph_and_a_tiling_cell_that_reach_each_other_are_refused_by_name() {
    let objects = "5 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 750 750] \
                   /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /sq 6 0 R >> \
                   /Encoding << /Type /Encoding /Differences [97 /sq] >> \
                   /FirstChar 97 /LastChar 97 /Widths [1000] \
                   /Resources << /Pattern << /P 7 0 R >> >> >>\nendobj\n\
                   6 0 obj\n<< /Length 45 >>\nstream\n\
                   1000 0 d0\n/Pattern cs /P scn 0 0 750 750 re f\nendstream\nendobj\n\
                   7 0 obj\n<< /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 612 792] \
                   /XStep 612 /YStep 792 /Resources << /Font << /T 5 0 R >> >> \
                   /Length 30 >>\nstream\nBT /T 1000 Tf 0 0 Td (a) Tj ET\nendstream\nendobj\n";
    let document = page(
        "BT /T 100 Tf 10 10 Td (a) Tj ET",
        "<< /Font << /T 5 0 R >> >>",
        objects,
    );
    let reported = reported(&document);
    assert!(
        reported.contains("NestingCycle"),
        "a glyph and a cell reaching each other are a cycle and must be refused by name: \
         {reported}"
    );
}

/// A chain of `depth` form `XObject`s, each drawing the next and the last filling a square.
///
/// The shape of the two witnesses that reopened the bound: pdftk wraps a page's content in a
/// form each time a stamp is applied, and Aspose.Pdf nests a boxed paragraph thirty-three to
/// sixty-four deep (`doc/todo/03` section 39).
fn chain_of_forms(depth: usize) -> Document {
    let mut objects = String::new();
    for level in 0..depth {
        let number = level + 5;
        let (resources, content) = if level + 1 == depth {
            (String::new(), "0 0 0 rg 10 10 100 100 re f".to_owned())
        } else {
            (
                format!(" /Resources << /XObject << /F {} 0 R >> >>", number + 1),
                "/F Do".to_owned(),
            )
        };
        let _ = write!(
            objects,
            "{number} 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 612 792]{resources} \
             /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
            content.len()
        );
    }
    page("/F Do", "<< /XObject << /F 5 0 R >> >>", &objects)
}

/// A chain of forms deeper than the old bound draws whole and reports nothing.
///
/// Forty is between the two witnesses' depths. Sixteen drew this as a blank page with a
/// report, which is what `GHOSTSCRIPT-697655-0.pdf` and `GHOSTSCRIPT-695948-0.zip-0.pdf`
/// looked like until ADR 0793.
#[test]
fn a_chain_of_forms_the_witnesses_deep_draws_whole() {
    let document = chain_of_forms(40);
    let reported = reported(&document);
    assert_eq!(reported, "[]", "forty nested forms are inside the bound");
    assert!(
        commands(&document) > 0,
        "the square at the bottom of forty nested forms is drawn"
    );
}

/// The bound is sixty-four nested streams, and the sixty-fifth is refused by name.
///
/// The value is ADR 0793's: about 9 KiB of stack per level for the costliest kind under
/// `[profile.release]`, so sixty-four levels stay well under half of the 2 MiB a default
/// thread has. Both halves are asserted so that a change which moved the value in either
/// direction is seen here rather than in a corpus.
#[test]
fn the_sixty_fourth_nested_form_draws_and_the_sixty_fifth_is_refused_by_name() {
    let at_the_bound = chain_of_forms(64);
    assert_eq!(
        reported(&at_the_bound),
        "[]",
        "sixty-four nested forms draw"
    );
    assert!(
        commands(&at_the_bound) > 0,
        "and the square at the bottom is drawn"
    );

    let past_it = chain_of_forms(65);
    let reported = reported(&past_it);
    assert!(
        reported.contains("MAX_FORM_DEPTH") && !reported.contains("NestingCycle"),
        "the sixty-fifth nested form is refused by name, as a depth and not as a cycle: \
         {reported}"
    );
}

/// A fan-out of forms that mark nothing, `levels` deep, invoked by the page beside a form `/G` that
/// fills a square.
///
/// Form *k* states `/F Do /F Do` with its `/F` the form one level down, and the last one is empty,
/// so the page's one `/F Do` asks for 2^`levels` readings of streams that keep nothing — the shape
/// review 2307's S04 names, which no memory bound sees because nothing is kept.
fn fan_out_of_forms_that_mark_nothing(levels: usize, page_content: &str) -> Document {
    fan_out_of_forms(
        levels,
        "/F Do /F Do",
        &Leaf::Plain(String::new()),
        page_content,
    )
}

/// What the last form of [`fan_out_of_forms`] states.
enum Leaf {
    /// Content written as it stands.
    Plain(String),
    /// Content deflated and carried as hexadecimal, so that a long leaf is a short file.
    Deflated(Vec<u8>),
}

/// A fan-out of forms `levels` deep: every form but the last states `node`, whose `/F` is the
/// form one level down, and the last states `leaf`. Every form's `/BBox` is the page. Beside them
/// the page's resources name `/G`, a form that fills a square, so that a page whose fan-out was
/// cut short can be told from one that went on to draw what follows it.
fn fan_out_of_forms(levels: usize, node: &str, leaf: &Leaf, page_content: &str) -> Document {
    edited_fan_out_of_forms(levels, node, leaf, page_content, &|_, object| object)
}

/// [`fan_out_of_forms`] with each form's object written as `edit` makes it from its level and its
/// text as the fan-out would write it: the damage a fixture states, at the level it states it.
fn edited_fan_out_of_forms(
    levels: usize,
    node: &str,
    leaf: &Leaf,
    page_content: &str,
    edit: &dyn Fn(usize, String) -> String,
) -> Document {
    let mut objects = String::new();
    for level in 0..levels {
        let number = level + 6;
        let (resources, filter, content) = if level + 1 == levels {
            match leaf {
                Leaf::Plain(content) => (String::new(), "", content.clone()),
                Leaf::Deflated(deflated) => {
                    let mut hex = String::with_capacity(deflated.len() * 2 + 1);
                    for byte in deflated {
                        let _ = write!(hex, "{byte:02x}");
                    }
                    hex.push('>');
                    (
                        String::new(),
                        " /Filter [/ASCIIHexDecode /FlateDecode]",
                        hex,
                    )
                }
            }
        } else {
            (
                format!(" /Resources << /XObject << /F {} 0 R >> >>", number + 1),
                "",
                node.to_owned(),
            )
        };
        let object = format!(
            "{number} 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 612 792]{resources}{filter} \
             /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
            content.len()
        );
        objects.push_str(&edit(level, object));
    }
    let square = "0 0 0 rg 10 10 100 100 re f";
    let _ = write!(
        objects,
        "5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 612 792] /Length {} >>\n\
         stream\n{square}\nendstream\nendobj\n",
        square.len()
    );
    page(
        page_content,
        "<< /XObject << /F 6 0 R /G 5 0 R >> >>",
        &objects,
    )
}

/// Page one of `document` interpreted, and how long the interpretation took.
fn timed(document: &Document) -> (pdf_model::Interpretation, std::time::Duration) {
    let page = pdf_model::Pages::new(document)
        .get(0)
        .expect("the fixture has a page");
    let started = std::time::Instant::now();
    let interpretation = pdf_model::interpret(document, &page);
    (interpretation, started.elapsed())
}

/// How long a fan-out a linear reading ends is given.
///
/// A reading that decides each of the forty forms once ends in milliseconds; 2^40 readings never
/// end. The figure is what tells the two apart on a gate machine under four lanes' load, and is not
/// a measurement of either.
const LINEAR: std::time::Duration = std::time::Duration::from_secs(30);

/// A fan-out of forms that mark nothing is read in time linear in its forms, nothing is
/// reported, and what the page draws after it is drawn (review 2307, S04; `doc/questions/A1135`).
///
/// Forty levels of `/F Do /F Do` are 2^40 - 1 readings, which no depth bound sees and no memory
/// bound sees either, because a form that keeps nothing charges nothing to `MAX_LIST_BYTES`. ISO
/// 32000-2 §8.10.1 makes a `Do` save the graphics state and restore it afterwards, so a form whose
/// stream — and every form it reaches — states no operator that marks can change nothing in any
/// state it is invoked in: decided once per form, bottom-up, it is never read (ADR 4075). No
/// numeric cutoff is reached, because there is none.
#[test]
fn a_fan_out_of_forms_that_mark_nothing_is_decided_once_per_form() {
    let document = fan_out_of_forms_that_mark_nothing(40, "/F Do /G Do");
    let (interpretation, elapsed) = timed(&document);
    assert!(
        interpretation.unsupported.is_empty(),
        "nothing is refused or cut: {:?}",
        interpretation.unsupported
    );
    assert!(
        interpretation.display_list.command_count() > 0,
        "the square the form after the fan-out fills is drawn"
    );
    assert!(elapsed < LINEAR, "the fan-out ends: {elapsed:?}");
}

/// …and a fan-out of forms that mark nothing inside any count reports nothing.
///
/// The control from the other side: twelve levels are 4 095 readings, so a construction that
/// refused every form that keeps nothing, rather than not reading it, would fail here.
#[test]
fn a_fan_out_of_forms_that_mark_nothing_inside_the_bound_reports_nothing() {
    let document = fan_out_of_forms_that_mark_nothing(12, "/F Do /G Do");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.unsupported.is_empty(),
        "nothing is refused: {:?}",
        interpretation.unsupported
    );
    assert!(
        interpretation.display_list.command_count() > 0,
        "and the square is drawn"
    );
}

/// A fan-out whose last form is eight mebibytes of white space is read in time linear in its
/// forms, whatever the leaf costs to lex (review 2391, Y01).
///
/// The work of a reading is the bytes it decodes and lexes, and white space dispatches no
/// operator: a bound that charged operators charged this leaf nothing, and 2^39 readings of it are
/// four tebibytes of lexing. A form that marks nothing is decided once, by reading its bytes once,
/// so the leaf is lexed once whatever the fan-out above it asks (ADR 4075).
#[test]
fn a_fan_out_whose_leaf_is_long_and_marks_nothing_lexes_its_leaf_once() {
    use std::io::Write as _;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let spaces = vec![b' '; 1 << 20];
    for _ in 0..8 {
        encoder
            .write_all(&spaces)
            .expect("writing to a vector cannot fail");
    }
    let leaf = encoder
        .finish()
        .expect("finishing into a vector cannot fail");
    let document = fan_out_of_forms(40, "/F Do /F Do", &Leaf::Deflated(leaf), "/F Do /G Do");
    let (interpretation, elapsed) = timed(&document);
    assert!(
        interpretation.unsupported.is_empty(),
        "nothing is refused or cut: {:?}",
        interpretation.unsupported
    );
    assert!(
        interpretation.display_list.command_count() > 0,
        "the square the form after the fan-out fills is drawn"
    );
    assert!(elapsed < LINEAR, "the fan-out ends: {elapsed:?}");
}

/// A fan-out of forms that set state, build paths and clip, and paint nothing, is decided once per
/// form too.
///
/// §8.10.1's save and restore is what makes every one of these operators end with the form: `q`,
/// `Q` and `cm` (§8.4.4), `w` (Table 56), the path construction of Table 58 ended by `n`, and the
/// `W` that §8.5.4 makes clip only what is painted after it — of which there is nothing.
#[test]
fn a_fan_out_of_forms_that_only_set_state_is_decided_once_per_form() {
    let document = fan_out_of_forms(
        40,
        "q 2 0 0 2 0 0 cm /F Do Q 1 w /F Do",
        &Leaf::Plain("q 0 0 m 10 10 l h 5 5 10 10 re W n Q".to_owned()),
        "/F Do /G Do",
    );
    let (interpretation, elapsed) = timed(&document);
    assert!(
        interpretation.unsupported.is_empty(),
        "nothing is refused or cut: {:?}",
        interpretation.unsupported
    );
    assert!(
        interpretation.display_list.command_count() > 0,
        "the square the form after the fan-out fills is drawn"
    );
    assert!(elapsed < LINEAR, "the fan-out ends: {elapsed:?}");
}

/// A fan-out of forms that set a colour and paint nothing is decided once per form too.
///
/// §8.10.1's restore ends a colour with the form that set it, and a device colour is read from its
/// operands alone (§8.6.4). A form whose resources name a colour space may state one of §8.6.5.6's
/// defaults, whose object can be damaged: there the form is read, and the page says what is wrong.
#[test]
fn a_fan_out_of_forms_that_only_set_a_colour_is_decided_once_per_form() {
    let node = "1 0 0 rg /F Do 0 1 0 RG 0.5 g 0.5 G 0 0 0 1 k 0 0 0 1 K /F Do";
    let leaf = Leaf::Plain("0 0 1 rg".to_owned());
    let (interpretation, elapsed) = timed(&fan_out_of_forms(40, node, &leaf, "/F Do /G Do"));
    assert!(
        interpretation.unsupported.is_empty(),
        "nothing is refused or cut: {:?}",
        interpretation.unsupported
    );
    assert_eq!(
        interpretation.display_list.command_count(),
        1,
        "the square the form after the fan-out fills is drawn"
    );
    assert!(elapsed < LINEAR, "the fan-out ends: {elapsed:?}");
    let named = |level, object: String| {
        assert!(level < 3, "three forms");
        let space = "/Resources << /ColorSpace << /DefaultRGB [/CalRGB << >>] >>";
        object.replace("/Resources <<", space)
    };
    let of_a_default = edited_fan_out_of_forms(3, node, &leaf, "/F Do", &named);
    // The two forms that name one are read wherever they are placed, and the last, which names none, is not.
    assert_eq!(timed(&of_a_default).0.form_entries, 3);
}

/// A fan-out of forms that paint, invoked where the clip admits none of the form's `/BBox`, is not
/// entered (`doc/questions/A1135`, ADR 4076).
///
/// §8.10.1's `Do` clips the form to its `/BBox`, so nothing the form
/// paints can land outside its box, and §8.5.4 makes the clip an intersection, so nothing it paints
/// lands outside the clip either. Where the box, where the CTM puts it, and the clip's bounds do not
/// meet, the form paints nowhere, and entering it is 2^40 strokes kept for nothing.
#[test]
fn a_fan_out_that_paints_behind_a_disjoint_clip_is_not_entered() {
    let document = fan_out_of_forms(
        40,
        "/F Do /F Do",
        &Leaf::Plain("0 0 m 100 100 l S".to_owned()),
        "q 1000 1000 10 10 re W n /F Do Q /G Do",
    );
    let (interpretation, elapsed) = timed(&document);
    assert!(
        interpretation.unsupported.is_empty(),
        "nothing is refused or cut: {:?}",
        interpretation.unsupported
    );
    assert_eq!(
        interpretation.display_list.command_count(),
        1,
        "the square is drawn, and no stroke of the fan-out is kept"
    );
    assert!(elapsed < LINEAR, "the fan-out ends: {elapsed:?}");
}

/// …and a form whose box only touches the clip is entered: the boxes meet on an edge, which is
/// not disjoint, so the culling decides nothing there and the stroke is kept as it always was.
#[test]
fn a_form_whose_box_touches_the_clip_is_entered() {
    let document = fan_out_of_forms(
        1,
        "",
        &Leaf::Plain("0 0 m 100 100 l S".to_owned()),
        "q 612 0 10 10 re W n /F Do Q",
    );
    let (interpretation, _) = timed(&document);
    assert_eq!(
        interpretation.display_list.command_count(),
        1,
        "the stroke is kept: {:?}",
        interpretation.unsupported
    );
}

/// A form that shows text behind a disjoint clip is still read: its text is the page's text, which
/// a reader selects and searches, and the culling is only for a form that has nothing but marks
/// to lose (ADR 4076).
#[test]
fn a_form_that_shows_text_behind_a_disjoint_clip_is_still_read() {
    let text = "BT /T 12 Tf 10 10 Td (Hidden) Tj ET";
    let objects = format!(
        "5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 612 792] \
         /Resources << /Font << /T 6 0 R >> >> /Length {} >>\nstream\n{text}\nendstream\nendobj\n\
         6 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n",
        text.len()
    );
    let document = page(
        "q 1000 1000 10 10 re W n /F Do Q",
        "<< /XObject << /F 5 0 R >> >>",
        &objects,
    );
    let (interpretation, _) = timed(&document);
    assert!(
        interpretation.text.contains("Hidden"),
        "the form's text is read: {:?}",
        interpretation.text
    );
}

/// A fan-out of forty levels whose form at `level` is written as `edit` makes it, invoked by the
/// page before the square `/G` fills.
fn fan_out_damaged_at(level: usize, edit: &dyn Fn(String) -> String) -> Document {
    edited_fan_out_of_forms(
        40,
        "/F Do /F Do",
        &Leaf::Plain(String::new()),
        "/F Do /G Do",
        &|at, object| if at == level { edit(object) } else { object },
    )
}

/// Asserts that `document`'s fan-out ended, drew the square after it, and reported `expected`.
fn assert_decided_once(document: &Document, expected: &str) -> pdf_model::Interpretation {
    let (interpretation, elapsed) = timed(document);
    let reported = format!("{:?}", interpretation.unsupported);
    assert!(
        reported.contains(expected),
        "{expected} is reported: {reported}"
    );
    assert!(
        interpretation.display_list.command_count() > 0,
        "the square the form after the fan-out fills is drawn"
    );
    assert!(elapsed < LINEAR, "the fan-out ends: {elapsed:?}");
    interpretation
}

/// A fan-out whose bottom form's object header is damaged is read in time linear in its forms, and
/// the `Do` that finds no stream there says so (the `page` fuzz target's 60 s timeout
/// `e71b2eb1`, ADR 4103).
///
/// The form above the damage invokes an object that does not parse, which §7.3.10 reads as null:
/// Table 86's operand is then no stream, and `draw_xobject` reports it at every reading. A report
/// is a statement about the file, the same at every invocation, so the form that leaves it is
/// decided once from its bytes, read once to say it, and not read again.
#[test]
fn a_fan_out_whose_bottom_form_does_not_parse_is_decided_once_per_form() {
    let document = fan_out_damaged_at(39, &|object| object.replacen("45 0 obj", "~~~~0 obj", 1));
    assert_decided_once(&document, "/F is not a stream");
}

/// …and one whose middle form's dictionary is damaged so that the object does not parse (the
/// fuzz target's timeout `c7d59ffc`).
#[test]
fn a_fan_out_whose_middle_form_does_not_parse_is_decided_once_per_form() {
    let document = fan_out_damaged_at(30, &|object| {
        object.replacen("/BBox [0 0 612 792]", "oxB/ B[0 0 612 792]", 1)
    });
    assert_decided_once(&document, "/F is not a stream");
}

/// …and one whose middle form names, as its `/F`, a value that is not a reference to a stream
/// (the fuzz target's slow unit `bca1dd30`).
#[test]
fn a_fan_out_whose_middle_form_names_no_stream_is_decided_once_per_form() {
    let document = fan_out_damaged_at(30, &|object| object.replacen("37 0 R", "37 0 Q", 1));
    assert_decided_once(&document, "/F is not a stream");
}

/// …and one whose forms reached have a `/BBox` of three numbers, a `/Matrix` of five and a
/// `/Resources` that is a number: each is a repair the invoking `Do` logs at the content that invoked it, which is the same content at
/// every invocation, and the log holds it once.
#[test]
fn a_fan_out_whose_middle_forms_state_unusable_boxes_is_decided_once_per_form() {
    let document = edited_fan_out_of_forms(
        40,
        "/F Do /F Do",
        &Leaf::Plain(String::new()),
        "/F Do /G Do",
        &|at, object| match at {
            30 => object.replacen("[0 0 612 792]", "[0 0 612]", 1),
            34 => object.replacen("/BBox", "/Matrix [1 0 0 1 0] /BBox", 1),
            39 => object.replacen("/BBox", "/Resources 7 /BBox", 1),
            _ => object,
        },
    );
    let interpretation = assert_decided_once(&document, "");
    assert!(
        interpretation.unsupported.is_empty(),
        "a repair is logged, not refused: {:?}",
        interpretation.unsupported
    );
    let logged: Vec<String> = document
        .repairs()
        .iter()
        .map(|repair| format!("{} at {:?}", repair.class.name, repair.at))
        .collect();
    for (class, invoker) in [
        ("model/form-bbox-unusable", 35),
        ("model/form-matrix-malformed", 39),
        ("model/form-resources-not-a-dictionary", 44),
    ] {
        let at =
            format!("{class} at Content(Some(ObjectId {{ number: {invoker}, generation: 0 }}))");
        assert_eq!(
            logged.iter().filter(|line| **line == at).count(),
            1,
            "{at} is logged once: {logged:?}"
        );
    }
}

/// …and one whose middle form states a keyword Table 50 does not list, which §7.8.2 makes an
/// error outside a compatibility section — and a compatibility section is the stream's own, so the
/// form's reading reports it whatever invoked it.
#[test]
fn a_fan_out_whose_middle_form_states_an_unknown_keyword_is_decided_once_per_form() {
    let document = fan_out_damaged_at(30, &|object| {
        object.replacen("/F Do /F Do", "/F Do zz /F Do", 1)
    });
    assert_decided_once(&document, "\"zz\"");
}

/// A fan-out whose leaf shows text with no `Tf` of its own is read at every invocation, because the
/// font in force there is the invoker's, which the leaf's bytes do not decide; and every show is
/// counted: `Text`'s operations are every text-showing operation the page met with no font
/// selected (the fuzz target's slow unit `4ebcaa2b`, whose fan-out shows such text; ADR 4103, ADR
/// 4183). Ten levels are 512 readings of the leaf.
#[test]
fn a_fan_out_whose_leaf_shows_text_in_no_font_counts_every_reading() {
    let document = fan_out_of_forms(
        10,
        "/F Do /F Do",
        &Leaf::Plain("BT (A) Tj ET".to_owned()),
        "/F Do /G Do",
    );
    assert_decided_once(&document, "Text { operations: 512 }");
}

/// A form decided once and read once still says, at every invocation inside a marked-content
/// sequence, that a refusal happened inside it: `MarkedSpan::enclosed_a_refusal` is
/// the sequence's and not the form's, so the second `Do`, which is not read, raises what the
/// reading raised (ADR 0573, ADR 4103).
#[test]
fn a_form_decided_once_still_encloses_its_refusal_in_a_sequence() {
    let document = edited_fan_out_of_forms(
        3,
        "/F Do /F Do",
        &Leaf::Plain(String::new()),
        "/F Do /P <</MCID 0>> BDC /F Do EMC /G Do",
        &|at, object| {
            if at == 2 {
                object.replacen("8 0 obj", "~~~~0 obj", 1)
            } else {
                object
            }
        },
    );
    let interpretation = assert_decided_once(&document, "/F is not a stream");
    let sequence = interpretation
        .marked
        .iter()
        .find(|span| span.mcid == 0)
        .expect("the page's sequence is recorded");
    assert!(
        sequence.enclosed_a_refusal,
        "the second Do's refusal is enclosed: {sequence:?}"
    );
}

/// A form that draws itself twice is read once at each depth, and the cycle is still named.
///
/// `/Fx Do /Fx Do` inside `/Fx` is a fan-out with no bottom: ADR 0793 refuses a re-entry only at
/// `MAX_FORM_DEPTH`, so each of the sixty-three readings above the bound invokes the next twice, and
/// a reading per path is 2^63 readings that keep nothing. The form marks nothing, so what it invokes
/// does not depend on the state it is invoked in, and what a reading of it at one depth leaves — the
/// cycle `Interpreter::run` names at the bound — is what every reading at that depth under the same
/// chain leaves: read once at each depth, it ends (ADR 4167).
#[test]
fn a_form_that_draws_itself_twice_is_read_once_at_each_depth() {
    let form = "5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 612 792] \
                /Resources << /XObject << /Fx 5 0 R >> >> /Length 13 >>\n\
                stream\n/Fx Do /Fx Do\nendstream\nendobj\n\
                6 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 612 792] /Length 27 >>\n\
                stream\n0 0 0 rg 10 10 100 100 re f\nendstream\nendobj\n";
    let document = page(
        "/Fx Do /G Do",
        "<< /XObject << /Fx 5 0 R /G 6 0 R >> >>",
        form,
    );
    let (interpretation, elapsed) = timed(&document);
    let reported = format!("{:?}", interpretation.unsupported);
    assert!(
        reported.contains("NestingCycle") && reported.contains("/Fx"),
        "the cycle is named (ADR 1411): {reported}"
    );
    assert!(
        interpretation.display_list.command_count() > 0,
        "the square the form after the cycle fills is drawn"
    );
    assert!(elapsed < LINEAR, "the cycle ends: {elapsed:?}");
}

/// A fan-out whose last form omits `/Resources` invokes the page's `/F`, which is the fan-out's
/// top: a cycle through Table 93's fallback, read once at each depth.
///
/// The shape of the `page` fuzz target's timeout `2a84c760`: sixteen levels of `/F Do /F Do`, the
/// sixteenth misspelling its `/Resources`, so that its `/F` is looked up in the page's dictionary
/// (ADR 0255) and names the first. The cycle is sixteen forms long and doubles at every one of
/// them, 2^63 paths to the bound (ADR 4167).
#[test]
fn a_cycle_through_a_form_that_inherits_the_pages_resources_is_read_once_at_each_depth() {
    let document = fan_out_of_forms(
        16,
        "/F Do /F Do",
        &Leaf::Plain("/F Do /F Do".to_owned()),
        "/F Do /G Do",
    );
    let (interpretation, elapsed) = timed(&document);
    let reported = format!("{:?}", interpretation.unsupported);
    assert!(
        reported.contains("NestingCycle") && reported.contains("/F"),
        "the cycle is named: {reported}"
    );
    assert!(
        interpretation.display_list.command_count() > 0,
        "the square is drawn"
    );
    assert!(elapsed < LINEAR, "the cycle ends: {elapsed:?}");
}

/// A fan-out of forms that mark nothing and is deep enough to reach `MAX_FORM_DEPTH` is read once
/// at each depth, and the depth is reported.
///
/// Sixty-five levels: the sixty-fifth form is refused by name, as
/// `the_sixty_fourth_nested_form_draws_and_the_sixty_fifth_is_refused_by_name` holds of a chain, and
/// the fan-out above it is 2^64 paths to it. ADR 4075 left a form whose reading reaches the bound to be
/// read at every invocation, because the report depends on where it is invoked — but it depends on
/// nothing else, so one reading at each depth says it (ADR 4167).
#[test]
fn a_fan_out_of_forms_that_reaches_the_depth_bound_is_read_once_at_each_depth() {
    let document = fan_out_of_forms_that_mark_nothing(65, "/F Do /G Do");
    let (interpretation, elapsed) = timed(&document);
    let reported = format!("{:?}", interpretation.unsupported);
    assert!(
        reported.contains("MAX_FORM_DEPTH") && !reported.contains("NestingCycle"),
        "the depth is reported, as a depth: {reported}"
    );
    assert!(
        interpretation.display_list.command_count() > 0,
        "the square is drawn"
    );
    assert!(elapsed < LINEAR, "the fan-out ends: {elapsed:?}");
}

/// A form that draws itself under two names is refused at the bound under each: the refusal names
/// the label its `Do` invoked it by, so two labels for one stream are two reports (ADR 4104), and
/// a form invoked at the bound is never held once for another `Do` (ADR 4167).
#[test]
fn a_form_that_draws_itself_under_two_names_is_refused_under_each() {
    let form = "5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 612 792] \
                /Resources << /XObject << /Fa 5 0 R /Fb 5 0 R >> >> /Length 13 >>\n\
                stream\n/Fa Do /Fb Do\nendstream\nendobj\n";
    let document = page("/Fa Do", "<< /XObject << /Fa 5 0 R >> >>", form);
    let (interpretation, elapsed) = timed(&document);
    let reported = format!("{:?}", interpretation.unsupported);
    assert!(
        reported.contains("/Fa (") && reported.contains("/Fb ("),
        "the cycle is named under both labels: {reported}"
    );
    assert!(elapsed < LINEAR, "the cycle ends: {elapsed:?}");
}

/// The control for the chain a reading at the bound consults: one form read under two chains
/// that differ in whether the stream at the bound is on them says what each chain says.
///
/// `/A` and `/B` each invoke `/X`, and `/X` reaches `/A` again through sixty-two forms, so that
/// `/A` is the sixty-fifth form under both. Read under `/A`, `Interpreter::run` finds it on the chain
/// and names the cycle; read under `/B`, it is not on the chain and the depth is what is reported.
/// A reading of `/X` at depth two held once for both would drop the second report, which is why the
/// key holds the chain's forms that `/X` can reach (ADR 4167).
#[test]
fn a_form_at_one_depth_under_two_chains_says_what_each_chain_says() {
    let mut objects = String::new();
    let mut form = |number: usize, resources: &str, content: &str| {
        let _ = write!(
            objects,
            "{number} 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 612 792] \
             /Resources << /XObject << {resources} >> >> /Length {} >>\n\
             stream\n{content}\nendstream\nendobj\n",
            content.len()
        );
    };
    form(5, "/X 7 0 R", "/X Do");
    form(6, "/X 7 0 R", "/X Do");
    form(7, "/Y 8 0 R", "/Y Do");
    for number in 8..69 {
        form(number, &format!("/Y {} 0 R", number + 1), "/Y Do");
    }
    form(69, "/A 5 0 R", "/A Do");
    let document = page(
        "/A Do /B Do",
        "<< /XObject << /A 5 0 R /B 6 0 R >> >>",
        &objects,
    );
    let reported = reported(&document);
    assert!(
        reported.contains("NestingCycle") && reported.contains("MAX_FORM_DEPTH"),
        "under /A the bound is a cycle and under /B a depth: {reported}"
    );
}

/// A fan-out of forms that mark nothing, a hundred levels deep, is read once at each depth, and the
/// depth is reported.
///
/// Every form is decided once whatever its depth (ADR 4203): the scan that decides a form is not
/// bounded by `MAX_FORM_DEPTH`, which bounds a reading's stack, so the thirty-five forms below the
/// bound are decided with the rest and the fan-out above them is read once at each depth, as the
/// sixty-five-level one is (ADR 4167), rather than at each of its 2^64 paths to the bound.
#[test]
fn a_fan_out_of_forms_deeper_than_the_depth_bound_is_read_once_at_each_depth() {
    let document = fan_out_of_forms_that_mark_nothing(100, "/F Do /G Do");
    let (interpretation, elapsed) = timed(&document);
    let reported = format!("{:?}", interpretation.unsupported);
    assert!(
        reported.contains("MAX_FORM_DEPTH") && !reported.contains("NestingCycle"),
        "the depth is reported, as a depth: {reported}"
    );
    assert!(
        interpretation.display_list.command_count() > 0,
        "the square is drawn"
    );
    assert!(elapsed < LINEAR, "the fan-out ends: {elapsed:?}");
}

/// A fan-out of forms that paint behind a disjoint clip, deep enough to reach `MAX_FORM_DEPTH`, says
/// the depth, keeps no stroke, and is read once at each depth.
///
/// ISO 32000-2 §8.10.1's `Do` clips the form to its `/BBox` and §8.5.4 makes the clip an
/// intersection, so the strokes land nowhere (ADR 4076). But a reading that reaches the bound leaves
/// besides the refusal `Interpreter::run` makes there (ADR 0793), which is a report and not a mark: a
/// form whose reading reaches the bound does not leave only marks, and the culled form says its depth
/// as every reading of it would (ADR 4204).
#[test]
fn a_fan_out_that_paints_behind_a_disjoint_clip_and_reaches_the_bound_says_its_depth() {
    let document = fan_out_of_forms(
        65,
        "/F Do /F Do",
        &Leaf::Plain("0 0 m 100 100 l S".to_owned()),
        "q 1000 1000 10 10 re W n /F Do Q /G Do",
    );
    let (interpretation, elapsed) = timed(&document);
    let reported = format!("{:?}", interpretation.unsupported);
    assert!(
        reported.contains("MAX_FORM_DEPTH") && !reported.contains("NestingCycle"),
        "the depth is reported, as a depth: {reported}"
    );
    assert_eq!(
        interpretation.display_list.command_count(),
        1,
        "the square is drawn, and no stroke of the fan-out is kept"
    );
    assert!(elapsed < LINEAR, "the fan-out ends: {elapsed:?}");
}

/// …and one a hundred levels deep, whose forms below the bound are decided with the rest, is read
/// once at each depth rather than at each of its paths (ADR 4203, ADR 4204).
#[test]
fn a_fan_out_that_paints_behind_a_disjoint_clip_deeper_than_the_bound_is_read_once_at_each_depth() {
    let document = fan_out_of_forms(
        100,
        "/F Do /F Do",
        &Leaf::Plain("0 0 m 100 100 l S".to_owned()),
        "q 1000 1000 10 10 re W n /F Do Q /G Do",
    );
    let (interpretation, elapsed) = timed(&document);
    let reported = format!("{:?}", interpretation.unsupported);
    assert!(
        reported.contains("MAX_FORM_DEPTH") && !reported.contains("NestingCycle"),
        "the depth is reported, as a depth: {reported}"
    );
    assert_eq!(
        interpretation.display_list.command_count(),
        1,
        "the square is drawn, and no stroke of the fan-out is kept"
    );
    assert!(elapsed < LINEAR, "the fan-out ends: {elapsed:?}");
}

/// A fan-out whose middle form shows an array of strings and adjustments under a font name its
/// resources do not define is read in time linear in its forms, and every show is counted.
///
/// Table 107 gives `TJ` one operand, an array whose elements are strings and numbers; under a `Tf`
/// that sets no font (Table 103), each show draws nothing in any state (ADR 4183), and the
/// level-thirty form is invoked 2^30 times. `Unsupported::Text` counts each string a show could not
/// draw (`text::show`), three in the first array and none in the empty one, which is the same
/// operand with no elements: 3 × 2^30.
#[test]
fn a_fan_out_whose_middle_form_shows_an_array_under_no_font_is_decided_once_per_form() {
    let document = fan_out_damaged_at(30, &|object| {
        object.replacen(
            "/F Do /F Do",
            "/F Do BT /T3 24 Tf 10 10 Td [(AA) -120 (BB) 3.5 <4142>] TJ [] TJ ET /F Do",
            1,
        )
    });
    let interpretation = assert_decided_once(&document, "T3");
    assert!(
        interpretation
            .unsupported
            .contains(&pdf_model::Unsupported::Text {
                operations: 3 << 30
            }),
        "every one of the 3 × 2^30 strings is counted: {:?}",
        interpretation.unsupported
    );
}

/// A fan-out whose middle form shows text under a font name its resources do not define is read in
/// time linear in its forms, and every show its paths make is counted (the `page` fuzz target's slow
/// unit `a6689d88`, ADR 4183).
///
/// ISO 32000-2 §9.3.1's Table 103 has a show draw with the font `Tf` set, and `/T3` names nothing
/// here: no `/Font` entry and none of §9.6.2.2's fourteen. So the show draws nothing in any state the
/// form is invoked in, and its report — the name that reaches no font, and the count of shows that
/// drew nothing — is the same at every invocation but for the count. §8.10.1 runs the form at every
/// `Do`, and the level-thirty form is invoked 2^30 times, so 2^30 shows are what the page states.
#[test]
fn a_fan_out_whose_middle_form_shows_text_under_no_font_is_decided_once_per_form() {
    let document = fan_out_damaged_at(30, &|object| {
        object.replacen(
            "/F Do /F Do",
            "/F Do BT /T3 24 Tf 10 10 Td (AAAA) Tj ET /F Do",
            1,
        )
    });
    let interpretation = assert_decided_once(&document, "T3");
    assert!(
        interpretation
            .unsupported
            .contains(&pdf_model::Unsupported::Text {
                operations: 1 << 30
            }),
        "every one of the 2^30 shows is counted: {:?}",
        interpretation.unsupported
    );
}

/// …and the fuzz unit's own shape: a form that invokes the next once, after which another file's
/// header and objects run on as keywords Table 50 does not list, and then the text object. The
/// dictionary among them states a reference, which §7.8.2 does not admit in a content stream: the
/// repair lexing it needed is logged at the form's own site, once.
#[test]
fn a_fan_out_whose_middle_form_runs_on_into_a_fontless_text_object_is_decided_once_per_form() {
    let document = fan_out_damaged_at(28, &|object| {
        object.replacen(
            "/F Do /F Do",
            "/F Do%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             BT /T3 24 Tf (AAAA) Tj ET",
            1,
        )
    });
    let interpretation = assert_decided_once(&document, "\"obj\"");
    assert!(
        interpretation
            .unsupported
            .contains(&pdf_model::Unsupported::Text {
                operations: 1 << 28
            }),
        "every one of the 2^28 shows is counted: {:?}",
        interpretation.unsupported
    );
    let at =
        "model/inline-object-malformed at Content(Some(ObjectId { number: 34, generation: 0 }))";
    let logged: Vec<String> = document
        .repairs()
        .iter()
        .map(|repair| format!("{} at {:?}", repair.class.name, repair.at))
        .collect();
    assert_eq!(
        logged.iter().filter(|line| **line == at).count(),
        1,
        "{at} is logged once: {logged:?}"
    );
}

/// The controls: a form whose text draws is read at every invocation, and so is one that shows
/// under a font it did not set itself — the font in force at a `Do` is the invoker's (§8.10.1's
/// step a) saves the state, it does not reset it), so the scan cannot know it draws nothing.
///
/// Each fan-out is four levels deep and states the text at level two, which is invoked four times,
/// and the marks it draws are four times those of the same text stated at level zero, invoked once.
#[test]
fn a_form_whose_text_may_draw_is_read_at_every_invocation() {
    let drawn = |level: usize, page_content: &str, form_text: &str| {
        let form_text = form_text.to_owned();
        let document = edited_fan_out_of_forms(
            4,
            "/F Do /F Do",
            &Leaf::Plain(String::new()),
            page_content,
            &|at, object| {
                if at == level {
                    object.replacen("/F Do /F Do", &format!("/F Do {form_text} /F Do"), 1)
                } else {
                    object
                }
            },
        );
        let (interpretation, _) = timed(&document);
        interpretation.display_list.command_count()
    };
    for (page_content, form_text) in [
        // §9.6.2.2's fourteen are fonts whether or not the resources name them.
        ("/F Do", "BT /Helvetica 12 Tf (x) Tj ET"),
        // The page's font, in force at the `Do`.
        ("BT /Helvetica 12 Tf ET /F Do", "BT (x) Tj ET"),
        // A font that draws nothing, set inside a save and gone at its restore.
        (
            "BT /Helvetica 12 Tf ET /F Do",
            "q BT /T3 12 Tf (y) Tj ET Q BT (x) Tj ET",
        ),
    ] {
        let once = drawn(0, page_content, form_text);
        assert!(once > 0, "{form_text} draws under {page_content}");
        assert_eq!(
            drawn(2, page_content, form_text),
            4 * once,
            "{form_text} draws at each of four invocations under {page_content}"
        );
    }
}

/// A form drawn a second time inside itself is not a cycle when what it invokes changes, and it
/// draws whole.
///
/// ADR 0793's reason for not refusing a re-entry by name: the form fills with the *current*
/// colour, the page's is a tiling pattern whose cell draws the same form in black, and the
/// second time it runs the colour is black and the chain ends. The form is on the chain twice
/// and nothing is refused, which is why the interpreter only *names* a re-entry, and only once
/// the depth bound has been reached (ADR 1411).
#[test]
fn a_form_that_reenters_itself_under_another_colour_draws_whole() {
    let objects = "5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 612 792] \
                   /Length 14 >>\nstream\n0 0 10 10 re f\nendstream\nendobj\n\
                   6 0 obj\n<< /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 612 792] \
                   /XStep 612 /YStep 792 /Resources << /XObject << /F 5 0 R >> >> \
                   /Length 14 >>\nstream\n0 0 0 rg /F Do\nendstream\nendobj\n";
    let document = page(
        "/Pattern cs /P scn /F Do",
        "<< /XObject << /F 5 0 R >> /Pattern << /P 6 0 R >> >>",
        objects,
    );
    let reported = reported(&document);
    assert!(
        !reported.contains("MAX_FORM_DEPTH") && !reported.contains("NestingCycle"),
        "a finite re-entry is not refused: {reported}"
    );
    assert!(commands(&document) > 0, "and the black square is drawn");
}

/// Tiling cells that each mark the page and fill with the next stay inside the list's budget.
///
/// Every cell paints a square and then fills the whole cell with the next pattern, so the span
/// takes the neighbouring cells and every level is nine copies of the one below it. With the copy
/// charged after it was made, the innermost tiling stopped at its budget and every enclosing one
/// copied that list nine times over — 25 GB and a minute for a document of a few kilobytes (ADR
/// 0793). The budgets are asked before the copy, so the list is at most a budget plus one cell.
/// Each tiling of the chain has a budget of its own, `MAX_TILE_COPIES`, which the ninefold growth
/// reaches long before the page's `MAX_LIST_BYTES` — so which of the two names the refusal is the
/// tighter one at each level, and the assertion admits either; what it holds is that the list is
/// bounded by the page's. The cells are twenty and not one that fills with itself, which is cut
/// where it closes (ADR 10506) and reaches no budget.
#[test]
fn marking_tiling_cells_nested_deep_stay_inside_the_list_budget() {
    let mut objects = String::new();
    for level in 0..20 {
        let (next, cell) = if level == 19 {
            (24, "0 0 0 rg 0 0 10 10 re f")
        } else {
            (
                level + 6,
                "0 0 0 rg 0 0 10 10 re f /Pattern cs /P scn 0 0 612 792 re f",
            )
        };
        let _ = write!(
            objects,
            "{} 0 obj\n<< /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 612 792] \
             /XStep 612 /YStep 792 /Resources << /Pattern << /P {next} 0 R >> >> \
             /Length {} >>\nstream\n{cell}\nendstream\nendobj\n",
            level + 5,
            cell.len()
        );
    }
    let document = page(
        "/Pattern cs /P scn 0 0 612 792 re f",
        "<< /Pattern << /P 5 0 R >> >>",
        &objects,
    );
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::interpret(&document, &page);
    let reported = format!("{:?}", interpretation.unsupported);
    assert!(
        reported.contains("ListBytes") || reported.contains("MAX_TILE_COPIES"),
        "the copies reach a budget by name: {reported}"
    );
    assert!(
        !reported.contains("NestingCycle"),
        "no cell of the twenty is inside itself: {reported}"
    );
    assert!(
        interpretation.list_bytes <= pdf_model::MAX_LIST_BYTES + pdf_model::MAX_LIST_BYTES / 16,
        "the list is bounded by the page's budget plus one cell, not by nine times it: {}",
        interpretation.list_bytes
    );
}

/// Glyph `a` of a Type 3 font shows glyph `c` of a second one, whose description fills with a
/// tiling pattern whose cell shows the first font again — `ContentStreamCycleType3insideType3.pdf`'s
/// shape, generated rather than copied, with `cycle` deciding whether the cell names the first font
/// (the cycle) or nothing (the control).
fn type3_inside_type3_inside_a_tiling(cycle: bool) -> Document {
    let cell = if cycle {
        "BT /A 4 Tf 10 0 0 10 1 1 Tm 1 0 1 rg (ba) Tj ET"
    } else {
        "1 0 1 rg 1 1 8 8 re f"
    };
    let objects = format!(
        "5 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 750 750] \
         /FontMatrix [0.01 0 0 0.01 0 0] /CharProcs << /rect 6 0 R /triangle 7 0 R >> \
         /Encoding << /Type /Encoding /Differences [97 /rect /triangle] >> \
         /FirstChar 97 /LastChar 98 /Widths [1000 1000] \
         /Resources << /Font << /B 8 0 R >> >> >>\nendobj\n\
         6 0 obj\n<< /Length 64 >>\nstream\n\
         1000 0 d0 20 w 1 0 0 RG 0 0 750 750 re s BT /B 50 Tf (ccc) Tj ET\nendstream\nendobj\n\
         7 0 obj\n<< /Length 49 >>\nstream\n\
         1000 0 d0 20 w 0 1 0 RG 0 0 m 375 750 l 750 0 l s\nendstream\nendobj\n\
         8 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 750 750] \
         /FontMatrix [0.004 0 0 0.004 0 0] /CharProcs << /inside 9 0 R >> \
         /Encoding << /Type /Encoding /Differences [99 /inside] >> \
         /FirstChar 99 /LastChar 99 /Widths [900] \
         /Resources << /Pattern << /P 10 0 R >> >> >>\nendobj\n\
         9 0 obj\n<< /Length 60 >>\nstream\n\
         900 0 d0 10 w 0 0 1 RG /Pattern cs /P scn 15 15 720 720 re B\nendstream\nendobj\n\
         10 0 obj\n<< /Type /Pattern /PatternType 1 /PaintType 1 /TilingType 2 \
         /Matrix [0.9 0 0 0.9 0 0] /XStep 55 /YStep 32 /BBox [0 0 60 60] \
         /Resources << /Font << /A 5 0 R >> >> /Length {} >>\nstream\n{cell}\nendstream\nendobj\n",
        cell.len()
    );
    page(
        "BT 1 0 0 1 100 500 Tm 2 Tr /A 20 Tf 20 20 Td (ab) Tj ET",
        "<< /Font << /A 5 0 R >> >>",
        &objects,
    )
}

/// A cycle through two Type 3 fonts and a tiling cell is refused where its first glyph is re-entered,
/// and the page goes on to draw its second glyph.
///
/// §9.6.4, as Errata Collection 3 amends it, makes a glyph description that "refers to itself
/// directly or indirectly" implementation-dependent, so glyph `rect` met again inside the cell is
/// refused there by name (ADR 1792). Before that the chain ran to the bytes bound — 3.93 million
/// commands, 537 MB of list — and the bound dropped everything after it, which on
/// `ContentStreamCycleType3insideType3.pdf` was the page's own green triangle. The triangle is the
/// assertion's last command: §9.6.4 step c) runs `triangle` after `rect` returns, and it strokes.
#[test]
fn a_type3_cycle_through_a_tiling_cell_is_refused_at_its_reentry() {
    let document = type3_inside_type3_inside_a_tiling(true);
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.unsupported.iter().any(|item| matches!(
            item,
            pdf_model::Unsupported::NestingCycle { stream } if stream.contains("/rect")
        )),
        "the re-entered glyph is named: {:?}",
        interpretation.unsupported
    );
    assert!(
        !interpretation.unsupported.iter().any(|item| matches!(
            item,
            pdf_model::Unsupported::ListBytes { .. } | pdf_model::Unsupported::LimitReached { .. }
        )),
        "no bound is reached once the re-entry is refused: {:?}",
        interpretation.unsupported
    );
    assert!(interpretation.list_bytes < pdf_model::MAX_LIST_BYTES / 64);
    let last = interpretation.display_list.commands().last();
    assert!(
        last.is_some_and(|command| matches!(command, pdf_render::Command::Stroke { .. })),
        "the page's second glyph, the stroked triangle, is drawn last: {last:?}"
    );
}

/// Forms that each fill with a tiling pattern whose cell draws the next form, shown as text that
/// fills and strokes, are refused by the bytes their list holds, inside that bound, and the refusal
/// says so with both numbers.
///
/// The fuzz target's 3.16 GiB was a chain of this kind: four million operators admitted, 3.93
/// million commands and 2.05 million clips built, 1.15 GiB of list for one interpretation, and the
/// target keeps two alive to compare them. A count of operators cannot see a clip, and a tiling
/// copy carries one per site — so the bound that stops it is in bytes (ADR 1507), and no count
/// stops it (ADR 1809). Ten distinct forms and ten patterns, because one form drawing itself
/// through its own pattern is cut where it closes (ADR 10506); Helvetica's outlines are what give
/// each copy its clips. Asserted as the bound states it: the charge passes `MAX_LIST_BYTES` by no
/// more than a sixteenth, which is one tiling copy at most, and the run stops there.
#[test]
fn forms_and_tiling_cells_nested_deep_are_refused_by_their_list_bytes() {
    let form = "2 Tr /Pattern cs /P scn BT /H 50 Tf (ccc) Tj ET";
    let cell = "1 0 0 1 1 1 cm /F Do";
    let mut objects =
        "7 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_owned();
    for pair in 0..10 {
        // The last cell draws the font object, which is no form, so the chain ends.
        let next = if pair == 9 { 7 } else { 10 + pair * 2 };
        let first = if pair == 0 { 5 } else { 8 + pair * 2 };
        let _ = write!(
            objects,
            "{first} 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 612 792] \
             /Resources << /Pattern << /P {pattern} 0 R >> /Font << /H 7 0 R >> >> \
             /Length {} >>\nstream\n{form}\nendstream\nendobj\n\
             {pattern} 0 obj\n<< /PatternType 1 /PaintType 1 /TilingType 2 \
             /Matrix [0.9 0 0 0.9 0 0] /BBox [0 0 60 60] /XStep 55 /YStep 32 \
             /Resources << /XObject << /F {next} 0 R >> >> /Length {} >>\nstream\n\
             {cell}\nendstream\nendobj\n",
            form.len(),
            cell.len(),
            pattern = 9 + pair * 2,
        );
    }
    let document = page("/F Do", "<< /XObject << /F 5 0 R >> >>", &objects);
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::interpret(&document, &page);
    let refused = interpretation
        .unsupported
        .iter()
        .find_map(|item| match item {
            pdf_model::Unsupported::ListBytes { charged, bound } => Some((*charged, *bound)),
            _ => None,
        });
    let Some((charged, bound)) = refused else {
        panic!(
            "the chain must be refused by MAX_LIST_BYTES: {:?}",
            interpretation.unsupported
        );
    };
    assert_eq!(bound, pdf_model::MAX_LIST_BYTES);
    assert!(
        charged > bound,
        "the refusal names a charge past the bound: {charged}"
    );
    assert!(
        interpretation.list_bytes <= bound + bound / 16,
        "the list stops within one copy of the bound: {}",
        interpretation.list_bytes
    );
    assert!(
        interpretation.display_list.command_count() > 0,
        "the prefix before the bound is drawn"
    );
}

/// A Type 3 font whose glyph `g` shows `codes` in the font it inherits, then a page that shows one
/// `g` and fills a square after it.
///
/// The shape of the `page` fuzz target's slow unit, generated rather than copied (that unit is two
/// crawled documents spliced together, ADR 1792): a glyph description that states no `Tf` shows
/// its string in the font §9.6.4 lets it inherit — "[a]side from the CTM, the graphics state shall
/// be inherited" — which is the font being drawn, so every code that names `g` is `g` again, and a
/// description showing four of them is a tree of 4ⁿ runs at depth n. `other` names a second glyph
/// whose description draws a square and shows nothing, for the control.
fn a_glyph_showing_its_own_font(codes: &str) -> Document {
    let description = format!("1000 0 d0 BT ({codes}) Tj ET");
    let objects = format!(
        "5 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
         /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /g 6 0 R /other 7 0 R >> \
         /Encoding << /Type /Encoding /Differences [97 /g /other] >> \
         /FirstChar 97 /LastChar 98 /Widths [1000 1000] /Resources << >> >>\nendobj\n\
         6 0 obj\n<< /Length {} >>\nstream\n{description}\nendstream\nendobj\n\
         7 0 obj\n<< /Length 30 >>\nstream\n1000 0 d0 0 0 1000 1000 re f\nendstream\nendobj\n",
        description.len()
    );
    page(
        "BT /T 10 Tf 10 10 Td (a) Tj ET 0 1 0 rg 300 300 50 50 re f",
        "<< /Font << /T 5 0 R >> >>",
        &objects,
    )
}

/// A glyph whose description shows itself four times over is refused at its first re-entry, and
/// the page after the text is drawn.
///
/// Refused at `MAX_FORM_DEPTH` instead, the four-way tree would run 4⁶⁴ descriptions that keep
/// nothing, and with no count of operators to stop it (ADR 1809) the square after the text would
/// wait for the person's stop. That is what this asserts, and why it does not time anything — a
/// budget's report and the missing square are the defect, and both are counts.
#[test]
fn a_glyph_showing_itself_in_its_inherited_font_is_refused_at_its_reentry() {
    let document = a_glyph_showing_its_own_font("aaaa");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::interpret(&document, &page);
    let reported = format!("{:?}", interpretation.unsupported);
    assert!(
        reported.contains("NestingCycle") && reported.contains("/g"),
        "the re-entered glyph is named: {reported}"
    );
    assert!(
        !reported.contains("ListBytes") && !reported.contains("MAX_FORM_DEPTH"),
        "no budget is spent on a description refused at its re-entry: {reported}"
    );
    let last = interpretation.display_list.commands().last();
    assert!(
        last.is_some_and(|command| matches!(command, pdf_render::Command::Fill { .. })),
        "the square after the text is the page's last command: {last:?}"
    );
}

/// A glyph showing a *different* glyph of its own font draws both and reports nothing: the font
/// is running twice, and no description is.
///
/// The control for the test above. §9.6.4's permission is about a description that "refers to
/// itself", and a composite built out of its font's own glyphs — an accent over a base letter is
/// the ordinary one — refers to a neighbour.
#[test]
fn a_glyph_showing_another_glyph_of_its_own_font_draws_whole() {
    let document = a_glyph_showing_its_own_font("bb");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.unsupported.is_empty(),
        "{:?}",
        interpretation.unsupported
    );
    let fills = interpretation
        .display_list
        .commands()
        .iter()
        .filter(|command| matches!(command, pdf_render::Command::Fill { .. }))
        .count();
    assert_eq!(fills, 3, "two squares of `other` and the page's own");
}

/// The same fonts and pattern with a cell that names no font draw whole and report nothing about
/// the list's bytes: the bound refuses the cycle, not the construction.
#[test]
fn a_type3_inside_a_type3_inside_a_tiling_without_the_cycle_draws_whole() {
    let document = type3_inside_type3_inside_a_tiling(false);
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        !interpretation
            .unsupported
            .iter()
            .any(|item| matches!(item, pdf_model::Unsupported::ListBytes { .. })),
        "{:?}",
        interpretation.unsupported
    );
    assert!(interpretation.list_bytes < pdf_model::MAX_LIST_BYTES / 64);
    assert!(interpretation.display_list.command_count() > 0);
}

/// An image whose `/DecodeParms` states a predictor row wider than every byte of its data.
///
/// §7.4.4.4's `/Columns` is the file's to state, and `pdf_syntax::filter::apply_predictor` sized
/// two row buffers to it before reading a byte — so three bytes of samples declaring
/// `/Columns 1099511627776` asked the allocator for two terabytes, which is the class of
/// allocation `doc/todo/10` names: a size computed from a stated dimension before any byte is
/// read. The buffers are sized to the data now; the two samples draw, and nothing is reported,
/// because nothing about the *picture* is wrong. Run against the defect this aborts the process
/// rather than failing, which is what an allocation of that size does (ADR 0795).
#[test]
fn an_image_stating_a_predictor_row_wider_than_its_data_still_draws() {
    // zlib of `00 10 20`: one PNG `None` row of two 8-bit grey samples.
    let image = "5 0 obj\n<< /Type /XObject /Subtype /Image /Width 2 /Height 1 \
                 /ColorSpace /DeviceGray /BitsPerComponent 8 \
                 /Filter [/ASCIIHexDecode /FlateDecode] \
                 /DecodeParms [null << /Predictor 12 /Colors 1 /BitsPerComponent 8 \
                 /Columns 1099511627776 >>] /Length 23 >>\nstream\n\
                 789c631050000000430031>\nendstream\nendobj\n";
    let document = page(
        "q 200 0 0 100 50 50 cm /Im1 Do Q",
        "<< /XObject << /Im1 5 0 R >> >>",
        image,
    );
    let reported = reported(&document);
    assert_eq!(
        reported, "[]",
        "a picture with nothing wrong reports nothing: {reported}"
    );
    assert!(commands(&document) >= 1, "the image draws");
}

/// A composite font whose embedded `CMap` states `ranges` `cidrange` entries of two-byte codes.
///
/// No `/FontFile`, so the descendant is substituted — which is beside the point here: what the
/// fixture is about is the `CMap`, and `CodeMapping::Substituted` carries one exactly as
/// `CodeMapping::Composite` does. The ranges are one code each and consecutive, so `ranges` of
/// them fit inside a two-byte codespace for any count this fixture uses.
///
/// **The code it shows is the one the chosen face is guaranteed to draw.** A substitute for an
/// `Adobe-Japan1` font is picked by whether it covers あ (`substituted::script_sample`), and
/// `Adobe-Japan1-UCS2` opens its hiragana range at `<034a> <039c> <3041>` — so CID 843 is that
/// character, and `<034a>`, which these ranges send to CID 843, draws on every face that could
/// have been chosen at all. A code reaching some *other* character made the control's "it has to
/// draw" a second question about the machine: `DroidSansFallback` covers あ and has no Latin at
/// all, so the fixture's old `<0001>` — CID 2, which the collection makes `!` — drew nothing on a
/// machine carrying that face, and CI failed on a runner whose toolkit packages had pulled that
/// font in (ADR 1154).
fn composite_font_stating_ranges(ranges: usize) -> Document {
    let mut cmap = String::from(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
         /CMapName /Test def /CMapType 1 def /WMode 0 def\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 6 >> def\n\
         1 begincodespacerange\n<0000> <ffff>\nendcodespacerange\n",
    );
    for start in (0..ranges).step_by(100) {
        let count = 100.min(ranges - start);
        let _ = writeln!(cmap, "{count} begincidrange");
        for index in start..start + count {
            let _ = writeln!(cmap, "<{index:04x}> <{index:04x}> {}", index + 1);
        }
        cmap.push_str("endcidrange\n");
    }
    cmap.push_str("endcmap CMapName currentdict /CMap defineresource pop end end\n");
    let extra = format!(
        "5 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /Test /Encoding 6 0 R \
         /DescendantFonts [7 0 R] >>\nendobj\n\
         6 0 obj\n<< /Type /CMap /CMapName /Test /WMode 0 \
         /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 6 >> \
         /Length {} >>\nstream\n{cmap}endstream\nendobj\n\
         7 0 obj\n<< /Type /Font /Subtype /CIDFontType0 /BaseFont /Test \
         /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 6 >> \
         /FontDescriptor 8 0 R /DW 1000 >>\nendobj\n\
         8 0 obj\n<< /Type /FontDescriptor /FontName /Test /Flags 4 /ItalicAngle 0 \
         /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 \
         /FontBBox [0 -200 1000 800] >>\nendobj\n",
        cmap.len()
    );
    page(
        "BT /F1 24 Tf 50 700 Td <034a> Tj ET",
        "<< /Font << /F1 5 0 R >> >>",
        &extra,
    )
}

/// A substituted composite font whose `/ToUnicode` states `spans` `bfrange` entries.
///
/// No `/FontFile`, which is the point rather than an incidental: §9.7.4.2 says that with the
/// program absent "CIDs shall not participate in glyph selection", so the substitute's glyph is
/// reached through the character this map gives the code. The embedded `CMap` states two
/// `cidrange` entries and nothing else, so the only bound this fixture can reach is
/// `tounicode.rs`'s.
///
/// Its `/CIDSystemInfo` names no registered collection, so the face is chosen by *family* rather
/// than by coverage and comes from `substitute::PREFERENCES` — Latin text families throughout,
/// which is why showing `<0001>`, `B` under this `/ToUnicode`, is safe here and is not in the
/// sibling above (ADR 1154).
fn composite_font_with_to_unicode(spans: usize) -> Document {
    let cmap = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
         /CMapName /Test def /CMapType 1 def /WMode 0 def\n\
         /CIDSystemInfo << /Registry (Test) /Ordering (Test) /Supplement 0 >> def\n\
         1 begincodespacerange\n<0000> <ffff>\nendcodespacerange\n\
         2 begincidrange\n<0000> <0000> 1\n<0001> <0001> 2\nendcidrange\n\
         endcmap CMapName currentdict /CMap defineresource pop end end\n"
        .to_owned();
    let mut unicode = String::new();
    for start in (0..spans).step_by(100) {
        let count = 100.min(spans - start);
        let _ = writeln!(unicode, "{count} beginbfrange");
        for index in start..start + count {
            let _ = writeln!(
                unicode,
                "<{index:04x}> <{index:04x}> <{:04x}>",
                0x41 + index
            );
        }
        unicode.push_str("endbfrange\n");
    }
    let extra = format!(
        "5 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /Test /Encoding 6 0 R \
         /DescendantFonts [7 0 R] /ToUnicode 9 0 R >>\nendobj\n\
         6 0 obj\n<< /Type /CMap /CMapName /Test /WMode 0 \
         /CIDSystemInfo << /Registry (Test) /Ordering (Test) /Supplement 0 >> \
         /Length {} >>\nstream\n{cmap}endstream\nendobj\n\
         7 0 obj\n<< /Type /Font /Subtype /CIDFontType0 /BaseFont /Test \
         /CIDSystemInfo << /Registry (Test) /Ordering (Test) /Supplement 0 >> \
         /FontDescriptor 8 0 R /DW 1000 >>\nendobj\n\
         8 0 obj\n<< /Type /FontDescriptor /FontName /Test /Flags 4 /ItalicAngle 0 \
         /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 \
         /FontBBox [0 -200 1000 800] >>\nendobj\n\
         9 0 obj\n<< /Length {} >>\nstream\n{unicode}endstream\nendobj\n",
        cmap.len(),
        unicode.len()
    );
    page(
        "BT /F1 24 Tf 50 700 Td <0001> Tj ET",
        "<< /Font << /F1 5 0 R >> >>",
        &extra,
    )
}

/// A `/ToUnicode` stating one `bfrange` more than the bound holds says which bound dropped it.
///
/// The sibling of [`a_cmap_past_the_range_bound_is_reported_by_name`], over `pdf-font`'s second
/// `CMap` parser — the one §9.10.3 governs. It had the same silence and nothing walked it until
/// ADR 0971. What a dropped entry costs here is both halves of §9.10.2: the code has no
/// character, and — because this font's program is absent — §9.7.4.2 leaves the character as the
/// only route to a glyph, so the page draws nothing where the producer put a mark.
///
/// `16_384` is `MAX_RANGES` and is stated here rather than imported, for the reason its sibling
/// states: `pdf-font` keeps the constant private and a fixture that read it would agree with a
/// wrong one.
#[test]
fn a_to_unicode_past_the_range_bound_is_reported_by_name() {
    let document = composite_font_with_to_unicode(16_385);
    if !machine_offers_a_face_for(&document) {
        println!("{NO_FACE}");
        return;
    }
    let reported = reported(&document);
    assert!(
        reported.contains("max_tounicode_ranges"),
        "the /ToUnicode lost its last range and the page owes that sentence: {reported}"
    );
    assert!(
        commands(&document) >= 1,
        "the fixture has to draw, or it is a font that failed to load wearing a bound's name"
    );
}

/// A `/ToUnicode` stating exactly as many `bfrange` entries as the bound holds reports nothing.
///
/// Trap 11, and the same control its sibling carries: a report that fired on every large
/// `/ToUnicode` would say nothing at all.
#[test]
fn a_to_unicode_exactly_on_the_range_bound_reports_nothing_about_it() {
    let document = composite_font_with_to_unicode(16_384);
    if !machine_offers_a_face_for(&document) {
        println!("{NO_FACE}");
        return;
    }
    let reported = reported(&document);
    assert!(
        !reported.contains("max_tounicode_"),
        "nothing was dropped, so no bound is owed a sentence: {reported}"
    );
    assert!(
        commands(&document) >= 1,
        "the control has to draw, or it reports nothing by loading nothing"
    );
}

/// A `CMap` stating one `cidrange` more than the bound holds says which bound dropped it.
///
/// ISO 32000-2 §9.7.6.2: "The code extracted from the string shall be looked up in the character
/// code mappings for codes of that length." A mapping one of `pdf-font`'s bounds discarded is not
/// there to be looked up, so §9.7.6.3 substitutes CID 0 and the page draws `.notdef` where the
/// producer put a glyph — and until ADR 0963 nothing said so. The bound itself is licensed by
/// Annex C.1, quoted at the head of this file; what was not licensed was its silence.
///
/// The control below is the other half, and it is the half that matters: a report that fires on
/// every embedded `CMap` would say nothing at all. `32_768` is `MAX_RANGES` and is stated here
/// rather than imported, because `pdf-font` keeps it private and a fixture that read the
/// constant would agree with a wrong one.
#[test]
fn a_cmap_past_the_range_bound_is_reported_by_name() {
    let document = composite_font_stating_ranges(32_769);
    if !machine_offers_a_face_for(&document) {
        println!("{NO_FACE}");
        return;
    }
    let reported = reported(&document);
    assert!(
        reported.contains("max_cmap_ranges"),
        "the CMap lost its last range and the page owes that sentence: {reported}"
    );
    assert!(
        commands(&document) >= 1,
        "the fixture has to draw, or it is a font that failed to load wearing a bound's name"
    );
}

/// A `CMap` stating exactly as many `cidrange` entries as the bound holds reports nothing.
///
/// The bound is tested with the next entry already read rather than on reaching a count, so a
/// file whose last range lands exactly on it lost nothing — `doc/traps/instruments-and-reports.md`
/// trap 11, and the same property ADR 0961 gave the mesh bound.
#[test]
fn a_cmap_exactly_on_the_range_bound_reports_nothing_about_it() {
    let document = composite_font_stating_ranges(32_768);
    if !machine_offers_a_face_for(&document) {
        println!("{NO_FACE}");
        return;
    }
    let reported = reported(&document);
    assert!(
        !reported.contains("max_cmap_"),
        "nothing was dropped, so no bound is owed a sentence: {reported}"
    );
    assert!(
        commands(&document) >= 1,
        "the control has to draw, or it reports nothing by loading nothing"
    );
}

/// One text-showing line with no font in force, in every string shape §7.3.4 makes hard to end,
/// followed by a fill that only a correctly ended string leaves to be read as one.
const FONTLESS_LINE: &str = "BT (a(b)c) Tj [(\\)) -250 <41 42\n43> 120 (\\\\)] TJ \
                             (not % a comment) ' 1 2 <> \" ET 0 0 1 1 re f\n";

/// The `page` fuzz target's slow units, generated: text shown with no font, the same malformed
/// keywords again and again, and nothing drawn for it.
///
/// The two units are Type 3 glyph descriptions that invoked themselves until an operator budget
/// stopped them, before ADR 1792 refused the re-entry, and show text with no font in force: 553 483 and 16 716 558 such shows, and 3 794 874 reports
/// of a few hundred distinct items in the first. ISO 32000-2 §9.3.1's Table 103 makes such a show
/// the file's defect — "they shall be specified explicitly by using Tf before any text is shown"
/// — so it is counted, once per page, and draws nothing; what this holds is that it costs only that (ADR 1521): no string a fontless show
/// would discard is read, and a report the page already holds is not built again. A stream past
/// the reader's window, so that the strings are stepped over in the window, across its refills,
/// and in a form whose stream is held whole.
///
/// **The cost is held here by what it is made of rather than by a clock**, because a wall-clock
/// bound in a test is a bound on the machine's load: the report and the marks would move if a
/// string were ended anywhere but where the lexer ends it, and the instruction counts the change
/// was measured by are in ADR 1521.
fn fontless_text(lines: usize, unknown: usize) -> Document {
    let form = FONTLESS_LINE.repeat(8);
    let mut content = FONTLESS_LINE.repeat(lines);
    content.push_str(&"0 0 m bogus ".repeat(unknown));
    content.push_str("/X Do\n");
    page(
        &content,
        "<< /XObject << /X 5 0 R >> >>",
        &format!(
            "5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length {} >>\n\
             stream\n{form}\nendstream\nendobj\n",
            form.len()
        ),
    )
}

/// Every fontless show is counted, nothing else is reported but the one repeated keyword, and
/// every fill after a string is drawn — so each string ended exactly where the lexer ends it.
#[test]
fn text_shown_with_no_font_is_counted_once_a_page_and_reads_none_of_its_strings() {
    const LINES: usize = 2_000;
    const UNKNOWN: usize = 10_000;
    let document = fontless_text(LINES, UNKNOWN);
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::interpret(&document, &page);
    // Per line: `Tj`, the `TJ`'s three strings, `'` and `"` — six shows.
    let shows = (LINES + 8) * 6;
    assert_eq!(
        interpretation.unsupported,
        vec![
            pdf_model::Unsupported::Text { operations: shows },
            pdf_model::Unsupported::Operator {
                operator: "bogus".to_owned()
            },
        ],
        "one count for every show and one report for {UNKNOWN} unknown keywords"
    );
    assert_eq!(
        interpretation.display_list.command_count(),
        LINES + 8,
        "every fill after a string is drawn"
    );
}

/// Review 2491's Q08: 4096 `/Span /P0 BDC` and no `EMC`, `/P0` a property list whose
/// `/ActualText` is a mebibyte.
///
/// Each section copies the list's §14.9.4 replacement text when it opens and holds it until its
/// `EMC`, so 4096 open sections held four gibibytes from a stream of 57 kilobytes. Marked content
/// nests to a bound named as `q`'s is, past which a section is opened with nothing read from its
/// property list, and the page says so. Run in a child of its own under a gibibyte, counted
/// (review 2498's harness C8): on a tree without the bound the child's allocation is refused.
#[test]
fn marked_content_nested_past_the_bound_is_refused_by_name_and_copies_nothing_more() {
    let bounds = crate::hostile_shapes::Bounds::new(std::time::Duration::from_secs(60), 1 << 30)
        .counted_by(
            crate::counting_allocator::count_from_here,
            crate::counting_allocator::peak,
        );
    let outcome = crate::hostile_shapes::in_a_child(bounds, || {
        let content = "/Span /P0 BDC\n".repeat(4096);
        let replacement = "a".repeat(1 << 20);
        let document = page(
            &content,
            "<< /Properties << /P0 5 0 R >> >>",
            &format!("5 0 obj\n<< /ActualText ({replacement}) >>\nendobj\n"),
        );
        let reported = reported(&document);
        assert!(
            reported.contains("MAX_MARKED_DEPTH"),
            "4096 open sections are refused by name: {reported}"
        );
    });
    outcome.assert_within_bounds();
}

/// …and marked content nested inside the bound reads every section's property list: the control.
#[test]
fn marked_content_nested_inside_the_bound_is_read() {
    let mut content = "/Span << /ActualText (x) >> BDC\n".repeat(200);
    content.push_str(&"EMC\n".repeat(200));
    let document = page(&content, "<< >>", "");
    assert_eq!(
        reported(&document),
        "[]",
        "200 nested sections are inside the bound"
    );
}

/// A property list whose dictionaries and arrays nest in turn is bounded by one count of both.
///
/// §14.6.2 writes a property list as an inline dictionary, and §7.3.6's arrays and §7.3.7's
/// dictionaries may each hold the other. Read by recursion, 200 000 of each pair opened and never
/// closed overflow the stack, which ends the process and which no error handling can answer; so
/// the run is a child's, and what it owes is the bound's name in the document's record of cuts.
#[test]
fn dictionaries_and_arrays_nested_in_turn_are_cut_by_name() {
    let bounds = crate::hostile_shapes::Bounds::new(std::time::Duration::from_secs(60), 1 << 30)
        .counted_by(
            crate::counting_allocator::count_from_here,
            crate::counting_allocator::peak,
        );
    let outcome = crate::hostile_shapes::in_a_child(bounds, || {
        let content = format!("/P {}", "<</A[".repeat(200_000));
        let document = page(&content, "<< >>", "");
        let _ = reported(&document);
        assert!(
            document
                .cuts()
                .iter()
                .any(|cut| cut.bound.name == "model/content-object-depth"),
            "the nesting is cut by name: {:?}",
            document.cuts()
        );
    });
    outcome.assert_within_bounds();
}

/// An image `XObject` numbered `number` of `side` x `side` zeros, deflated and carried as
/// hexadecimal so the body stays text. The zeros index a palette of black and red, which is not
/// grey, so the raster is held four bytes a sample (ADR 6605) as the account's arithmetic in the
/// tests below counts it; a `DeviceGray` image would be held one.
fn zero_image(number: usize, side: usize) -> String {
    use std::io::Write as _;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let row = vec![0_u8; side];
    for _ in 0..side {
        encoder
            .write_all(&row)
            .expect("writing to a vector cannot fail");
    }
    let deflated = encoder
        .finish()
        .expect("finishing into a vector cannot fail");
    let mut hex = String::with_capacity(deflated.len() * 2 + 1);
    for byte in deflated {
        let _ = write!(hex, "{byte:02x}");
    }
    hex.push('>');
    format!(
        "{number} 0 obj\n<< /Type /XObject /Subtype /Image /Width {side} /Height {side} \
         /ColorSpace [/Indexed /DeviceRGB 1 <000000FF0000>] /BitsPerComponent 8 /Length {} \
         /Filter [/ASCIIHexDecode /FlateDecode] >>\nstream\n{hex}\nendstream\nendobj\n",
        hex.len()
    )
}

/// A page drawing `count` distinct images of `side` x `side` samples, each `draws` times.
fn page_of_images(count: usize, side: usize, draws: usize) -> Document {
    let mut content = String::new();
    let mut names = String::new();
    let mut objects = String::new();
    for index in 0..count {
        let number = index + 5;
        let _ = write!(names, "/Im{index} {number} 0 R ");
        objects.push_str(&zero_image(number, side));
        for _ in 0..draws {
            let _ = writeln!(content, "q 10 0 0 10 0 0 cm /Im{index} Do Q");
        }
    }
    page(&content, &format!("<< /XObject << {names}>> >>"), &objects)
}

/// Review 2491's Q04, its control: one image drawn ten thousand times is one raster, so the page's
/// resident account charges it once (the project owner's `doc/questions/A1715`, ADR 4486) — its
/// RGBA samples, four bytes each — and the page draws every one of the ten thousand.
#[test]
fn one_image_drawn_ten_thousand_times_is_charged_once() {
    const SIDE: usize = 64;
    let document = page_of_images(1, SIDE, 10_000);
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::interpret(&document, &page);
    assert_eq!(
        interpretation.resident.rasters,
        SIDE * SIDE * 4,
        "one raster, charged once"
    );
    assert_eq!(
        interpretation.display_list.command_count(),
        10_000,
        "every draw is on the page"
    );
    assert_eq!(format!("{:?}", interpretation.unsupported), "[]");
}

/// Review 2491's Q04: sixteen distinct 8192 x 8192 images, a few hundred kilobytes of Flate, are
/// four gibibytes of RGBA, which the confined worker cannot hold beside anything. Each distinct
/// raster is charged to the page's resident account once (A1715), and the image whose charge
/// passes the account's total — the worker's ceiling less a raster's headroom, ADR 4485 — is refused
/// by name and recorded as a cut on the document's channel (A1746). Run in a child under three and
/// a half gibibytes, counted (review 2498's harness C8): without the account every raster is kept
/// and the child's allocation is refused, which is the worker's kill replayed.
#[test]
fn distinct_large_images_past_the_account_are_refused_by_name() {
    const SIDE: usize = 8192;
    let bounds = crate::hostile_shapes::Bounds::new(std::time::Duration::from_secs(120), 7 << 29)
        .counted_by(
            crate::counting_allocator::count_from_here,
            crate::counting_allocator::peak,
        );
    let outcome = crate::hostile_shapes::in_a_child(bounds, || {
        let document = page_of_images(16, SIDE, 1);
        let page = pdf_model::Pages::new(&document)
            .get(0)
            .expect("the fixture has a page");
        let interpretation = pdf_model::interpret(&document, &page);
        let refused = interpretation
            .unsupported
            .iter()
            .find_map(|report| match report {
                pdf_model::Unsupported::ResidentBytes { lines, total } => Some((*lines, *total)),
                _ => None,
            });
        let (lines, total) = refused.expect("the account's refusal is named");
        assert_eq!(total, pdf_model::RESIDENT_BYTES);
        assert!(lines.total() > total, "refused past its total: {lines:?}");
        let each = SIDE * SIDE * 4;
        assert!(
            lines.rasters >= 11 * each && lines.rasters <= 12 * each,
            "the rasters filled the account and no more: {lines:?}"
        );
        assert!(
            document
                .cuts()
                .iter()
                .any(|cut| cut.bound.name == "model/resident-bytes"),
            "the cut is on the document's channel"
        );
    });
    outcome.assert_within_bounds();
}

/// Review 2491's Q09: a `q` copies the graphics state by value, and a dash array of 65 000 entries
/// makes each copy a quarter of a mebibyte, so 256 `q`s of it hold 64 MiB that no budget saw. The saved states are
/// a line of the page's resident account (ADR 4488): what they hold at their most is charged, and
/// given back at their `Q`s.
#[test]
fn saved_graphics_states_are_a_line_of_the_resident_account() {
    // Inside `MAX_OPERANDS` with the phase beside it, so the whole array is the dash.
    const ENTRIES: usize = 65_000;
    const SAVES: usize = 256;
    let mut content = String::from("[");
    for _ in 0..ENTRIES {
        content.push_str("1 ");
    }
    content.push_str("] 0 d\n");
    content.push_str(&"q\n".repeat(SAVES));
    content.push_str(&"Q\n".repeat(SAVES));
    content.push_str("0 0 m 10 10 l S\n");
    let document = page(&content, "<< >>", "");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::interpret(&document, &page);
    let dash = ENTRIES * 4;
    assert!(
        interpretation.resident.state_stacks >= SAVES * dash,
        "every saved copy's dash array is charged: {:?}",
        interpretation.resident
    );
    assert!(
        interpretation.resident.state_stacks < (SAVES + 2) * (dash + 4096),
        "and nothing else of that size: {:?}",
        interpretation.resident
    );
}

/// Review 2492's U06: a Type 3 font was charged nothing by the document's font cache, so a
/// document naming a thousand of them, one a page, kept a thousand. Each is charged what it holds
/// (the project owner's `doc/questions/A1719`, ADR 4487), and the cache's figure is every kept
/// font's resident size and stays under its budget.
#[test]
fn type3_fonts_are_charged_what_they_hold_by_the_font_cache() {
    const PAGES: usize = 1_000;
    let mut body = String::from("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
    let mut kids = String::new();
    let mut objects = String::new();
    for index in 0..PAGES {
        let page = 3 + index * 3;
        let _ = write!(kids, "{page} 0 R ");
        let content = "BT /F 12 Tf (a) Tj ET";
        let _ = write!(
            objects,
            "{page} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
             /Resources << /Font << /F {} 0 R >> >> /Contents {} 0 R >>\nendobj\n\
             {} 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] \
             /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /a {} 0 R >> \
             /Encoding << /Differences [97 /a] >> /FirstChar 97 /LastChar 97 /Widths [1000] \
             /Resources << >> >>\nendobj\n\
             {} 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
            page + 1,
            page + 2,
            page + 1,
            page + 2,
            page + 2,
            content.len()
        );
    }
    // The glyph procedure and the page's contents share an object here: the fixture is about
    // what the cache keeps, and a procedure that shows text in its own font is refused as a
    // cycle without touching that.
    let _ = write!(
        body,
        "2 0 obj\n<< /Type /Pages /Kids [{kids}] /Count {PAGES} >>\nendobj\n{objects}"
    );
    let document = assemble(&body, Limits::DEFAULT);
    // A budget of 64 KiB rather than `FONT_BUDGET`, as `FontCache::with_budget` exists to allow:
    // what is asked is whether a Type 3 font is charged at all, and a thousand pages answer it.
    let cache = pdf_model::FontCache::with_budget(64 << 10);
    let state = pdf_model::view::ViewState::of(&document);
    let pages = pdf_model::Pages::new(&document);
    for index in 0..PAGES {
        let page = pages.get(index).expect("the page exists");
        let _ = pdf_model::content::interpret_with_fonts(&document, &page, &state, &cache);
    }
    let report = cache.report();
    assert!(
        report.misses >= PAGES as u64,
        "every page loaded its own font"
    );
    assert!(
        report.bytes > 0 && report.bytes <= report.budget,
        "the kept fonts are charged and held to the budget: {report:?}"
    );
    assert!(
        report.fonts < PAGES,
        "a font charged what it holds is evicted like any other: {report:?}"
    );
}

/// Review 2491's budget findings are asked at a list bound lowered to 32 MiB
/// (`pdf_model::content::ListBound`, ADR 5607), so that what the bound does at its edge is asked of
/// a fixture of megabytes rather than gibibytes. The page is read whole, since the lowered bound is
/// this thread's and a divided read's pieces run on others.
const LOWERED: usize = 32 << 20;

/// Interprets page one of `document`, whole, under [`LOWERED`].
fn interpreted_under_a_lowered_bound(document: &Document) -> pdf_model::Interpretation {
    interpreted_under(LOWERED, document)
}

/// Interprets page one of `document`, whole, under a list bound of `bytes`.
fn interpreted_under(bytes: usize, document: &Document) -> pdf_model::Interpretation {
    let page = pdf_model::Pages::new(document)
        .get(0)
        .expect("the fixture has a page");
    pdf_model::content::ListBound(bytes).during(|| {
        pdf_model::content::divide::Division::NEVER.during(|| pdf_model::interpret(document, &page))
    })
}

/// Whether `interpretation` was refused by the list's bound.
fn refused_by_the_list(interpretation: &pdf_model::Interpretation) -> bool {
    interpretation
        .unsupported
        .iter()
        .any(|refusal| matches!(refusal, pdf_model::Unsupported::ListBytes { .. }))
}

/// 2491-Q01: one `TJ` showing 2^21 glyphs is stopped by the list's bound inside the operator.
///
/// ISO 32000-2 §9.4.3 Table 107 lets one `TJ` hold any number of strings and a string any number
/// of codes, and each code shown is a mark. The bound was asked between operators only, so the
/// whole operator's glyphs were made before it was asked once: 2^21 commands against a bound
/// that admits a few hundred thousand. A show asks it every few dozen glyphs now (ADR 5607). The
/// glyphs are thirty-two strings of 2^16, each under the lexer's token bound.
#[test]
fn one_show_string_is_stopped_by_the_list_bound_inside_the_operator() {
    const GLYPHS: usize = 1 << 21;
    let strings = format!("({}) ", "a".repeat(GLYPHS / 32)).repeat(32);
    let text = format!("BT /F1 1 Tf 0 0 Td [{strings}] TJ ET\n");
    let document = page(
        &text,
        "<< /Font << /F1 5 0 R >> >>",
        "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n",
    );
    let interpretation = interpreted_under_a_lowered_bound(&document);
    assert!(
        refused_by_the_list(&interpretation),
        "the show passes the bound and is refused by name: {:?}",
        interpretation.unsupported
    );
    let commands = interpretation.display_list.commands().len();
    assert!(
        commands < GLYPHS / 4,
        "the show stopped near the bound rather than after its last glyph: {commands} commands"
    );
}

/// 2491-Q02's path: 2^18 `re` and an `n`, a path that is never painted.
///
/// §8.5.2.1's `re` appends a closed subpath of five segments, and nothing charges a path until a
/// painting operator — which `n` is not (§8.5.3.1: it "shall end the path object without filling
/// or stroking it"). The path under construction is asked of the bound at every check now, as
/// bytes it is about to add (ADR 5607): 2^18 rectangles are 1.3 million segments, past the lowered bound.
#[test]
fn a_path_never_painted_is_asked_of_the_list_bound_as_it_grows() {
    let text = format!("{}n\n", "0 0 1 1 re\n".repeat(1 << 18));
    let interpretation = interpreted_under_a_lowered_bound(&page(&text, "<< >>", ""));
    assert!(
        refused_by_the_list(&interpretation),
        "the path under construction passes the bound and is refused by name: {:?}",
        interpretation.unsupported
    );
}

/// 2491-Q02's text clip: one string of 2^16 codes shown in rendering mode 7.
///
/// §9.3.6 Table 104's mode 7 adds each glyph's outline to the clipping path, which becomes a clip
/// only at `ET`, and each outline is a copy transformed into page space. The clip under
/// construction is asked of the bound at every check now (ADR 5607).
#[test]
fn a_text_clip_under_construction_is_asked_of_the_list_bound_as_it_grows() {
    let text = format!("BT /F1 12 Tf 7 Tr 0 0 Td ({}) Tj ET\n", "a".repeat(1 << 16));
    let document = page(
        &text,
        "<< /Font << /F1 5 0 R >> >>",
        "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n",
    );
    let interpretation = interpreted_under_a_lowered_bound(&document);
    assert!(
        refused_by_the_list(&interpretation),
        "the clip under construction passes the bound and is refused by name: {:?}",
        interpretation.unsupported
    );
}

/// 2491-Q02's text clip, witnessed: the same clip under construction, in a text object that never
/// reaches `ET`.
///
/// §9.3.6 Table 104's mode 7 makes the accumulated glyph outlines a clip only at the text object's
/// end, and a stream that ends inside `BT` never gets there (§9.4.1: a text object "shall" end with
/// `ET`, and this one does not). So the clip is never charged as a clip, and only the check that
/// asks the clip under construction as bytes about to be added sees what it holds (ADR 5607). The
/// case above reaches `ET`, where the finished clip is charged anyway, so it passes without that check.
#[test]
fn a_text_clip_that_never_reaches_et_is_asked_of_the_list_bound() {
    let text = format!("BT /F1 12 Tf 7 Tr 0 0 Td ({}) Tj\n", "a".repeat(1 << 16));
    let document = page(
        &text,
        "<< /Font << /F1 5 0 R >> >>",
        "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n",
    );
    let interpretation = interpreted_under_a_lowered_bound(&document);
    assert!(
        refused_by_the_list(&interpretation),
        "the clip under construction passes the bound and is refused by name: {:?}",
        interpretation.unsupported
    );
}

/// A TrueType program of two glyphs whose glyph 1 is one contour of `points` on-curve points in a
/// zigzag, so that its outline is that many segments; `head` names long `loca` offsets.
fn a_program_with_one_long_glyph(points: u16) -> Vec<u8> {
    let be16 = u16::to_be_bytes;
    let put = |bytes: &mut Vec<u8>, at: usize, value: &[u8]| {
        bytes.splice(at..at + value.len(), value.iter().copied());
    };
    let mut glyph = Vec::new();
    glyph.extend(be16(1)); // numberOfContours
    glyph.extend([0u8; 8]); // the bounding box
    glyph.extend(be16(points - 1)); // endPtsOfContours
    glyph.extend(be16(0)); // instructionLength
    // Flags: on the curve, one-byte x and y, x positive, y positive and negative by turns.
    glyph.extend((0..points).map(|point| if point % 2 == 0 { 0x37u8 } else { 0x17 }));
    glyph.extend(std::iter::repeat_n(1u8, usize::from(points)));
    glyph.extend(std::iter::repeat_n(1u8, usize::from(points)));
    glyph.resize(glyph.len().next_multiple_of(4), 0);
    let glyph_length = u32::try_from(glyph.len()).expect("the glyph fits");
    let mut head = vec![0u8; 54];
    put(&mut head, 0, &0x0001_0000u32.to_be_bytes());
    put(&mut head, 12, &0x5F0F_3CF5u32.to_be_bytes());
    put(&mut head, 18, &be16(1000));
    put(&mut head, 50, &be16(1)); // indexToLocFormat: long
    let mut maxp = vec![0u8; 32];
    put(&mut maxp, 0, &0x0001_0000u32.to_be_bytes());
    put(&mut maxp, 4, &be16(2));
    let mut hhea = vec![0u8; 36];
    put(&mut hhea, 0, &0x0001_0000u32.to_be_bytes());
    put(&mut hhea, 34, &be16(2));
    let mut loca = Vec::new();
    for offset in [0, 0, glyph_length] {
        loca.extend(offset.to_be_bytes());
    }
    let tables: [(&[u8; 4], Vec<u8>); 6] = [
        (b"glyf", glyph),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", vec![0u8; 8]),
        (b"loca", loca),
        (b"maxp", maxp),
    ];
    let mut font = Vec::new();
    font.extend(0x0001_0000u32.to_be_bytes());
    for field in [6u16, 64, 2, 32] {
        font.extend(be16(field));
    }
    let mut offset = 12 + tables.len() * 16;
    let mut bodies = Vec::new();
    for (tag, body) in &tables {
        font.extend(*tag);
        font.extend([0u8; 4]);
        font.extend(u32::try_from(offset).expect("small").to_be_bytes());
        font.extend(u32::try_from(body.len()).expect("small").to_be_bytes());
        let mut padded = body.clone();
        padded.resize(body.len().next_multiple_of(4), 0);
        offset += padded.len();
        bodies.extend(padded);
    }
    font.extend(bodies);
    font
}

/// Review 2498's R14: one string of 256 codes in rendering mode 7, each code a glyph whose outline
/// is 60 000 segments.
///
/// §9.3.6 Table 104's mode 7 copies each glyph's whole outline into the clip, transformed. A show
/// asked the bound every 64 glyphs, so 64 such outlines — 107 MB of clip — were added between two
/// asks however low the bound. The clip is asked as it passes each mebibyte now (ADR 8784), and the
/// refusal's charge, which carries the clip under construction, passes the bound by at most that
/// mebibyte and one glyph's outline.
#[test]
fn a_text_clip_of_long_outlines_is_asked_of_the_list_bound_within_a_glyph() {
    const POINTS: u16 = 60_000;
    let program = a_program_with_one_long_glyph(POINTS);
    let mut hex = String::with_capacity(program.len() * 2 + 1);
    for byte in &program {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    let text = format!("BT /F1 12 Tf 7 Tr 0 0 Td <{}> Tj ET\n", "0001".repeat(256));
    let document = page(
        &text,
        "<< /Font << /F1 5 0 R >> >>",
        &format!(
            "5 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /Long /Encoding /Identity-H \
             /DescendantFonts [6 0 R] >>\nendobj\n\
             6 0 obj\n<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Long \
             /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
             /FontDescriptor 7 0 R /CIDToGIDMap /Identity /DW 1000 >>\nendobj\n\
             7 0 obj\n<< /Type /FontDescriptor /FontName /Long /Flags 4 /FontBBox [0 0 1000 1000] \
             /ItalicAngle 0 /Ascent 1000 /Descent 0 /CapHeight 1000 /StemV 80 /FontFile2 8 0 R >>\n\
             endobj\n\
             8 0 obj\n<< /Length {} /Filter /ASCIIHexDecode >>\nstream\n{hex}\nendstream\nendobj\n",
            hex.len()
        ),
    );
    let interpretation = interpreted_under_a_lowered_bound(&document);
    let charged = interpretation
        .unsupported
        .iter()
        .find_map(|refusal| match refusal {
            pdf_model::Unsupported::ListBytes { charged, .. } => Some(*charged),
            _ => None,
        })
        .unwrap_or_else(|| {
            panic!(
                "the clip passes the bound and is refused by name: {:?}",
                interpretation.unsupported
            )
        });
    let outline = usize::from(POINTS + 2) * size_of::<pdf_render::geom::PathCommand>();
    let past = charged.saturating_sub(LOWERED);
    println!("R14: the refusal's charge passes the bound by {past} bytes");
    assert!(
        past <= (1 << 20) + outline,
        "the charge passed the bound by {past} bytes, more than a mebibyte and one outline of {outline}"
    );
}

/// 2491-Q03: a group's elements are charged whether or not a check fell while they were drawn.
///
/// A transparency group (§11.6.6) is drawn into the list and then wrapped into one command, and
/// the budget counted the list's top level at its checks, so marks wrapped between two checks were
/// never charged. The fixture's knockout group form (§11.4.6, `/K true`, which keeps the group as
/// one) makes 63 glyph marks from one `TJ` in five operators, so a check every 64 operators falls
/// inside few of its 2^12 readings; every one of its marks is charged now, from a count of the
/// commands the list was ever given (ADR 5607).
#[test]
fn the_elements_of_a_group_are_charged_as_drawn() {
    const READS: usize = 1 << 12;
    const GLYPHS: usize = 63;
    let form = format!("BT /F1 1 Tf 0 0 Td [({})] TJ ET", "a".repeat(GLYPHS));
    let objects = format!(
        "5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 612 792] \
         /Group << /S /Transparency /K true >> /Resources << /Font << /F1 6 0 R >> >> \
         /Length {} >>\nstream\n{form}\nendstream\nendobj\n\
         6 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n",
        form.len()
    );
    let document = page(
        &"/G0 Do\n".repeat(READS),
        "<< /XObject << /G0 5 0 R >> >>",
        &objects,
    );
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    let interpretation = pdf_model::content::divide::Division::NEVER
        .during(|| pdf_model::interpret(&document, &page));
    let floor = READS * GLYPHS * size_of::<pdf_render::Command>();
    assert!(
        interpretation.list_bytes >= floor,
        "every mark inside every group is charged: {} < {floor}",
        interpretation.list_bytes
    );
}

/// Review 2500's W12 shape, on the reader's side (`doc/adr/5679`): a root naming one node `k`
/// times, whose `/Kids` names `m` objects the file does not hold. Each of those entries costs a
/// lookup, and charged only where it proved a dictionary the walk cost `k × m` lookups against a
/// budget that moved `k`. Every entry is charged, so a tree of `k × m` past `MAX_NODES_VISITED`
/// (2^20) reaches the bound and says so, however few of its entries are nodes.
#[test]
fn a_node_named_many_times_whose_kids_name_nothing_reaches_the_budget() {
    const NAMED: usize = 1100;
    let root_kids = "3 0 R ".repeat(NAMED);
    let node_kids = "99 0 R ".repeat(NAMED);
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [{root_kids}] >>\nendobj\n\
         3 0 obj\n<< /Type /Pages /Parent 2 0 R /Kids [{node_kids}] >>\nendobj\n"
    );
    let document = assemble(&body, Limits::DEFAULT);
    let pages = pdf_model::Pages::new(&document);
    assert_eq!(pages.len(), 0, "no entry names a page");
    assert!(
        document
            .cuts()
            .iter()
            .any(|cut| cut.bound.name == pdf_model::repair::PAGE_TREE_NODES.name),
        "{NAMED} × {NAMED} entries are past the walk's budget: {:?}",
        document.cuts()
    );
}

/// A code whose section was replaced by nothing keeps reading back as nothing when the next
/// section, which stands at the same byte, is replaced by something: ISO 32000-2 §14.9.4's value is
/// a replacement "for the content" it is stated on (ADR 9841).
#[test]
fn a_replacement_is_given_to_the_codes_of_its_own_section() {
    let document = page(
        "BT /F1 12 Tf 10 10 Td /Span <</ActualText()>> BDC (a) Tj EMC \
         /Span <</ActualText(y)>> BDC (b) Tj EMC ET",
        "<< /Font << /F1 5 0 R >> >>",
        "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n",
    );
    let (interpretation, _) = timed(&document);
    let read: Vec<Option<&str>> = interpretation
        .text_layer
        .iter()
        .map(|placed| interpretation.text.get(placed.span.clone()))
        .collect();
    assert_eq!(read, [Some(""), Some("y")], "{:?}", interpretation.text);
}
