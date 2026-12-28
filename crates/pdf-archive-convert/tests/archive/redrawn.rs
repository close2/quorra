//! A font no rewrite of its own program brings to ISO 19005, written with a program built from
//! the outlines the window drew, at the loss `program-redrawn` (ADR 9901).
//!
//! The expected values are the source's own. ISO 32000-2 §9.7.4.3 has `/W` state a width for each
//! CID, and §9.7.4.2 lets a `/CIDToGIDMap` send two CIDs to one glyph, so a file may show one
//! glyph at two widths; ISO 19005-2 section 6.2.11.5 and ISO 19005-4 section 6.2.10.5 have the
//! program state the width the dictionary does, and a program states one for a glyph. The archive
//! shows two glyphs in its place, each with the outline that was drawn, at the width and with the
//! characters the file gives its code.

use std::fmt::Write as _;

use super::{
    ArchivePlan, Authorisations, Because, Conforming, Converted, Decision, Flavour,
    LIBERATION_SANS, Level, Loss, Losses, Rewrite, Target, Verdict, convert, decision,
    document_packet, font_resource, holds, plan_from, stream,
};
use pdf_archive_convert::profiles::named;
use pdf_render::{PathCommand, Point, Raster, Rasterizer, TargetSpec, Transform};
use pdf_syntax::{Document, Limits};
use pdf_transform::{Budget, MemorySinks, Policy, Source};

const TWO_B: Target = Target::Two(Level::B);
const FOUR: Target = Target::Four(Flavour::Plain);
const WIDTHS: &str = "fonts/widths-agree-with-the-program";

/// `program-redrawn` and no other loss.
pub(super) fn redrawing() -> Authorisations {
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::ProgramRedrawn);
    authorised
}

/// The plan a face builds from the shipped profile `name`.
fn plan_of(name: &str, target: Target) -> ArchivePlan {
    let text = named(name).expect("a shipped profile").text;
    let config = pdf_archive_convert::Configuration::read(text, target).expect("it reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(text, target)
    }
}

fn under(plan: &ArchivePlan, source: &[u8]) -> (Converted, Option<Vec<u8>>) {
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        plan,
        &[&Source::new(source.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the conversion answers");
    let output = sinks.into_outputs().pop().map(|(_, bytes)| bytes);
    (report, output)
}

/// How the fixture's font stands in the page's resources.
#[derive(Clone, Copy)]
pub(super) enum Font {
    /// An object of its own.
    Object,
    /// Written inside the `/Font` dictionary.
    Direct,
}

/// A page showing `shown` in a `CIDFontType2` over Liberation Sans, whose `/CIDToGIDMap` sends
/// CIDs 1 and 2 to glyph 36, `A`, CID 3 to glyph 37, `B`, and CID 4 to glyph 0, under `encoding`
/// and with `metrics` beside the `CIDFont`'s other keys. `named` says which codes the `/ToUnicode`
/// states.
pub(super) fn a_page(
    target: Target,
    font: Font,
    encoding: &str,
    metrics: &str,
    named: &str,
    shown: &str,
) -> Vec<u8> {
    let encoding = format!("/{encoding}");
    the_fixture(target, font, &encoding, metrics, named, shown).build()
}

/// [`a_page`] before it is written, its `/Encoding` the object `encoding` spells.
fn the_fixture(
    target: Target,
    font: Font,
    encoding: &str,
    metrics: &str,
    named: &str,
    shown: &str,
) -> Conforming {
    let cmap = format!(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CMapName /Test def\n\
         /CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n{named}\n\
         endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n"
    );
    let type0 = format!(
        "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding {encoding} \
         /DescendantFonts [7 0 R] /ToUnicode 9 0 R >>"
    );
    let (resource, object) = match font {
        Font::Object => ("6 0 R".to_owned(), type0),
        Font::Direct => (type0, "null".to_owned()),
    };
    Conforming {
        resources: format!(
            "/Font << /F1 {resource} >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
             [0.9505 1.0 1.089] >>] >>"
        ),
        contents: Some((
            String::new(),
            format!("/CS0 cs 0 sc BT /F1 48 Tf 20 120 Td {shown} Tj ET").into_bytes(),
        )),
        objects: vec![
            object,
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo \
                 << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor \
                 8 0 R /CIDToGIDMap 11 0 R {metrics} >>"
            ),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile2 10 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(&format!("/Length {}", cmap.len()), cmap.as_bytes()),
            stream(
                &format!("/Length {}", LIBERATION_SANS.len()),
                LIBERATION_SANS,
            ),
            stream("/Length 10", &[0, 0, 0, 36, 0, 36, 0, 37, 0, 0]),
        ],
        ..match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        }
    }
}

/// `A` twice and `B` once: the first `A` at 667 thousandths, the second at 900.
fn one_glyph_at_two_widths(target: Target, font: Font) -> Vec<u8> {
    a_page(
        target,
        font,
        "Identity-H",
        "/DW 1000 /W [1 [667 900 667]]",
        "3 beginbfchar\n<0001> <0041>\n<0002> <0041>\n<0003> <0042>\nendbfchar",
        "<000100020003>",
    )
}

/// The page and its text, as the window reads them.
pub(super) fn interpreted(bytes: &[u8]) -> (pdf_render::DisplayList, String) {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("a first page");
    let read = pdf_model::interpret(&document, &page);
    (read.display_list, read.text)
}

/// The page drawn by `rasterizer`, four pixels to the point.
fn drawn_by<R: Rasterizer>(rasterizer: &mut R, bytes: &[u8]) -> Raster {
    rasterizer
        .rasterize(
            &interpreted(bytes).0,
            TargetSpec {
                width: 800,
                height: 800,
                transform: Transform::new(4.0, 0.0, 0.0, -4.0, 0.0, 800.0),
            },
        )
        .expect("the page draws")
}

/// Holds the archive's page to the source's by its marks ([`the_same_marks`]) and by the text read
/// off it.
fn the_same_page(source: &[u8], output: &[u8]) {
    the_same_marks(source, output);
    assert_eq!(interpreted(source).1, interpreted(output).1, "the text");
}

/// Holds what the archive's page draws to what the source's does: by the processor, and by the
/// graphics library on a software adapter where this machine has one.
pub(super) fn the_same_marks(source: &[u8], output: &[u8]) {
    let alike = |before: &Raster, after: &Raster, by: &str| {
        assert!(
            before.data.iter().any(|byte| *byte != 0xFF),
            "{by}: the source draws: the comparison is not of two blanks"
        );
        let compared = raster_compare::compare(before, after).expect("two pages of one size");
        // A point written in 16.16 thousandths of the em stands within 2⁻¹⁷ of a thousandth of
        // where it was drawn, 10⁻⁶ of a pixel here: one level of an edge pixel's coverage at most.
        assert!(
            compared.max_error <= 1 && compared.differing_fraction == 0.0,
            "{by}: {compared:?}"
        );
    };
    let mut processor = render_cpu::CpuRasterizer::new();
    alike(
        &drawn_by(&mut processor, source),
        &drawn_by(&mut processor, output),
        "the processor",
    );
    match render_raster::QuorraRasterizer::new_headless_software() {
        Ok(mut device) => alike(
            &drawn_by(&mut device, source),
            &drawn_by(&mut device, output),
            "the graphics library",
        ),
        Err(error) => println!("skipped: no software adapter on this machine: {error}"),
    }
}

/// The finding: two codes of a TrueType `CIDFont` reach one glyph, and `/W` gives them two widths.
#[test]
fn one_glyph_shown_at_two_widths_is_written_as_two_glyphs() {
    for target in [TWO_B, FOUR] {
        let source = one_glyph_at_two_widths(target, Font::Object);
        assert!(
            holds(&source, target)
                .failures()
                .any(|failed| failed.id == WIDTHS),
            "the source fails the row before anything is converted"
        );
        let (report, output) = convert(&source, target, redrawing());
        assert_eq!(
            decision(&report, WIDTHS),
            Decision::Authorised {
                losses: Losses::one(Loss::ProgramRedrawn),
                rewrite: Rewrite::FontRedrawn,
            }
        );
        let output = output.expect("the document converts");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        the_same_page(&source, &output);
        kept_for_verapdf(&output, WIDTHS, target);

        let [font] = report.conversion.redrawn.fonts.as_slice() else {
            panic!("one font: {:?}", report.conversion.redrawn);
        };
        assert_eq!((font.glyphs, font.characters), (3, 3));
        assert!(!font.stand_in);
        assert_eq!(
            report.conversion.losses(),
            Losses::one(Loss::ProgramRedrawn)
        );
        // The loss is named by the report and by the file's own history.
        assert!(report.conversion.render().contains(&font.written));
        assert!(
            String::from_utf8_lossy(&document_packet(&output))
                .contains("at the loss program-redrawn")
        );
        // §9.9.2: the subset's tag on the font, its descendant and its descriptor.
        let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let written = held
            .get_key(&font_resource(&held), "BaseFont")
            .as_name()
            .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
            .expect("a name");
        assert!(written.starts_with(&font.written), "{written}");
        assert_eq!(font.written.as_bytes().get(6), Some(&b'+'));
    }
}

#[test]
fn without_the_grant_the_refusal_stands_and_nothing_is_written() {
    let source = one_glyph_at_two_widths(TWO_B, Font::Object);
    let (report, output) = convert(&source, TWO_B, Authorisations::default());
    assert!(matches!(
        decision(&report, WIDTHS),
        Decision::Refused(Because::TheFence(_))
    ));
    assert!(output.is_none());
    assert_eq!(report.conversion.redrawn.fonts, []);
    assert!(report.conversion.redrawn.withheld);
    assert!(report.conversion.render().contains("program-redrawn"));
}

#[test]
fn a_font_written_inside_the_resources_is_redrawn_there() {
    let source = one_glyph_at_two_widths(TWO_B, Font::Direct);
    let (report, output) = convert(&source, TWO_B, redrawing());
    let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    the_same_page(&source, &output);
    assert_eq!(report.conversion.redrawn.fonts[0].object, None);
}

#[test]
fn a_vertical_font_giving_one_glyph_two_heights_keeps_both() {
    let source = a_page(
        FOUR,
        Font::Object,
        "Identity-V",
        "/DW 1000 /W [1 [667 900 667]] /DW2 [880 -1000] /W2 [1 [-700 333 880] 2 [-900 333 880]]",
        "3 beginbfchar\n<0001> <0041>\n<0002> <0041>\n<0003> <0042>\nendbfchar",
        "<000100020003>",
    );
    let (report, output) = convert(&source, FOUR, redrawing());
    let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
    assert_eq!(holds(&output, FOUR).verdict(), Verdict::Conforms);
    assert_eq!(report.conversion.redrawn.fonts.len(), 1);
    the_same_page(&source, &output);
    kept_for_verapdf(&output, "fonts/vertical", FOUR);
}

/// At level U ISO 19005-2 section 6.2.11.7.2 asks a character of every code, and no outline says
/// one: a font whose text the file does not state stays refused there, and is written at level B.
#[test]
fn a_code_no_character_is_known_for_is_carried_at_level_b_and_not_at_level_u() {
    let unnamed = |target| {
        a_page(
            target,
            Font::Object,
            "Identity-H",
            "/DW 1000 /W [1 [667 900 365 365]]",
            "1 beginbfchar\n<0001> <0041>\nendbfchar",
            // CID 4 reaches glyph 0, which the window draws as its box and which names nothing.
            "<000100020004>",
        )
    };
    let source = unnamed(TWO_B);
    let (report, output) = convert(&source, TWO_B, redrawing());
    let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    the_same_page(&source, &output);

    let u = Target::Two(Level::U);
    let (_, output) = convert(&unnamed(u), u, redrawing());
    assert!(output.is_none(), "no character is invented");
}

/// A code past the last one a range of the producer's map defines (ISO 32000-2 §9.10.3) keeps the
/// character this reader counts on to when its font is drawn again (ADR 10278).
#[test]
fn a_code_a_range_counts_on_to_is_read_alike_from_the_font_drawn_again() {
    for target in [TWO_B, FOUR] {
        let source = a_page(
            target,
            Font::Object,
            "Identity-H",
            "/DW 1000 /W [1 [667 900 667 365]]",
            "2 beginbfrange\n<0001> <0002> <0041>\n<0003> <0004> <AEFF>\nendbfrange",
            // CID 4 reaches glyph 0, which names nothing.
            "<0001000200030004>",
        );
        assert_eq!(interpreted(&source).1, "AB\u{AEFF}\u{AF00}");
        let (report, output) = convert(&source, target, redrawing());
        let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
        assert_eq!(report.conversion.redrawn.fonts.len(), 1);
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        the_same_page(&source, &output);
    }
}

/// A count that would have to begin at U+FEFF, which no map may state, is kept by no font drawn again,
/// and the redrawn font says so: the loss is asked with the program's, and the report and the file's
/// history give the number (finding 3344-C03).
#[test]
fn a_counted_character_a_redrawn_font_cannot_keep_is_a_loss_that_is_said() {
    for target in [TWO_B, FOUR] {
        let source = a_page(
            target,
            Font::Object,
            "Identity-H",
            "/DW 1000 /W [1 [667 900 667 365]]",
            // Code 3 is the last one the clause defines, and it is U+FEFF; CID 4 is counted on to.
            "1 beginbfrange\n<0001> <0004> <FEFD>\nendbfrange",
            "<000100020004>",
        );
        assert_eq!(interpreted(&source).1, "\u{FEFD}\u{FEFE}\u{FF00}");
        let (report, output) = convert(&source, target, redrawing());
        assert!(output.is_none(), "{}", report.conversion.render());
        let [(_, why)] = report.conversion.redrawn.not_redrawn.as_slice() else {
            panic!("the font is named: {:?}", report.conversion.redrawn);
        };
        assert!(why.contains("character"), "{why}");

        let mut accepted = redrawing();
        accepted.authorise(Loss::UnknownCharacter);
        let (report, output) = convert(&source, target, accepted);
        let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        the_same_marks(&source, &output);
        let [font] = report.conversion.redrawn.fonts.as_slice() else {
            panic!("one font: {:?}", report.conversion.redrawn);
        };
        assert!(font.readings.contains(Loss::UnknownCharacter));
        let said = "1 code(s) whose character this viewer counted on to";
        assert!(report.conversion.render().contains(said));
        assert!(String::from_utf8_lossy(&document_packet(&output)).contains(said));
    }
}

/// A single mapping over the code a count begins from leaves the count to the codes after it, and the
/// font drawn again holds both (finding 3344-C04).
#[test]
fn a_count_whose_first_code_is_mapped_otherwise_is_kept_beside_that_mapping() {
    for target in [TWO_B, FOUR] {
        let source = a_page(
            target,
            Font::Object,
            "Identity-H",
            "/DW 1000 /W [1 [667 900 667 365]]",
            "1 beginbfrange\n<0001> <0004> <00FD>\nendbfrange\n\
             1 beginbfchar\n<0003> <0042>\nendbfchar",
            "<000100020004>",
        );
        assert_eq!(interpreted(&source).1, "\u{FD}\u{FE}\u{100}");
        let (report, output) = convert(&source, target, redrawing());
        let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
        assert_eq!(report.conversion.redrawn.fonts.len(), 1);
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        the_same_page(&source, &output);
        let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let map = pdf_font::to_unicode(&held, &font_resource(&held));
        assert_eq!(map.char_for(3), Some('B'), "what the producer states of it");
        assert_eq!(map.char_for(4), None, "what the clause leaves undefined");
    }
}

/// The producer's program is kept wherever the rest of the conversion can keep it: of two fonts
/// one verdict row names, only the one no rewrite restates is redrawn.
#[test]
fn a_font_another_route_carries_keeps_its_producers_program() {
    let font = |base: usize| {
        [
            format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /Identity-H \
                 /DescendantFonts [{} 0 R] >>",
                base + 1
            ),
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo \
                 << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor \
                 {} 0 R /CIDToGIDMap 13 0 R /DW 1000 /W [1 [667 900]] >>",
                base + 2
            ),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile2 12 0 R >>"
                .to_owned(),
        ]
    };
    // The first shows glyph 36 at both widths; the second shows it at 900 alone, which the
    // widths' own rewrite states in a copy of the program.
    let source = Conforming {
        resources: "/Font << /F1 6 0 R /F2 9 0 R >> /ColorSpace << /CS0 [/CalGray << \
                    /WhitePoint [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 48 Tf 20 120 Td <00010002> Tj /F2 48 Tf 0 -60 Td <0002> Tj ET"
                .to_vec(),
        )),
        objects: font(6).into_iter().chain(font(9)).collect(),
        binary_objects: vec![
            stream(
                &format!("/Length {}", LIBERATION_SANS.len()),
                LIBERATION_SANS,
            ),
            stream("/Length 6", &[0, 0, 0, 36, 0, 36]),
        ],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source, TWO_B, redrawing());
    let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    the_same_page(&source, &output);
    let objects: Vec<_> = report
        .conversion
        .redrawn
        .fonts
        .iter()
        .map(|font| font.object.map(|id| id.number))
        .collect();
    assert_eq!(objects, [Some(6)]);
}

/// What each shipped profile answers, and why it does is written beside its row.
#[test]
fn the_shipped_profiles_that_keep_the_screen_take_it_and_those_that_refuse_a_loss_do_not() {
    let source = one_glyph_at_two_widths(TWO_B, Font::Object);
    for (profile, takes) in [
        ("as-shown", true),
        ("at-least-a-scan", true),
        ("state-every-loss", true),
        ("no-data-loss", true),
        ("keep-everything", false),
        ("only-metadata-loss", false),
        ("refuse-any-loss", false),
    ] {
        let (report, output) = under(&plan_of(profile, TWO_B), &source);
        assert_eq!(
            output.is_some(),
            takes,
            "{profile}: {}",
            report.conversion.render()
        );
        assert_eq!(
            report.conversion.losses().contains(Loss::ProgramRedrawn),
            takes,
            "{profile}"
        );
        assert!(report.conversion.photographed.is_empty(), "{profile}");
    }
}

#[test]
fn the_profiles_that_state_a_loss_state_this_one_on_their_page() {
    let source = one_glyph_at_two_widths(TWO_B, Font::Object);
    for profile in ["state-every-loss", "no-data-loss"] {
        let (report, output) = under(&plan_of(profile, TWO_B), &source);
        let output = output.expect("the document converts");
        let statement = report.conversion.statement.as_ref().expect("a statement");
        let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let pages = pdf_model::Pages::new(&document);
        let text: String = statement
            .pages
            .iter()
            .map(|page| {
                let page = pages.get(page.saturating_sub(1)).expect("the page exists");
                pdf_model::interpret(&document, &page).text
            })
            .collect::<String>()
            .split_whitespace()
            .collect();
        assert!(text.contains("Loss:program-redrawn"), "{profile}: {text}");
    }
}

/// A recovered cross-reference table leaves the second file nothing to append to; it is written
/// whole, and the archive still says what the source stated.
#[test]
fn a_file_whose_table_was_rebuilt_has_its_font_redrawn_too() {
    let source = one_glyph_at_two_widths(TWO_B, Font::Object);
    let at = source
        .windows(9)
        .rposition(|window| window == b"startxref")
        .expect("the fixture's own");
    let mut broken = source[..at].to_vec();
    broken.extend_from_slice(b"startxref\n7\n%%EOF\n");
    let mut plan = plan_of("at-least-a-scan", TWO_B);
    plan.authorised.authorise(Loss::ProgramRedrawn);
    let (report, output) = under(&plan, &broken);
    let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    assert_eq!(report.conversion.redrawn.fonts.len(), 1);
    the_same_page(&broken, &output);
}

/// The plan of `as-shown`, and the same with the outlines withheld: what the steps before them make.
fn with_and_without(target: Target) -> (ArchivePlan, ArchivePlan) {
    let plan = plan_of("as-shown", target);
    let mut without = plan.clone();
    without.authorised.program_redrawn = false;
    (plan, without)
}

/// Holds `source`, which fails `row`, to being refused without the outlines, and with them
/// converted with one font redrawn, conforming and showing the page as it was.
fn only_the_outlines_answer(source: &[u8], target: Target, row: &str) -> Converted {
    let (plan, without) = with_and_without(target);
    let (report, output) = under(&without, source);
    assert!(output.is_none(), "{target}: {}", report.conversion.render());
    assert!(
        !decision(&report, row).proceeds(),
        "{target}: {}",
        report.conversion.render()
    );
    let (report, output) = under(&plan, source);
    let output = output.unwrap_or_else(|| panic!("{target}: {}", report.conversion.render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(report.conversion.redrawn.fonts.len(), 1);
    the_same_page(source, &output);
    kept_for_verapdf(&output, row, target);
    report
}

/// Writes `output` where the second reader of the archive fixtures looks for it.
fn kept_for_verapdf(output: &[u8], row: &str, target: Target) {
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let name = format!("redrawn-{}-{target:?}.pdf", row.replace('/', "-"));
        std::fs::write(std::path::Path::new(&directory).join(name), output)
            .expect("the artifact is written");
    }
}

/// `source` with each `old` written as `new`, of one length, so that no offset moves.
fn replacing(source: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    assert_eq!(old.len(), new.len());
    let mut out = source.to_vec();
    let mut met = 0;
    for at in 0..=source.len().saturating_sub(old.len()) {
        if source.get(at..at.saturating_add(old.len())) == Some(old) {
            out[at..at.saturating_add(old.len())].copy_from_slice(new);
            met = usize::saturating_add(met, 1);
        }
    }
    assert!(met > 0, "the fixture holds it");
    out
}

/// A program its format's own text forbids and no repair is known for: the `head` page of the
/// TrueType Reference Manual fixes `magicNumber` at 0x5F0F3CF5, and this one states another.
#[test]
fn a_program_broken_in_its_format_is_redrawn() {
    let magic = [0x5F, 0x0F, 0x3C, 0xF5];
    assert_eq!(
        LIBERATION_SANS
            .windows(4)
            .filter(|four| **four == magic)
            .count(),
        1,
        "the only place it stands"
    );
    for target in [TWO_B, Target::Two(Level::U), FOUR] {
        let source = replacing(&one_width_each(target), &magic, &[0; 4]);
        only_the_outlines_answer(&source, target, "fonts/sfnt-programs-follow-their-format");
    }
}

/// `A` and `B` at the widths the program states, which fails no row by itself.
fn one_width_each(target: Target) -> Vec<u8> {
    a_page(
        target,
        Font::Object,
        "Identity-H",
        "/DW 1000 /W [1 [667 667 667]]",
        "3 beginbfchar\n<0001> <0041>\n<0002> <0041>\n<0003> <0042>\nendbfchar",
        "<000100020003>",
    )
}

/// A `glyf` program under a simple `Type1` font, where ISO 32000-2 Table 124 has no row for it, and
/// one under a `CIDFontType0` whose map of glyphs Table 115 gives that subtype no reading of.
#[test]
fn a_program_filed_under_the_wrong_key_is_redrawn() {
    for target in [TWO_B, Target::Two(Level::U), FOUR] {
        let simple = Conforming {
            resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                        [0.9505 1.0 1.089] >>] >>"
                .to_owned(),
            contents: Some((
                String::new(),
                b"/CS0 cs 0 sc BT /F1 48 Tf 20 120 Td (AB) Tj ET".to_vec(),
            )),
            objects: vec![
                "<< /Type /Font /Subtype /Type1 /BaseFont /LiberationSans /FirstChar 65 \
                 /LastChar 66 /Widths [667 667] /FontDescriptor 7 0 R /Encoding \
                 /WinAnsiEncoding >>"
                    .to_owned(),
                "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 /FontBBox [-543 \
                 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV \
                 80 /FontFile2 8 0 R >>"
                    .to_owned(),
            ],
            binary_objects: vec![stream(
                &format!("/Length {}", LIBERATION_SANS.len()),
                LIBERATION_SANS,
            )],
            ..match target {
                Target::Two(_) => Conforming::part_two(),
                Target::Four(_) => Conforming::default(),
            }
        }
        .build();
        only_the_outlines_answer(&simple, target, "fonts/font-programs-filed-by-their-format");

        if target == FOUR {
            // Part 4 states no rule of the map, and the refiling answers the program's key.
            continue;
        }
        let composite = replacing(
            &one_width_each(target),
            b"/Subtype /CIDFontType2",
            b"/Subtype /CIDFontType0",
        );
        only_the_outlines_answer(
            &composite,
            target,
            "fonts/cid-to-gid-map-only-on-embedded-type2",
        );
    }
}

/// Objects 12 and 13 of a fixture: a `CMap` sending `<0001>` to `<0003>` to CIDs 1 to 3 that uses
/// the embedded one after it, which ISO 19005-2 section 6.2.11.3.3 and ISO 19005-4 section
/// 6.2.10.3.3 admit of a predefined one alone.
fn a_cmap_using_an_embedded_one() -> [Vec<u8>; 2] {
    let cmap = |name: &str, used: &str, body: &str| {
        let text = format!(
            "/CIDInit /ProcSet findresource begin 12 dict begin begincmap {used} /CIDSystemInfo << \
             /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> def /CMapName /{name} def \
             /CMapType 1 def {body} endcmap CMapName currentdict /CMap defineresource pop end end"
        );
        let uses = if used.is_empty() {
            ""
        } else {
            "/UseCMap 13 0 R "
        };
        stream(
            &format!(
                "/Type /CMap /CMapName /{name} {uses}/CIDSystemInfo << /Registry (Adobe) /Ordering \
                 (Identity) /Supplement 0 >> /Length {}",
                text.len()
            ),
            text.as_bytes(),
        )
    };
    [
        cmap(
            "Over",
            "/Under usecmap",
            "1 begincidchar <0003> 3 endcidchar",
        ),
        cmap(
            "Under",
            "",
            "1 begincodespacerange <0000> <FFFF> endcodespacerange 1 begincidrange <0001> <0002> 1 \
             endcidrange",
        ),
    ]
}

/// A font under such a `CMap`, whose program and widths are sound.
#[test]
fn a_font_under_a_cmap_the_target_refuses_is_redrawn() {
    for target in [TWO_B, Target::Two(Level::U), FOUR] {
        let mut fixture = the_fixture(
            target,
            Font::Object,
            "12 0 R",
            "/DW 1000 /W [1 [667 667 667]]",
            "3 beginbfchar\n<0001> <0041>\n<0002> <0041>\n<0003> <0042>\nendbfchar",
            "<000100020003>",
        );
        fixture
            .binary_objects
            .extend(a_cmap_using_an_embedded_one());
        only_the_outlines_answer(
            &fixture.build(),
            target,
            "fonts/cmap-uses-only-predefined-cmaps",
        );
    }
}

/// A `CMap`, a `CIDFont` and a program that name three character collections, where ISO 19005-2
/// section 6.2.11.3.1 asks the first two to agree and nothing says which is meant.
#[test]
fn a_font_whose_collections_disagree_is_redrawn() {
    let source = super::collection_from_program::a_page_whose_program_states(b"Adobe", b"Korea1");
    for target in [TWO_B, FOUR] {
        only_the_outlines_answer(
            &source,
            target,
            "fonts/cid-system-info-agrees-with-the-cmap",
        );
    }
}

/// A Helvetica the file does not embed, showing one letter at two widths: no one glyph of the
/// face this program ships states both, and the window drew each code fitted to its own.
fn a_stand_in(target: Target) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 48 Tf 20 120 Td (AB) Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 65 /LastChar 66 \
             /Widths [667 900] /FontDescriptor 7 0 R /Encoding << /Type /Encoding /BaseEncoding \
             /WinAnsiEncoding /Differences [65 /A /A] >> >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /Helvetica /Flags 32 /FontBBox [-166 -225 1000 \
             931] /ItalicAngle 0 /Ascent 718 /Descent -207 /CapHeight 718 /StemV 88 >>"
                .to_owned(),
        ],
        ..match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        }
    }
    .build()
}

/// A stand-in's outlines are another face's, a loss of their own (ADR 9922): the profile that keeps
/// what the window showed takes it, and the one that loses no data does not.
#[test]
fn a_font_drawn_from_a_shipped_face_is_redrawn_at_the_loss_of_its_own() {
    for target in [TWO_B, Target::Two(Level::U), FOUR] {
        let source = a_stand_in(target);
        let report = only_the_outlines_answer(&source, target, "fonts/font-programs-embedded");
        let [font] = report.conversion.redrawn.fonts.as_slice() else {
            panic!("one font");
        };
        assert!(font.stand_in);
        assert!(report.conversion.losses().contains(Loss::StandInOutlines));

        let (report, output) = under(&plan_of("no-data-loss", target), &source);
        assert!(output.is_none(), "{}", report.conversion.render());
        assert!(
            report.conversion.render().contains("stand-in-outlines"),
            "the refusal says why: {}",
            report.conversion.render()
        );
    }
}

/// A graphics state whose transfer function turns every colour over, which ISO 19005-2 section
/// 6.2.5 forbids and no step but the picture answers.
const INVERTING: &str = "<< /Type /ExtGState /TR << /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] \
                         /N 1 >> >>";

/// Two pages, the second a page of its own showing `second` with `resources`, the first showing the
/// one glyph at two widths.
fn two_pages(resources: &str, second: &str, more: &[String]) -> Vec<u8> {
    let mut fixture = the_fixture(
        TWO_B,
        Font::Object,
        "/Identity-H",
        "/DW 1000 /W [1 [667 900 667]]",
        "3 beginbfchar\n<0001> <0041>\n<0002> <0041>\n<0003> <0042>\nendbfchar",
        "<000100020003>",
    );
    // Objects 6 to 11 are the fixture's; 12 and 13 are the second page and its content.
    fixture.binary_objects.push(
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 13 0 R /Resources << \
             {resources} /ColorSpace << /CS0 [/CalGray << /WhitePoint [0.9505 1.0 1.089] >>] >> \
             >> >>"
        )
        .into_bytes(),
    );
    fixture.binary_objects.push(stream(
        &format!("/Length {}", second.len()),
        second.as_bytes(),
    ));
    for object in more {
        fixture.binary_objects.push(object.clone().into_bytes());
    }
    fixture.more_pages = vec![12];
    fixture.build()
}

/// The outlines come before the picture, and a producer's program is not put back at the price of
/// a page's text: each of two pages shows a font only the outlines or a picture answers.
#[test]
fn neither_of_two_pages_becomes_a_picture_where_both_fonts_can_be_redrawn() {
    let source = two_pages(
        "/Font << /F1 14 0 R >>",
        "/CS0 cs 0 sc BT /F1 48 Tf 20 120 Td <00010002> Tj ET",
        &[
            "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /Identity-H \
             /DescendantFonts [15 0 R] /ToUnicode 9 0 R >>"
                .to_owned(),
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo << \
             /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 8 0 R \
             /CIDToGIDMap 11 0 R /DW 1000 /W [1 [667 800 667]] >>"
                .to_owned(),
        ],
    );
    let mut without = plan_of("at-least-a-scan", TWO_B);
    without.authorised.program_redrawn = false;
    let (report, output) = under(&without, &source);
    assert!(output.is_some());
    assert_eq!(report.conversion.photographed.len(), 2, "the step after");

    let (report, output) = under(&plan_of("at-least-a-scan", TWO_B), &source);
    let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    assert_eq!(report.conversion.photographed, []);
    assert_eq!(report.conversion.redrawn.fonts.len(), 2);
}

/// A step a row names before its picture is no price against that picture: the pages come back as
/// text, and the glyph procedure whose fault the picture had hidden is restated as its row asks.
#[test]
fn a_step_before_the_picture_at_another_row_does_not_keep_the_pictures() {
    let procedure = "500 0 d0 0 0 500 500 re f";
    let source = two_pages(
        "/Font << /F1 14 0 R /F2 16 0 R >>",
        "/CS0 cs 0 sc BT /F1 48 Tf 20 120 Td <00010002> Tj /F2 12 Tf (A) Tj ET",
        &[
            "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /Identity-H \
             /DescendantFonts [15 0 R] /ToUnicode 9 0 R >>"
                .to_owned(),
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo << \
             /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 8 0 R \
             /CIDToGIDMap 11 0 R /DW 1000 /W [1 [667 800 667]] >>"
                .to_owned(),
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
             /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /A 17 0 R >> /Encoding << \
             /Type /Encoding /Differences [65 /A] >> /FirstChar 65 /LastChar 65 /Widths [1000] \
             /Resources << >> >>"
                .to_owned(),
            format!(
                "<< /Length {} >>\nstream\n{procedure}\nendstream",
                procedure.len()
            ),
        ],
    );
    let (report, output) = under(&plan_of("at-least-a-scan", TWO_B), &source);
    let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    assert_eq!(report.conversion.photographed, []);
    assert_eq!(report.conversion.redrawn.fonts.len(), 2);
}

/// A page's own fault that a picture answers does not keep a font of another page from being
/// redrawn, nor does a font keep the picture from being taken.
#[test]
fn a_font_is_redrawn_beside_a_page_another_row_keeps_as_a_picture() {
    let source = two_pages(
        &format!("/ExtGState << /GS {INVERTING} >>"),
        "/GS gs /CS0 cs 0.2 sc 20 20 50 50 re f",
        &[],
    );
    let row =
        "[site.\"graphics/no-transfer-function-in-a-graphics-state\"]\ntry = [\"picture:page\"]\n";
    let shipped = named("as-shown").expect("shipped").text;
    let held = "[site.\"graphics/no-transfer-function-in-a-graphics-state\"]\nremedy = \"stop\"\n";
    assert!(
        shipped.contains(held),
        "the row this test answers otherwise"
    );
    let text = shipped.replace(held, row);
    let config = pdf_archive_convert::Configuration::read(&text, TWO_B).expect("it reads");
    let plan = ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(TWO_B),
        ..plan_from(&text, TWO_B)
    };
    let (report, output) = under(&plan, &source);
    let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    let pages: Vec<usize> = report
        .conversion
        .photographed
        .iter()
        .map(|page| page.page)
        .collect();
    assert_eq!(pages, [2]);
    assert_eq!(report.conversion.redrawn.fonts.len(), 1);
    the_same_page(&source, &output);
}

/// How many times one document may be decided (`decisions::MOST_DECISIONS`).
const MOST_DECISIONS: usize = 96;

/// Eight fonts only the outlines answer, on a page of their own, beside two pages that each hold
/// nine faults a picture answers and a Sound whose marks hold one too: every bound of a conversion
/// inside another, in a file of a few kilobytes. All of it is decided within one count (ADR 9983).
#[test]
fn the_conversions_that_look_for_a_font_and_the_pictures_inside_them_share_one_count() {
    let resources = "/ExtGState << /G1 16 0 R >> /Properties << /P1 17 0 R >> \
                     /ColorSpace << /CS1 18 0 R >>";
    let contents = format!(
        "{}/G1 gs /Note /P1 BDC EMC /CS1 cs 0 0 1 rg 10 10 50 50 re f 1 2 zz [99999999999] 0 d {}",
        "q ".repeat(40),
        "Q ".repeat(40)
    );
    let fonts = [21_u32, 23, 25, 27, 29, 31, 33];
    let shown_in: String = fonts.iter().fold(String::new(), |shown, font| {
        shown + &format!(" Tj /F{font} 12 Tf <00010002>")
    });
    let named: String = fonts.iter().fold(String::new(), |named, font| {
        named + &format!("/F{font} {font} 0 R ")
    });
    let mut fixture = the_fixture(
        TWO_B,
        Font::Object,
        "/Identity-H",
        "/DW 1000 /W [1 [667 900 667]]",
        "3 beginbfchar\n<0001> <0041>\n<0002> <0041>\n<0003> <0042>\nendbfchar",
        &format!("<000100020003>{shown_in}"),
    );
    fixture.resources = fixture
        .resources
        .replacen("/F1 6 0 R", &format!("/F1 6 0 R {named}"), 1);
    // Objects 6 to 11 are the fixture's.
    let faulty = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 14 0 R \
         /Resources << {resources} >> >>"
    );
    let mut more = vec![
        faulty.clone(),
        faulty.replace(
            "/Contents",
            "/Annots [<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /F 4 \
             /AP << /N 19 0 R >> >>] /Contents",
        ),
    ];
    more.push(String::from_utf8(stream("", contents.as_bytes())).expect("ASCII"));
    more.push("<< /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >>".to_owned());
    more.push("<< /Type /ExtGState /TR 15 0 R >>".to_owned());
    more.push(format!(
        "<< /A 99999999999 /B 1{}.0 /C ({}) /D /{} >>",
        "0".repeat(45),
        "s".repeat(40_000),
        "N".repeat(200)
    ));
    let inks: String = (0..40).fold(String::new(), |inks, ink| inks + &format!("/Ink{ink} "));
    more.push(format!("[/DeviceN [{inks}] /DeviceGray 15 0 R]"));
    let marks = b"1 0 0 rg 0 0 40 40 re f 1 2 zz";
    let form = stream("/Type /XObject /Subtype /Form /BBox [0 0 40 40]", marks);
    more.push(String::from_utf8(form).expect("ASCII"));
    more.push("null".to_owned());
    for font in fonts {
        let width = font.saturating_add(700);
        more.push(format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /Identity-H \
             /DescendantFonts [{} 0 R] /ToUnicode 9 0 R >>",
            font.saturating_add(1)
        ));
        more.push(format!(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo << \
             /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 8 0 R \
             /CIDToGIDMap 11 0 R /DW 1000 /W [1 [667 {width} 667]] >>"
        ));
    }
    for object in more {
        fixture.binary_objects.push(object.into_bytes());
    }
    fixture.more_pages = vec![12, 13];
    let (report, output) = under(&plan_of("at-least-a-scan", TWO_B), &fixture.build());
    let conversion = &report.conversion;
    let output = output.unwrap_or_else(|| panic!("{}", conversion.render()));
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    assert_eq!(conversion.redrawn.fonts.len(), 8, "{}", conversion.render());
    assert_eq!(conversion.photographed.len(), 2, "{}", conversion.render());
    assert!(
        conversion.decisions <= MOST_DECISIONS,
        "the document was decided {} times",
        conversion.decisions
    );
    // The two pages with faults of their own show none of the fonts, so each is drawn once, and one
    // of them once more with its annotation's marks. The first page is drawn as it was, and at most
    // twice for each of the three times eight fonts are halved (ADR 10059).
    assert!(
        (3..=3 + 1 + 2 * 3).contains(&conversion.drawings),
        "{} pictures were drawn in {} decisions",
        conversion.drawings,
        conversion.decisions
    );
}

/// A page that stays a picture for a fault of its own has no font redrawn for it: nothing would
/// show it.
#[test]
fn a_font_on_a_page_that_is_a_picture_anyway_is_not_redrawn() {
    let mut fixture = the_fixture(
        TWO_B,
        Font::Object,
        "/Identity-H",
        "/DW 1000 /W [1 [667 900 667]]",
        "3 beginbfchar\n<0001> <0041>\n<0002> <0041>\n<0003> <0042>\nendbfchar",
        "<000100020003> Tj /GS gs <0001>",
    );
    fixture.resources = format!("{} /ExtGState << /GS {INVERTING} >>", fixture.resources);
    let source = fixture.build();
    let (report, output) = under(&plan_of("at-least-a-scan", TWO_B), &source);
    assert!(output.is_some(), "{}", report.conversion.render());
    assert_eq!(report.conversion.photographed.len(), 1);
    assert_eq!(report.conversion.redrawn.fonts, []);
}

/// `stop` at the row that failed refuses the document there, whatever the profile takes of fonts
/// (ADR 9921).
#[test]
fn a_row_answered_stop_keeps_its_refusal() {
    let source = one_glyph_at_two_widths(TWO_B, Font::Object);
    let text = format!(
        "{}\n[site.\"{WIDTHS}\"]\nremedy = \"stop\"\n",
        named("as-shown").expect("shipped").text
    );
    let config = pdf_archive_convert::Configuration::read(&text, TWO_B).expect("it reads");
    let plan = ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(TWO_B),
        ..plan_from(&text, TWO_B)
    };
    let (_, output) = under(&plan, &source);
    assert!(output.is_none());
}

/// The range defines codes 0x20 to 0xDE (ISO 32000-2 §9.10.3), and nothing in the file says what 0xE8
/// is: this reader shows it by a name it assumes. The font drawn again reads as unknown there. The count
/// of its map is no word of the file about that code, and no reason to leave the font as it was, nor
/// where the count is kept past it for 0xEC, which no name answers for.
#[test]
fn a_count_that_reaches_a_code_the_file_says_nothing_of_leaves_the_font_to_be_redrawn() {
    let target = Target::Four(Flavour::Plain);
    let subset = Subset {
        flags: 32,
        encoding: "",
        carries_map: true,
        mapped: "1 beginbfrange\n<20> <FF> <0041>\nendbfrange\n",
    };
    for (codes, read) in [
        (&[0xE8_u32][..], &[None][..]),
        (&[0xE8, 0xEC], &[Some('\u{FFFD}'), Some('\u{10D}')]),
    ] {
        let shown: Vec<u8> = codes.iter().map(|code| code.to_be_bytes()[3]).collect();
        let source = replacing(
            &a_nameless_subset_showing(target, &subset, &shown),
            &[0x5F, 0x0F, 0x3C, 0xF5],
            &[0; 4],
        );
        let (report, output) = convert(&source, target, redrawing());
        let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
        assert_eq!(report.conversion.redrawn.fonts.len(), 1);
        let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let map = pdf_font::to_unicode(&held, &font_resource(&held));
        let archive: Vec<Option<char>> = codes
            .iter()
            .map(|code| map.char_for(*code).or_else(|| map.carried_char(*code)))
            .collect();
        assert_eq!(archive, read);
    }
}

/// What the simple `TrueType` fixture's descriptor and dictionary state, and what its program is.
pub(super) struct Subset<'a> {
    /// The descriptor's `/Flags`.
    pub(super) flags: i64,
    /// The font dictionary's `/Encoding` entry, or nothing.
    pub(super) encoding: &'a str,
    /// Whether the font states a `/ToUnicode`.
    pub(super) carries_map: bool,
    /// The blocks of mappings that `/ToUnicode` states, or nothing.
    pub(super) mapped: &'a str,
}

/// A page showing `codes` in a subset whose one `cmap` subtable, (1, 0), sends each of them to `A` and
/// whose program names no glyph.
pub(super) fn a_nameless_subset_showing(
    target: Target,
    subset: &Subset<'_>,
    codes: &[u8],
) -> Vec<u8> {
    let mut sorted = codes.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut cmap = Vec::new();
    for word in [0_u16, 1, 1, 0, 0, 12] {
        cmap.extend_from_slice(&word.to_be_bytes());
    }
    // Format 0: a glyph for each byte. 36 is `A`.
    for word in [0_u16, 262, 0] {
        cmap.extend_from_slice(&word.to_be_bytes());
    }
    cmap.extend((0..=u8::MAX).map(|code| if sorted.contains(&code) { 36 } else { 0 }));
    let mut post = vec![0, 3, 0, 0];
    post.resize(32, 0);
    let mut shown = String::new();
    for code in codes {
        write!(shown, "{code:02X}").expect("a string takes text");
    }
    let widths = "667 ".repeat(256);
    the_simple_font_over(
        target,
        subset,
        &[(*b"cmap", cmap), (*b"post", post)],
        (
            &shown,
            &format!("/FirstChar 0 /LastChar 255 /Widths [{widths}]"),
        ),
        Vec::new(),
    )
}

/// [`a_whole_subset_numbered_from_0x21`] whose program breaks its format where no repair is known
/// ([`a_program_broken_in_its_format_is_redrawn`]).
fn a_subset_numbered_from_0x21(target: Target, subset: &Subset<'_>) -> Vec<u8> {
    let source = a_whole_subset_numbered_from_0x21(target, subset, 3, None);
    replacing(&source, &[0x5F, 0x0F, 0x3C, 0xF5], &[0; 4])
}

/// A page showing codes 0x21 and 0x22 in a subset a producer numbered from 0x21: the one `cmap`
/// subtable, of `platform` 3 or 1 and encoding 0, sends them to `A` and `B`. The `post` table gives
/// those two glyphs the names `named`, or, of format 3, names nothing.
pub(super) fn a_whole_subset_numbered_from_0x21(
    target: Target,
    subset: &Subset<'_>,
    platform: u16,
    named: Option<[&str; 2]>,
) -> Vec<u8> {
    a_whole_subset_and_objects(target, subset, platform, named, Vec::new())
}

/// [`a_whole_subset_numbered_from_0x21`] with the objects `further` in the file, from object 11 on.
pub(super) fn a_whole_subset_and_objects(
    target: Target,
    subset: &Subset<'_>,
    platform: u16,
    named: Option<[&str; 2]>,
    further: Vec<Vec<u8>>,
) -> Vec<u8> {
    let mut cmap = Vec::new();
    // The header and one record: the platform, encoding 0, at offset 12.
    for word in [0_u16, 1, platform, 0, 0, 12] {
        cmap.extend_from_slice(&word.to_be_bytes());
    }
    // Format 4, two segments: the two codes to glyphs 36 and 37, and the closing one. A symbol
    // subtable holds them from 0xF000.
    let first = if platform == 3 { 0xF021 } else { 0x21 };
    let step = 36_u16.wrapping_sub(first);
    for word in [
        4_u16,
        32,
        0,
        4,
        4,
        1,
        0,
        first.saturating_add(1),
        0xFFFF,
        0,
        first,
        0xFFFF,
        step,
        1,
        0,
        0,
    ] {
        cmap.extend_from_slice(&word.to_be_bytes());
    }
    let mut post = vec![0, if named.is_some() { 2 } else { 3 }, 0, 0];
    post.resize(32, 0);
    if let Some(named) = named {
        // Format 2: an index for each glyph, those past 257 into the names that follow.
        let glyphs = 2620_u16;
        post.extend(glyphs.to_be_bytes());
        for glyph in 0..glyphs {
            let index = glyph.checked_sub(36).filter(|at| *at < 2);
            post.extend(index.map_or(0, |at| at.saturating_add(258)).to_be_bytes());
        }
        for name in named {
            post.push(u8::try_from(name.len()).expect("a short name"));
            post.extend(name.as_bytes());
        }
    }
    the_simple_font_over(
        target,
        subset,
        &[(*b"cmap", cmap), (*b"post", post)],
        ("2122", "/FirstChar 33 /LastChar 34 /Widths [667 667]"),
        further,
    )
}

/// A page showing the hexadecimal `shown` in a simple `TrueType` font of the entries `measured` over
/// Liberation Sans with `tables` in the place of its own, and the objects `further` from object 11 on.
fn the_simple_font_over(
    target: Target,
    subset: &Subset<'_>,
    tables: &[([u8; 4], Vec<u8>)],
    (shown, measured): (&str, &str),
    further: Vec<Vec<u8>>,
) -> Vec<u8> {
    let program = pdf_font::embedding::with_tables(LIBERATION_SANS, tables)
        .expect("Liberation Sans is an sfnt");
    let map = format!(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CMapName /Test def\n\
         /CMapType 2 def\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n{}endcmap\n\
         CMapName currentdict /CMap defineresource pop\nend\nend\n",
        subset.mapped
    );
    let to_unicode = if subset.carries_map {
        "/ToUnicode 9 0 R"
    } else {
        ""
    };
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            format!("/CS0 cs 0 sc BT /F1 48 Tf 20 120 Td <{shown}> Tj ET").into_bytes(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /ABCDEF+Mystery {measured} \
                 /FontDescriptor 7 0 R {} {to_unicode} >>",
                subset.encoding
            ),
            format!(
                "<< /Type /FontDescriptor /FontName /ABCDEF+Mystery /Flags {} /FontBBox [-543 \
                 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV \
                 80 /FontFile2 8 0 R >>",
                subset.flags
            ),
        ],
        binary_objects: vec![
            stream(
                &format!("/Length {} /Length1 {}", program.len(), program.len()),
                &program,
            ),
            stream(&format!("/Length {}", map.len()), map.as_bytes()),
            b"<< /Type /StructTreeRoot >>".to_vec(),
        ]
        .into_iter()
        .chain(further)
        .collect(),
        catalog: if target == Target::Two(Level::A) {
            "/MarkInfo << /Marked true >> /StructTreeRoot 10 0 R /Lang (en-GB)".to_owned()
        } else {
            String::new()
        },
        ..match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        }
    }
    .build()
}

/// The characters the archive's one font states for codes 0x21 and 0x22 (§9.10.3).
pub(super) fn stated_by_the_archive(output: &[u8]) -> [Option<char>; 2] {
    let held = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens");
    let map = pdf_font::to_unicode(&held, &font_resource(&held));
    [0x21_u32, 0x22].map(|code| map.char_for(code))
}

/// ISO 32000-2 §9.10.2, where its methods fail: "there is no way to determine what the character
/// code represents". A reader may then choose a character, and this one shows `!` and `"`; written
/// into the archive's `/ToUnicode` that choice would read as the producer's statement (ADR 9901),
/// and a Level U file would state text nobody wrote. ISO 19005-2 section 6.2.11.7.2 asks the
/// character at level U, so the document has none there.
#[test]
fn a_code_this_reader_only_guesses_a_character_for_states_none() {
    for subset in [
        // Nothing names the codes but the producer's empty map.
        Subset {
            flags: 4,
            encoding: "",
            carries_map: true,
            mapped: "",
        },
        // A nonsymbolic font stating no encoding: §9.6.5.4 selects its glyphs by the code, and
        // the names of the standard encoding are this reader's assumption.
        Subset {
            flags: 32,
            encoding: "",
            carries_map: true,
            mapped: "",
        },
    ] {
        let u = Target::Two(Level::U);
        let source = a_subset_numbered_from_0x21(u, &subset);
        let (report, output) = convert(&source, u, redrawing());
        assert!(
            output.is_none(),
            "/Flags {}: {:?}\n{}",
            subset.flags,
            output.as_deref().map(stated_by_the_archive),
            report.conversion.render()
        );
        let [(font, why)] = report.conversion.redrawn.not_redrawn.as_slice() else {
            panic!("the font is named: {:?}", report.conversion.redrawn);
        };
        assert_eq!(font, "ABCDEF+Mystery");
        assert!(why.contains("states no character"), "{why}");

        for target in [TWO_B, FOUR] {
            let source = a_subset_numbered_from_0x21(target, &subset);
            let (report, output) = convert(&source, target, redrawing());
            let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
            assert_eq!(
                report.conversion.redrawn.fonts.len(),
                1,
                "the font is redrawn"
            );
            assert_eq!(
                stated_by_the_archive(&output),
                [None, None],
                "/Flags {}",
                subset.flags
            );
            the_same_page(&source, &output);
        }
    }
}

/// A name the producer wrote for the code is the producer's statement of its character, and is
/// carried where the font that held it goes, whichever of §9.6.5.4's routes selected the glyph
/// (ADR 5038, ADR 10001).
#[test]
fn a_character_the_producer_named_is_carried_where_the_encoding_selected_no_glyph() {
    let u = Target::Two(Level::U);
    let source = a_subset_numbered_from_0x21(
        u,
        &Subset {
            flags: 4,
            encoding: "/Encoding << /Type /Encoding /Differences [33 /A /B] >>",
            carries_map: false,
            mapped: "",
        },
    );
    let (report, output) = convert(&source, u, redrawing());
    let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
    assert_eq!(holds(&output, u).verdict(), Verdict::Conforms);
    assert_eq!(stated_by_the_archive(&output), [Some('A'), Some('B')]);
    the_same_page(&source, &output);
}

/// So is a character of the font's own `/ToUnicode` that only a map past the depth this reader follows
/// states: ISO 32000-2 §9.10.3 bounds no chain of maps based on one another.
#[test]
fn a_character_named_past_the_depth_of_the_chain_is_carried() {
    let subset = Subset {
        flags: 4,
        encoding: "/ToUnicode 11 0 R",
        carries_map: false,
        mapped: "",
    };
    let mut maps = vec!["<30> <0030>"; 7];
    maps.push("<21> <0042>\n<22> <0043>");
    for target in [TWO_B, Target::Two(Level::U), FOUR] {
        let chain = super::to_unicode_chain("<00> <FF>", &maps, 11);
        let source = a_whole_subset_and_objects(target, &subset, 3, None, chain);
        let source = replacing(&source, &[0x5F, 0x0F, 0x3C, 0xF5], &[0; 4]);
        let (report, output) = convert(&source, target, redrawing());
        let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(
            stated_by_the_archive(&output),
            [Some('B'), Some('C')],
            "{target}"
        );
        the_same_marks(&source, &output);
    }
}

/// ISO 19005-2 section 6.2.11.7.2 and ISO 19005-4 section 6.2.10.7 admit no U+0000, U+FEFF or U+FFFE
/// as a value: a producer that wrote one stated no character. Copied into the font redrawn it would
/// have the archive refused for a value nobody meant, so the code has none there, and at level U the
/// font is named as one whose code states no character.
#[test]
fn a_placeholder_the_producer_wrote_is_no_character() {
    for placeholder in ["0000", "FEFF", "FFFE"] {
        let mapped = format!("2 beginbfchar\n<21> <{placeholder}>\n<22> <0042>\nendbfchar\n");
        let subset = Subset {
            flags: 4,
            encoding: "",
            carries_map: true,
            mapped: &mapped,
        };
        for target in [TWO_B, FOUR] {
            let source = a_subset_numbered_from_0x21(target, &subset);
            let (report, output) = convert(&source, target, redrawing());
            let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
            assert_eq!(stated_by_the_archive(&output), [None, Some('B')]);
        }
        let u = Target::Two(Level::U);
        let (report, output) = convert(&a_subset_numbered_from_0x21(u, &subset), u, redrawing());
        assert!(output.is_none());
        let [(_, why)] = report.conversion.redrawn.not_redrawn.as_slice() else {
            panic!("the font is named: {:?}", report.conversion.redrawn);
        };
        assert!(why.contains("states no character"), "{why}");
    }
}

/// `fixture` with its page's content replaced by one that runs past the bound on the streams one walk
/// opens: a form showing `first` in the font `/F1`, then sixteen forms that each invoke the next
/// under two marked-content identifiers and are begun 131 071 times, and a last form, which shows
/// `last`. A character first shown there is one the walk never met.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "object numbers and offsets of a fixture this test writes: a few dozen, a few thousand"
)]
fn past_the_bound(mut fixture: Conforming, first: &str, last: &str) -> Vec<u8> {
    let form = |resources: &str, content: &str| {
        stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << {resources} >> \
                 /Length {}",
                content.len()
            ),
            content.as_bytes(),
        )
    };
    let shows = |code: &str| {
        form(
            "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint [0.9505 1.0 \
             1.089] >>] >>",
            &format!("/CS0 cs 0 sc BT /F1 48 Tf 20 120 Td <{code}> Tj ET"),
        )
    };
    let held = 6 + fixture.objects.len() + fixture.binary_objects.len();
    fixture.binary_objects.push(shows(first));
    fixture.binary_objects.push(shows(last));
    let mut next = held;
    for number in held + 2..held + 18 {
        fixture.binary_objects.push(form(
            &format!("/XObject << /Next {next} 0 R >>"),
            "/P << /MCID 0 >> BDC /Next Do EMC /P << /MCID 1 >> BDC /Next Do EMC",
        ));
        next = number;
    }
    fixture.resources = format!(
        "/XObject << /First {held} 0 R /Last {} 0 R /Many {next} 0 R >>",
        held + 1
    );
    fixture.contents = Some((
        String::new(),
        b"/P << /MCID 2 >> BDC /First Do EMC /Many Do /Last Do".to_vec(),
    ));
    fixture.build()
}

/// A font of a document past the survey's bound is not redrawn from the characters the survey met.
#[test]
fn a_character_first_shown_past_the_surveys_bound_keeps_its_font_from_being_redrawn() {
    let fixture = the_fixture(
        TWO_B,
        Font::Object,
        "/Identity-H",
        "/DW 1000 /W [1 [667 900 667]]",
        "3 beginbfchar\n<0001> <0041>\n<0002> <0041>\n<0003> <0042>\nendbfchar",
        "",
    );
    // `A` at both widths, and `B` past the bound.
    let source = past_the_bound(fixture, "00010002", "0003");
    let held = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("it opens");
    let survey = pdf_archive::survey::Survey::of(&held);
    assert!(survey.stopped_short());
    assert!(
        survey
            .fonts()
            .all(|font| !font.shown.contains_key(&[0, 3][..])),
        "the last form is past the bound"
    );

    let (report, output) = convert(&source, TWO_B, redrawing());
    assert!(output.is_none(), "{}", report.conversion.render());
    let [(font, why)] = report.conversion.redrawn.not_redrawn.as_slice() else {
        panic!("{:?}", report.conversion.redrawn);
    };
    assert_eq!(font, "LiberationSans");
    assert!(why.contains("not all known"), "{why}");
}

/// Nor is the producer's program restated from them: the widths of the codes met are not those of
/// every code, which ISO 19005-2 section 6.2.11.5 asks about, so the restatement is refused by the
/// reason that not all of them are known (ADR 10002).
#[test]
fn a_character_first_shown_past_the_surveys_bound_keeps_a_program_from_being_restated() {
    let fixture = Conforming {
        objects: vec![
            "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /Encoding \
             /WinAnsiEncoding /FirstChar 65 /LastChar 66 /Widths [700 700] /FontDescriptor \
             7 0 R >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 /FontBBox [-543 -303 \
             1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 \
             /FontFile2 8 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            &format!("/Length {}", LIBERATION_SANS.len()),
            LIBERATION_SANS,
        )],
        ..Conforming::part_two()
    };
    let source = past_the_bound(fixture, "41", "42");
    let (report, output) = convert(&source, TWO_B, Authorisations::default());
    assert!(output.is_none(), "{}", report.conversion.render());
    let refused = decision(&report, WIDTHS);
    let Decision::Refused(Because::NotBuiltYet(why)) = refused else {
        panic!("{refused:?}");
    };
    assert!(why.contains("holds more content"), "{why}");
}

/// A CID-keyed compact font of three boxes at 667, 667 and 750 thousandths, the third's charstring
/// beginning with `callsubr`, which takes the number of a subroutine from the stack (Technical Note
/// #5177, section 4.7) where nothing has been put on it, so no evaluator runs it.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "object numbers and offsets of a fixture this test writes: a few dozen, a few thousand"
)]
fn a_program_whose_third_glyph_does_not_run() -> Vec<u8> {
    use pdf_font::drawn_program::{DrawnGlyph, cid_keyed_program};
    let boxed = |width: f32| {
        let [low, high] = [0.0, 0.7];
        let mut path = pdf_render::Path::new();
        path.extend(&[
            PathCommand::MoveTo(Point::new(0.1, low)),
            PathCommand::LineTo(Point::new(0.5, low)),
            PathCommand::LineTo(Point::new(0.5, high)),
            PathCommand::LineTo(Point::new(0.1, high)),
            PathCommand::Close,
        ]);
        DrawnGlyph {
            outline: Some(std::sync::Arc::new(path)),
            width,
        }
    };
    let mut program = cid_keyed_program(
        b"LiberationSans",
        &pdf_font::embed::SystemInfo {
            registry: b"Adobe".to_vec(),
            ordering: b"Identity".to_vec(),
            supplement: 0,
        },
        &[boxed(0.667), boxed(0.667), boxed(0.75)],
    )
    .expect("three boxes");
    // The width opens the charstring: 750 as Technical Note #5177's Table 1 spells an integer of two
    // bytes.
    let width = [0xF9, 0x82];
    let places: Vec<usize> = (0..program.len() - 1)
        .filter(|at| program[*at..*at + 2] == width)
        .collect();
    let [at] = places.as_slice() else {
        panic!("the width stands once: {places:?}");
    };
    program[*at..*at + 2].fill(10);
    program
}

/// A glyph the window could not draw is a shape of the producer's that the archive has not, so it is
/// a loss beside `program-redrawn` (ADR 10003): withheld, the font is not redrawn; granted, the
/// report, the history and the statement count the glyph.
#[test]
fn a_glyph_the_window_could_not_draw_is_a_loss_of_its_own() {
    let mut fixture = the_fixture(
        TWO_B,
        Font::Object,
        "12 0 R",
        "",
        "3 beginbfchar\n<0001> <0041>\n<0002> <0041>\n<0003> <0042>\nendbfchar",
        "<000100020003>",
    );
    fixture.objects[1] = "<< /Type /Font /Subtype /CIDFontType0 /BaseFont /LiberationSans \
                          /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 \
                          >> /FontDescriptor 8 0 R /DW 1000 /W [1 [667 667 750]] >>"
        .to_owned();
    fixture.objects[2] = fixture.objects[2].replace("/FontFile2", "/FontFile3");
    let program = a_program_whose_third_glyph_does_not_run();
    fixture.binary_objects[1] = stream(
        &format!("/Subtype /CIDFontType0C /Length {}", program.len()),
        &program,
    );
    fixture
        .binary_objects
        .extend(a_cmap_using_an_embedded_one());
    let source = fixture.build();

    for plan in [
        ArchivePlan {
            authorised: redrawing(),
            ..plan_of("no-data-loss", TWO_B)
        },
        plan_of("no-data-loss", TWO_B),
    ] {
        let (report, output) = under(&plan, &source);
        assert!(output.is_none(), "{}", report.conversion.render());
        assert_eq!(report.conversion.redrawn.fonts, []);
        let [(_, why)] = report.conversion.redrawn.not_redrawn.as_slice() else {
            panic!("{:?}", report.conversion.redrawn);
        };
        assert!(why.contains("could not draw every glyph"), "{why}");
    }

    let mut authorised = redrawing();
    authorised.authorise(Loss::UnreadableProgram);
    let (report, output) = convert(&source, TWO_B, authorised);
    let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    let [font] = report.conversion.redrawn.fonts.as_slice() else {
        panic!("one font: {:?}", report.conversion.redrawn);
    };
    assert_eq!((font.glyphs, font.undrawn), (3, 1));
    assert!(report.conversion.losses().contains(Loss::UnreadableProgram));
    assert!(
        String::from_utf8_lossy(&document_packet(&output))
            .contains("1 glyph(s) this viewer could not draw")
    );
    the_same_page(&source, &output);
}

/// Where glyph `glyph` is described in [`LIBERATION_SANS`], by its `loca` table.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "the offsets are of a face this test holds, and a wrong one fails loudly"
)]
fn described_at(glyph: usize) -> std::ops::Range<usize> {
    let number = |at: usize, bytes: usize| {
        LIBERATION_SANS[at..at + bytes]
            .iter()
            .fold(0_usize, |sum, byte| (sum << 8) | usize::from(*byte))
    };
    let table = |tag: &[u8]| {
        (0..number(4, 2))
            .map(|entry| 12 + entry * 16)
            .find(|entry| &LIBERATION_SANS[*entry..*entry + 4] == tag)
            .map(|entry| number(entry + 8, 4))
            .expect("the table")
    };
    // `head`'s `indexToLocFormat`: 0 counts words in two bytes, 1 counts bytes in four.
    let long = number(table(b"head") + 50, 2) == 1;
    let place = |glyph: usize| {
        table(b"glyf")
            + if long {
                number(table(b"loca") + glyph * 4, 4)
            } else {
                number(table(b"loca") + glyph * 2, 2) * 2
            }
    };
    place(glyph)..place(glyph + 1)
}

/// A composite that contains itself states no outline, so no reader draws one from the producer's
/// program and none is lost with it (ADR 10222): the font is redrawn with no loss beside
/// `program-redrawn`, and the report, the history and the statement count the glyph.
#[test]
fn a_glyph_made_of_itself_is_no_loss_of_the_redrawing() {
    /// `LiberationSans`' `B`.
    const LETTER: u8 = 37;
    let place = described_at(usize::from(LETTER));
    let mut described = LIBERATION_SANS[place].to_vec();
    // One component, the glyph itself: a negative `numberOfContours`, the box, `ARGS_ARE_XY_VALUES`
    // with offsets of a byte each.
    described[..2].fill(0xFF);
    described[10..16].copy_from_slice(&[0, 2, 0, LETTER, 0, 0]);
    let place = described_at(usize::from(LETTER));
    let source = replacing(&one_width_each(TWO_B), &LIBERATION_SANS[place], &described);

    let (report, output) = under(&plan_of("no-data-loss", TWO_B), &source);
    let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    let [font] = report.conversion.redrawn.fonts.as_slice() else {
        panic!("one font: {:?}", report.conversion.redrawn);
    };
    assert_eq!((font.glyphs, font.undrawn, font.unshaped), (3, 0, 1));
    assert!(!report.conversion.losses().contains(Loss::UnreadableProgram));
    assert!(
        String::from_utf8_lossy(&document_packet(&output))
            .contains("1 glyph(s) the producer's program gives no shape")
    );
    assert_eq!(interpreted(&output).1.trim_end(), interpreted(&source).1);
}

/// A field's value is laid out in the font its `/DA` names (ISO 32000-2 §12.7.4.3), so where the
/// conversion constructs its appearance the font redrawn holds the value's characters beside the
/// page's: the page shows `A` and the value is `AB`.
#[test]
fn a_fields_value_is_held_by_the_font_redrawn_for_the_page() {
    let mut fixture = the_fixture(
        TWO_B,
        Font::Object,
        "/Identity-H",
        "/DW 1000 /W [1 [667 900 667]]",
        "3 beginbfchar\n<0001> <0041>\n<0002> <0041>\n<0003> <0042>\nendbfchar",
        "<00010002>",
    );
    // Objects 6 to 11 are the fixture's, so the widget is 12.
    fixture.binary_objects.push(
        b"<< /Type /Annot /Subtype /Widget /F 4 /Rect [10 10 190 40] /T (Total) /FT /Tx \
          /V (AB) /DA (/F1 12 Tf 0 g) >>"
            .to_vec(),
    );
    fixture.catalog.push_str(
        " /AcroForm << /Fields [12 0 R] /NeedAppearances true /DA (/F1 12 Tf 0 g) \
         /DR << /Font << /F1 6 0 R >> >> >>",
    );
    fixture.page.push_str(" /Annots [12 0 R]");
    let source = fixture.build();
    let plan = plan_of("as-shown", TWO_B);
    let (report, output) = under(&plan, &source);
    let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    assert!(
        report.conversion.photographed.is_empty(),
        "{}",
        report.conversion.render()
    );
    let [font] = report.conversion.redrawn.fonts.as_slice() else {
        panic!("one font: {:?}", report.conversion.redrawn);
    };
    assert_eq!(font.glyphs, 3, "both widths of `A`, and the value's `B`");
    let text = interpreted(&output).1;
    assert!(text.contains("AB"), "{text:?}");
}

/// An encrypted source read by scanning has no table an update could chain to and is not written
/// whole, so there is no second file to redraw a font in. The report says that of the font.
#[test]
fn a_source_no_second_file_can_be_written_of_says_so_of_its_font() {
    let mut source = super::recovered::encrypted(&one_glyph_at_two_widths(TWO_B, Font::Object));
    let at = source
        .windows(9)
        .rposition(|window| window == b"startxref")
        .expect("the fixture's own");
    source.truncate(at);
    source.extend_from_slice(b"startxref\n7\n%%EOF\n");
    let mut plan = plan_of("at-least-a-scan", TWO_B);
    plan.authorised.authorise(Loss::ProgramRedrawn);
    plan.authorised.authorise(Loss::Encryption);
    let (report, _) = under(&plan, &source);
    let redrawn = &report.conversion.redrawn;
    assert!(redrawn.fonts.is_empty(), "{redrawn:?}");
    let [(font, why)] = redrawn.not_redrawn.as_slice() else {
        panic!("{}", report.conversion.render());
    };
    assert_eq!(font, "LiberationSans");
    assert!(why.contains("no second file"), "{why}");
}
