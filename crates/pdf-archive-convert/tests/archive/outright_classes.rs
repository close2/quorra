//! Two of the classes that stop a conversion outright, each held to the clause that refuses it
//! (`doc/adr/6726`).
//!
//! **An embedded Type 2 `CIDFont` whose `/CIDToGIDMap` is a name other than `Identity`.** ISO
//! 32000-2's Table 115 types the entry as a stream or the name `Identity`, and ISO 32000-1's
//! table gives `Identity` as the default of an *absent* entry only. A name of another spelling is
//! the producer's statement of neither shape: no edition says it means the identity, this reader
//! draws nothing through it (`pdf_font::composite` refuses the map), and writing `Identity` over it
//! would state a mapping neither the file nor its base document supplies. What is written instead is
//! the nothing the window drew, at the loss `refused-map-as-drawn` (`doc/questions/A2370`, ADR
//! 7382), so with nothing authorised the conversion stops on that loss.
//!
//! **A composite font the file does not embed, with no program supplied.** §9.7.4.2 makes a CID
//! an index into the glyphs of the font that defined it, so no other face's glyphs are the ones
//! its codes name. The photograph (ADR 2394) is not offered on a page that also shows text a reader
//! can extract, and the producer's own program, named with `--font`, is the one route left.

use super::*;

const ROW: &str = "fonts/cid-to-gid-map-present";

#[test]
fn a_stated_name_other_than_identity_waits_on_its_loss_at_both_parts_and_in_either_edition() {
    for name in ["/identity", "/NoIdentity"] {
        let source = an_embedded_cid_font_stating(
            "%PDF-1.7",
            Descendant::OwnObject,
            &format!("/CIDToGIDMap {name}"),
        );
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            assert!(
                holds(&source, target)
                    .failures()
                    .any(|failed| failed.id == ROW),
                "{name} fails the row at {target} before anything is converted"
            );
            let (report, output) = convert(&source, target, Authorisations::default());
            assert_eq!(
                decision(&report, ROW),
                Decision::Unauthorised {
                    losses: Losses::one(Loss::RefusedMapAsDrawn),
                    rewrite: Rewrite::CidToGidIdentity,
                },
                "{name} at {target}: the one route is the window's nothing, and its loss was not \
                 authorised"
            );
            assert!(output.is_none(), "{name} at {target}");
        }
    }
}

#[test]
fn a_composite_font_not_embedded_is_refused_at_both_parts_with_nothing_authorised() {
    // Object 9 is Helvetica under WinAnsiEncoding, whose codes §9.10.2 names by their glyph names,
    // so the page holds text a reader can extract and is no photograph's (ADR 2394): the shape of
    // the real sources this class stops.
    let source = photographed::a_page_no_reader_can_read(
        "/F2 9 0 R",
        b"BT /F2 12 Tf 10 150 Td (Hi) Tj ET",
        "",
        &["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"],
    );
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert(&source, target, Authorisations::default());
        let Decision::Refused(because) = decision(&report, "fonts/font-programs-embedded") else {
            panic!(
                "{target}: {:?}",
                decision(&report, "fonts/font-programs-embedded")
            );
        };
        assert!(
            because
                .sentence()
                .contains("composite font it does not embed")
                && because.sentence().contains("--font"),
            "{target}: {}",
            because.sentence()
        );
        assert!(output.is_none(), "{target}");
    }
}
