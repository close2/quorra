//! An attached file whose type nobody stated and the profile's own table does not name (ADR 11616).

use super::*;

const TARGET: Target = Target::Four(Flavour::F);

const ROW: &str = "embedded-files/associated-file-media-type";

/// The plan of the shipped profile `name`.
fn shipped(name: &str) -> ArchivePlan {
    let profile = pdf_archive_convert::profiles::SHIPPED
        .iter()
        .find(|profile| profile.name == name)
        .expect("it is shipped");
    plan_from(profile.text, TARGET)
}

/// A page with two attached files: `rows.csv` stating no type, and `letter.docx` whose stream states `subtype`.
fn two_files(subtype: &str) -> Vec<u8> {
    let file = |name: &str, at: u32| {
        format!(
            "<< /Type /Filespec /F ({name}) /UF ({name}) /AFRelationship /Data /EF << /F {at} 0 R /UF {at} 0 R >> >>"
        )
    };
    Conforming {
        catalog: "/AF [6 0 R 7 0 R] /Names << /EmbeddedFiles << /Names [(a) 6 0 R (b) 7 0 R] >> >>"
            .to_owned(),
        objects: vec![file("rows.csv", 8), file("letter.docx", 9)],
        binary_objects: vec![
            stream(
                "/Type /EmbeddedFile /Params << /ModDate (D:20260101000000Z) >>",
                b"a,b",
            ),
            stream(
                &format!(
                    "/Type /EmbeddedFile {subtype} /Params << /ModDate (D:20260101000000Z) >>"
                ),
                b"PK-and-more",
            ),
        ],
        ..Conforming::default()
    }
    .build()
}

/// The type the stream of each attached file states, in the order of the catalog's `/AF`.
fn types(output: Vec<u8>) -> Vec<String> {
    let document = Document::open(output).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let files = document.get_key(&catalog, "AF");
    files
        .as_array()
        .expect("an array")
        .iter()
        .map(|file| {
            let file = document.resolve(file);
            let held = document.get_key(file.as_dict().expect("a specification"), "EF");
            let held = document.get_key(held.as_dict().expect("its files"), "F");
            let held = held.as_stream().expect("a stream");
            let stated = document.get_key(&held.dict, "Subtype");
            String::from_utf8_lossy(stated.as_name().expect("a name").as_bytes()).into_owned()
        })
        .collect()
}

#[test]
fn a_type_nobody_stated_is_the_general_one_beside_the_types_the_table_names() {
    // ISO 32000-2 §14.13.2: "If the MIME type is not known, the value " application/octet-stream "
    // shall be used."
    for profile in ["state-every-loss", "no-data-loss", "keep-everything"] {
        let (report, output) = convert_with_plan(&two_files(""), &shipped(profile));
        let output =
            output.unwrap_or_else(|| panic!("{profile}: {}", conversion(&report).render()));
        assert_eq!(holds(&output, TARGET).verdict(), Verdict::Conforms);
        assert!(matches!(
            decision(&report, ROW),
            Decision::Configured {
                rewrite: Rewrite::SuppliedMediaType,
                ..
            }
        ));
        for_verapdf(&format!("unstated-type-{profile}-4f.pdf"), &output);
        assert_eq!(types(output), ["text/csv", "application/octet-stream"]);
    }
}

#[test]
fn a_word_that_is_no_type_is_named_where_the_general_one_replaces_it() {
    let (report, output) =
        convert_with_plan(&two_files("/Subtype /docx"), &shipped("no-data-loss"));
    let output = output.expect("a file");
    assert_eq!(holds(&output, TARGET).verdict(), Verdict::Conforms);
    let said = "letter.docx, whose Subtype read /docx, which is no media type";
    assert!(
        conversion(&report)
            .supplied
            .iter()
            .any(|fact| fact.subject == said && fact.value == "application/octet-stream")
    );
    let held = Document::open(output.clone()).expect("it opens");
    assert!(the_packet_of(&held).contains(said));
    assert_eq!(types(output), ["text/csv", "application/octet-stream"]);
}

#[test]
fn a_type_the_file_states_is_never_written_over_by_the_general_one() {
    let (_, output) = convert_with_plan(
        &two_files("/Subtype /application#2Fmsword"),
        &shipped("keep-everything"),
    );
    assert_eq!(
        types(output.expect("a file")),
        ["text/csv", "application/msword"]
    );
}

#[test]
fn a_table_told_to_stop_still_refuses_the_file_it_does_not_name() {
    let text = format!(
        "[site.\"{ROW}\"]\nremedy = \"supply\"\nmedia-types = {{ \".csv\" = \"text/csv\" }}\nunlisted = \"stop\"\n"
    );
    let (report, output) = convert_with_plan(&two_files(""), &plan_from(&text, TARGET));
    assert!(output.is_none());
    assert!(matches!(decision(&report, ROW), Decision::Refused(_)));
}
