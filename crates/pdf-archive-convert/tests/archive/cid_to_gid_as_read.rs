//! An embedded Type 2 `CIDFont` stating no `/CIDToGIDMap` in a file ISO 32000-2 describes,
//! written with the `Identity` this reader drew it through, at the loss `cid-to-gid-map-as-read`
//! (ADR 7157).
//!
//! The expected values come from ISO 32000-2 §9.7.4.1's Table 115, whose `CIDToGIDMap` row reads
//!
//! > ( Required for Type 2 CIDFonts with embedded font programs ) A specification of the mapping
//! > from CIDs to glyph indices.
//!
//! and continues
//!
//! > If the value of CIDToGIDMap is a name, it shall be Identity , indicating that the mapping
//! > between CIDs and glyph indices is the identity mapping.
//!
//! The row states no default, so a file labelled PDF 2.0 that leaves the entry out says nothing
//! about the mapping (§I.2 makes the label the edition describing the file). ISO 19005-4 section
//! 6.2.10.3.2 asks the entry of every embedded Type 2 `CIDFont`, as a stream or as `Identity`.
use super::{
    Authorisations, Because, Decision, Descendant, Flavour, Loss, Losses, Rewrite, Target, Verdict,
    an_embedded_cid_font_stating, an_embedded_cid_font_stating_no_map, convert, decision,
    document_packet, font_resource, holds,
};
use pdf_archive_convert::profiles::{Contribution, named};
use pdf_syntax::{Document, Limits};
use pdf_transform::Budget;

const TARGET: Target = Target::Four(Flavour::Plain);
const ROW: &str = "fonts/cid-to-gid-map-present";

fn authorised_by(profile: &str) -> Authorisations {
    Contribution::read(named(profile).expect("a shipped profile").text, TARGET)
        .expect("a shipped profile reads")
        .authorised
}

/// The page as the window draws it, on the processor at 72 dpi (trap 1).
fn pixels(bytes: &[u8]) -> pdf_render::Raster {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("a first page");
    pdf_transform::render::render_page(
        &document,
        &page,
        &pdf_model::view::ViewState::of(&document),
        &pdf_model::content::FontCache::new(),
        &mut render_cpu::CpuRasterizer::new(),
        pdf_transform::render::Drawing {
            size: pdf_transform::render::Sizing::Dpi(72.0),
            page_box: None,
            annotations: true,
        },
        &Budget::default(),
    )
    .expect("the page draws")
    .raster
}

/// The `/CIDToGIDMap` the converted file's descendant `CIDFont` states, as a name.
fn stated_map(output: &[u8]) -> Option<Vec<u8>> {
    let held = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = font_resource(&held);
    let descendants = held.get_key(&font, "DescendantFonts");
    let descendant = held
        .resolve(
            descendants
                .as_array()
                .and_then(|array| array.first())
                .expect("§9.7.6.1's one-element array"),
        )
        .as_dict()
        .cloned()
        .expect("the descendant CIDFont");
    held.get_key(&descendant, "CIDToGIDMap")
        .as_name()
        .map(|name| name.as_bytes().to_vec())
}

#[test]
fn both_shipped_profiles_grant_the_map_as_read() {
    // Both promise what this reader showed — on the screen and on paper — and the map written is
    // the one it drew through.
    for profile in ["as-shown", "as-if-printed"] {
        assert!(
            authorised_by(profile).grants(Loss::CidToGidMapAsRead),
            "{profile}"
        );
    }
}

#[test]
fn an_absent_map_in_a_pdf_two_file_is_written_as_read_and_draws_as_it_drew() {
    for descendant in [Descendant::OwnObject, Descendant::Direct] {
        let source = an_embedded_cid_font_stating_no_map("%PDF-2.0", descendant);
        assert!(
            holds(&source, TARGET)
                .failures()
                .any(|failed| failed.id == ROW),
            "the absent entry fails the row before anything is converted"
        );
        let (report, output) = convert(&source, TARGET, authorised_by("as-shown"));
        assert_eq!(
            decision(&report, ROW),
            Decision::Authorised {
                losses: Losses::one(Loss::CidToGidMapAsRead),
                rewrite: Rewrite::CidToGidIdentity,
            }
        );
        let output = output.expect("the document converts");
        assert_eq!(holds(&output, TARGET).verdict(), Verdict::Conforms);
        assert_eq!(
            stated_map(&output),
            Some(b"Identity".to_vec()),
            "Table 115's one name, the mapping this reader drew through"
        );
        let before = pixels(&source);
        assert!(
            before.data.iter().any(|byte| *byte != 0xFF),
            "the source draws its glyph: the comparison below is not of two blanks"
        );
        assert!(
            pixels(&output).data == before.data,
            "the same program read through the same mapping draws the same page, pixel for pixel"
        );
    }
}

#[test]
fn a_stated_name_other_than_identity_stays_refused_with_the_loss_granted() {
    // Table 115: a name "shall be Identity". `/identity` is the producer's own value, which this
    // reader does not draw the program through, so writing `Identity` would draw glyphs the
    // window never drew — the loss covers a silence only.
    let source =
        an_embedded_cid_font_stating("%PDF-2.0", Descendant::OwnObject, "/CIDToGIDMap /identity");
    let (report, output) = convert(&source, TARGET, authorised_by("as-shown"));
    let Decision::Refused(Because::NotBuiltYet(because)) = decision(&report, ROW) else {
        panic!(
            "a stated value is not a silence: {:?}",
            decision(&report, ROW)
        );
    };
    assert!(because.contains("producer's statement"), "{because}");
    assert!(output.is_none(), "and nothing is written");
}

/// The output's document packet, where the history entries are.
fn history(output: &[u8]) -> String {
    String::from_utf8_lossy(&document_packet(output)).into_owned()
}

#[test]
fn the_map_written_as_read_is_named_in_the_files_own_history() {
    // `doc/questions/A48`: an interpretation is written on condition that the file's own history
    // names the clause, and the entry says this write is the reader's reading of Table 115's
    // silence rather than a default the producer's edition gave.
    for (descendant, placed) in [
        (Descendant::OwnObject, "object(s) of their own:"),
        (Descendant::Direct, "written directly inside 1 object(s):"),
    ] {
        let source = an_embedded_cid_font_stating_no_map("%PDF-2.0", descendant);
        let (_, output) = convert(&source, TARGET, authorised_by("as-shown"));
        let recorded = history(&output.expect("the document converts"));
        for named in [
            "ISO 19005-4 section 6.2.10.3.2",
            "ISO 32000-2 Table 115",
            "at the loss cid-to-gid-map-as-read",
            placed,
        ] {
            assert!(recorded.contains(named), "{named}: {recorded}");
        }
    }
}

#[test]
fn the_first_editions_default_is_named_in_the_history_as_the_default() {
    // ISO 32000-2 §I.2 makes ISO 32000-1 the edition describing a file labelled 1.7, and that
    // edition's table gave the absent entry `Identity`: the entry names the default, and no loss
    // (ADR 2246).
    let source = an_embedded_cid_font_stating_no_map("%PDF-1.7", Descendant::OwnObject);
    let (report, output) = convert(&source, TARGET, Authorisations::default());
    assert!(matches!(
        decision(&report, ROW),
        Decision::Stated {
            rewrite: Rewrite::CidToGidIdentity,
            ..
        }
    ));
    let recorded = history(&output.expect("the document converts"));
    assert!(recorded.contains("ISO 32000-1"), "{recorded}");
    assert!(recorded.contains("1 object(s) of their own:"), "{recorded}");
    assert!(!recorded.contains("cid-to-gid-map-as-read"), "{recorded}");
}
