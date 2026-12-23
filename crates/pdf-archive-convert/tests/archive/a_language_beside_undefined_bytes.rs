//! ISO 19005-2 section 6.7.4: a `/Lang` that is a language tag beside bytes ISO 32000-2 Table D.3
//! gives no character is written as that tag, at no loss (`doc/questions/A2645`, `doc/adr/9814`).
//!
//! ISO 32000-2 §7.9.2.2 reads a text string with no Unicode prefix through `PDFDocEncoding`, and
//! Table D.3 marks byte 0 `U`, an undefined code point, so `(EN-GB\000)` is `EN-GB` and a byte that
//! stands for no character. Every other fault keeps its answer: `en_GB` is made of characters.

use super::*;
use pdf_archive_convert::Configuration;
use pdf_archive_convert::profiles::SHIPPED;

/// A tagged part 2 document whose catalog, one structure element and one inline property list
/// state these `/Lang` values, each a literal string's body.
fn stating(catalog: &str, element: &str, inline: &str) -> Vec<u8> {
    Conforming {
        catalog: format!("/MarkInfo << /Marked true >> /StructTreeRoot 6 0 R /Lang ({catalog})"),
        objects: vec![
            "<< /Type /StructTreeRoot /K [7 0 R] >>".to_owned(),
            format!("<< /Type /StructElem /S /P /P 6 0 R /K [] /Lang ({element}) >>"),
        ],
        contents: Some((
            String::new(),
            format!("q /Span <</Lang ({inline}) /ActualText (x)>> BDC 0 0 10 10 re f EMC Q")
                .into_bytes(),
        )),
        ..Conforming::part_two()
    }
    .build()
}

/// The `/Lang` the output's catalog states.
fn catalog_language(written: &[u8]) -> Vec<u8> {
    let document =
        Document::open_with_limits(written.to_vec(), Limits::DEFAULT).expect("the output opens");
    let catalog = document.catalog().expect("a catalog");
    document
        .get_key(&catalog, "Lang")
        .as_string()
        .expect("a text string")
        .to_vec()
}

#[test]
fn a_tag_beside_a_byte_with_no_character_is_written_as_that_tag_at_no_loss() {
    let source = stating("EN-GB\\000", "de-AT\\000\\000", "es-MX\\000");
    let target = Target::Two(Level::A);
    // Nothing is authorised, and nothing has to be.
    let (report, output) = convert(&source, target, Authorisations::default());
    for (row, rewrite) in [
        (CATALOG_LANG, Rewrite::CatalogLanguageRestated),
        (MARKED_LANG, Rewrite::MarkedLanguagesRestated),
    ] {
        assert_eq!(decision(&report, row), Decision::Mechanical(rewrite));
    }
    let written = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&written, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(catalog_language(&written), b"EN-GB");
    assert_eq!(
        decoded_contents(&written),
        b"q /Span <</Lang (es-MX) /ActualText (x)>> BDC 0 0 10 10 re f EMC Q".to_vec()
    );
    let restated: BTreeSet<(&str, usize)> = conversion(&report)
        .restated_languages
        .iter()
        .map(|row| (row.now.as_str(), row.undefined_bytes))
        .collect();
    assert_eq!(
        restated,
        BTreeSet::from([("EN-GB", 1), ("de-AT", 2), ("es-MX", 1)])
    );
    // `xmpMM:History` names the tags, and names no loss of the language.
    let packet = String::from_utf8_lossy(&written).into_owned();
    assert!(packet.contains("without the bytes ISO 32000-2 Table D.3 leaves undefined: EN-GB"));
    assert!(!packet.contains("loss language-identifier"));
}

#[test]
fn any_other_fault_keeps_its_answer_and_the_loss_is_the_others_alone() {
    // The element's fault is a character, so its language is unknown; the inline list keeps its own.
    let source = stating("EN-GB\\000", "de_AT\\000", "es-MX\\000");
    let target = Target::Two(Level::A);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "one entry of the row costs its language");
    assert_eq!(
        decision(&report, CATALOG_LANG),
        Decision::Mechanical(Rewrite::CatalogLanguageRestated)
    );
    assert_eq!(
        decision(&report, MARKED_LANG),
        Decision::Unauthorised {
            losses: Losses::one(Loss::LanguageIdentifier),
            rewrite: Rewrite::MarkedLanguagesRestated,
        }
    );
    let authorised = Authorisations {
        language_identifier: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    let written = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&written, target).verdict(), Verdict::Conforms);
    let restated: BTreeSet<(&str, usize)> = conversion(&report)
        .restated_languages
        .iter()
        .map(|row| (row.now.as_str(), row.undefined_bytes))
        .collect();
    assert_eq!(
        restated,
        BTreeSet::from([("EN-GB", 1), ("", 0), ("es-MX", 1)])
    );
}

#[test]
fn an_operators_language_is_not_written_over_the_tag_the_file_states() {
    let target = Target::Two(Level::A);
    let (report, output) = convert_with_plan(
        &stating("EN-GB\\000", "en_GB", "es-MX\\000"),
        &plan_from(LANGUAGE_ROWS, target),
    );
    let written = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(catalog_language(&written), b"EN-GB");
    let now: BTreeSet<&str> = conversion(&report)
        .restated_languages
        .iter()
        .map(|row| row.now.as_str())
        .collect();
    assert_eq!(now, BTreeSet::from(["EN-GB", "de-AT", "es-MX"]));
    let supplied: Vec<&str> = conversion(&report)
        .supplied
        .iter()
        .map(|fact| fact.subject.as_str())
        .collect();
    assert_eq!(supplied.len(), 1, "{supplied:?}");
    assert!(supplied[0].contains("en_GB"), "{supplied:?}");
}

#[test]
fn every_shipped_profile_keeps_the_producers_tag() {
    let source = stating("EN-GB\\000", "de-AT\\000", "es-MX\\000");
    let target = Target::Two(Level::A);
    for shipped in SHIPPED {
        let config = Configuration::read(shipped.text, target).expect("it reads");
        let plan = ArchivePlan {
            authorised: config.everywhere(),
            stopped: config.stopped(target),
            ..plan_from(shipped.text, target)
        };
        let (report, output) = convert_with_plan(&source, &plan);
        let written =
            output.unwrap_or_else(|| panic!("{}: {}", shipped.name, conversion(&report).render()));
        assert_eq!(catalog_language(&written), b"EN-GB", "{}", shipped.name);
        assert!(
            !conversion(&report)
                .losses()
                .contains(Loss::LanguageIdentifier),
            "{}",
            shipped.name
        );
    }
}
