//! A PDF 2.0 source's associated files at PDF/A-2 (`doc/questions/A2332` item 1, `doc/adr/7029`).
//!
//! ISO 19005-2 section 6.1.2 admits a header of `%PDF-1.0` to `%PDF-1.7`, so a PDF 2.0 source is
//! written under a PDF 1.7 header, and ISO 32000-2 section 14.13's `/AF` and Table 43's
//! `/AFRelationship` are keys ISO 32000-1 does not define. The owner's answer keeps them byte for
//! byte, under the loss `associated-file-relationship` the operator grants, stated in the report
//! and the output's `xmpMM:History`; without the grant the header row stays unauthorised.

use super::*;

/// The header row, which takes the loss.
const HEADER: &str = "file-structure/file-header";

/// A PDF 2.0 source conforming to PDF/A-2b in every other respect, whose catalog names one
/// associated file: object 6, a file specification whose `/AFRelationship` is `/Source`.
///
/// The specification holds no embedded file stream, so that ISO 19005-2 section 6.8's question of
/// what the embedded file is never arises; `/AF` and `/AFRelationship` are what is tested.
fn a_pdf_2_0_source() -> Vec<u8> {
    Conforming {
        header: Some("%PDF-2.0"),
        catalog: "/AF [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Filespec /F (source.txt) /UF (source.txt) /AFRelationship /Source >>"
                .to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build()
}

/// The source converted to PDF/A-2b with `authorised`.
fn converted(authorised: Authorisations) -> (Converted, Option<Vec<u8>>) {
    convert(&a_pdf_2_0_source(), Target::Two(Level::B), authorised)
}

#[test]
fn without_the_grant_the_header_names_the_loss_and_nothing_is_written() {
    let (report, output) = converted(Authorisations::default());
    assert!(output.is_none(), "an ungranted loss writes nothing");
    let Decision::Unauthorised { losses, .. } = decision(&report, HEADER) else {
        panic!("the header asks the loss: {:?}", decision(&report, HEADER));
    };
    assert_eq!(losses, Losses::one(Loss::AssociatedFileRelationship));
}

#[test]
fn with_the_grant_the_keys_are_kept_and_the_loss_is_stated() {
    let (report, output) = converted(Authorisations {
        associated_file_relationship: true,
        unselected_appearance: false,
        cid_to_gid_map_as_read: false,
        unshown_codes_re_split: false,
        refused_map_as_drawn: false,
        ..Authorisations::default()
    });
    let output = output.expect("the granted loss writes the file");
    assert!(
        output.starts_with(b"%PDF-1.7"),
        "ISO 19005-2 section 6.1.2's header"
    );
    assert!(
        matches!(
            decision(&report, HEADER),
            Decision::Authorised { losses, .. } if losses == Losses::one(Loss::AssociatedFileRelationship)
        ),
        "{:?}",
        decision(&report, HEADER)
    );

    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms
    );
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("the output opens");
    let catalog = held.catalog().expect("the catalog");
    let associated = held.get_key(&catalog, "AF");
    let specification = associated
        .as_array()
        .and_then(|entries| entries.first())
        .map(|entry| held.resolve(entry))
        .and_then(|object| object.as_dict().cloned())
        .expect("the catalog's /AF and its file specification are kept");
    assert!(
        held.get_key(&specification, "AFRelationship")
            .as_name()
            .is_some_and(|name| *name == "Source"),
        "the relationship is kept byte for byte"
    );

    let packet = the_packet_of(&held);
    assert!(
        packet.contains("associated-file-relationship"),
        "xmpMM:History names the loss: {packet}"
    );
}

#[test]
fn the_profile_key_takes_discard_and_refuses_append_statement() {
    let granted = pdf_archive_convert::Configuration::read(
        "[profile]\nassociated-file-relationship = \"discard\"\n",
        Target::Two(Level::B),
    )
    .expect("discard takes the loss");
    assert!(
        granted
            .authorisations(Target::Two(Level::B))
            .associated_file_relationship
    );

    let error = pdf_archive_convert::Configuration::read(
        "[profile]\nassociated-file-relationship = \"append-statement\"\n",
        Target::Two(Level::B),
    )
    .expect_err("no appended page states an associated file");
    assert!(error.to_string().contains("doc/adr/7029"), "{error}");
}
