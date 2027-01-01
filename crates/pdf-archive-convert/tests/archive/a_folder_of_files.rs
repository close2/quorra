//! A document that is a folder of files (ISO 32000-2 §12.3.5): its files are kept by the steps the rows for
//! embedded files name, and the folder itself is said (ADR 11617).

use super::*;

const TWO_B: Target = Target::Two(Level::B);

/// A structure tree and the claim that it describes the page; [`folder`] numbers the tree.
const TAGGED: &str = "/MarkInfo << /Marked true >> /StructTreeRoot TREE 0 R";

/// The plan of the shipped profile `name`, what it says for the document as a whole included.
pub(super) fn shipped(name: &str, target: Target) -> ArchivePlan {
    let profile = pdf_archive_convert::profiles::SHIPPED
        .iter()
        .find(|profile| profile.name == name)
        .expect("it is shipped");
    let config = pdf_archive_convert::Configuration::read(profile.text, target).expect("it reads");
    ArchivePlan {
        authorised: config.everywhere(),
        ..plan_from(profile.text, target)
    }
}

/// The profile `name` with the key taken out that converts an attached PDF and keeps it a file, so that
/// every attached PDF is laid out as pages.
fn laying_out(name: &str, target: Target) -> ArchivePlan {
    let text = pdf_archive_convert::profiles::named(name)
        .expect("a shipped profile")
        .text;
    let without: String = text
        .lines()
        .filter(|line| !line.starts_with("attached-pdf"))
        .flat_map(|line| [line, "\n"])
        .collect();
    assert!(without.len() < text.len(), "{name} states the key");
    let config = pdf_archive_convert::Configuration::read(&without, target).expect("it reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(&without, target)
    }
}

/// [`stream`] stating the length of `data` beside `entries`.
pub(super) fn sized(entries: &str, data: &[u8]) -> Vec<u8> {
    stream(&format!("{entries} /Length {}", data.len()), data)
}

/// A PDF of one page that is no PDF/A-1 or PDF/A-2, the parts ISO 19005-2 section 6.8 admits.
fn plain_pdf() -> Vec<u8> {
    Conforming::default().build()
}

/// A folder of `files`, each in the folder `Bids/2024`, with a field `Sender`; `catalog` stands beside it.
fn folder(target: Target, catalog: &str, files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let base = if target == TWO_B {
        Conforming::part_two()
    } else {
        Conforming::default()
    };
    let count = u32::try_from(files.len()).expect("few files");
    let mut names = String::new();
    let mut objects = Vec::new();
    for (index, (name, _)) in files.iter().enumerate() {
        let at = u32::try_from(index).expect("few files");
        let _ = write!(names, "(<2>{name}) {} 0 R ", at.saturating_add(6));
        let held = at.saturating_add(count).saturating_add(9);
        objects.push(format!(
            "<< /Type /Filespec /F ({name}) /UF ({name}) /AFRelationship /Data \
             /CI << /from (Ms Green) >> /EF << /F {held} 0 R /UF {held} 0 R >> >>"
        ));
    }
    let (folders, child, tree) = (
        count.saturating_add(6),
        count.saturating_add(7),
        count.saturating_add(8),
    );
    objects.push(format!(
        "<< /Type /Folder /ID 0 /Name (Bids) /Child {child} 0 R >>"
    ));
    objects.push(format!(
        "<< /Type /Folder /ID 2 /Name (2024) /Parent {folders} 0 R >>"
    ));
    objects.push("<< /Type /StructTreeRoot >>".to_owned());
    let catalog = catalog.replace("TREE", &tree.to_string());
    let binary_objects = files
        .iter()
        .map(|(_, bytes)| {
            sized(
                "/Type /EmbeddedFile /Subtype /application#2Foctet-stream \
                 /Params << /ModDate (D:20260101000000Z) >>",
                bytes,
            )
        })
        .collect();
    Conforming {
        catalog: format!(
            "{catalog} /Names << /EmbeddedFiles << /Names [{names}] >> >> /Collection << /Type /Collection \
             /Schema << /from << /Subtype /S /N (Sender) >> >> /Folders {folders} 0 R >>"
        ),
        objects,
        binary_objects,
        ..base
    }
    .build()
}

/// Whether the output is a folder of files still.
fn is_a_folder(output: &[u8]) -> bool {
    let document = Document::open(output.to_vec()).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    catalog.get("Collection").is_some()
}

fn pages(output: &[u8]) -> usize {
    pdf_model::Pages::new(&Document::open(output.to_vec()).expect("it opens")).len()
}

/// What the pages from `first`, counted from nought, say.
pub(super) fn the_text_from(output: &[u8], first: usize) -> String {
    let document = Document::open(output.to_vec()).expect("it opens");
    let all = pdf_model::Pages::new(&document);
    (first..all.len())
        .filter_map(|index| all.get(index))
        .map(|page| pdf_model::interpret(&document, &page).text)
        .collect()
}

#[test]
fn a_folder_whose_files_all_leave_opens_as_its_pages_and_is_named() {
    let files = [
        ("offer.pdf", plain_pdf()),
        ("plan.docx", b"PK\x03\x04\x00\xff\x00".to_vec()),
    ];
    for (name, tagged) in [("untagged", ""), ("tagged", TAGGED)] {
        let source = folder(TWO_B, tagged, &files);
        let (report, output) = convert_with_plan(&source, &laying_out("at-least-a-scan", TWO_B));
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
        for_verapdf(&format!("folder-{name}-2b.pdf"), &output);
        let said = conversion(&report).collection.clone().expect("it is named");
        assert!(
            said.contains("a folder of 2 file(s)")
                && said.contains(
                    "0 stay files in it, 1 are set as appended pages and 1 are not in this archive"
                )
                && said.contains("plan.docx (in the folder Bids/2024, Sender: Ms Green)")
                && said.contains("no file is left in it"),
            "{said}"
        );
        assert!(conversion(&report).render().contains(&said));
        let document = Document::open(output.clone()).expect("it opens");
        assert!(the_packet_of(&document).contains("a folder of 2 file(s)"));
        assert!(!is_a_folder(&output));
        // The cover and the page of the PDF it held.
        assert_eq!(pages(&output), 2);
        assert_eq!(
            conversion(&report)
                .losses()
                .contains(Loss::TaggingOfPreservedMarks),
            name == "tagged"
        );
    }
}

#[test]
fn a_file_s_pages_outside_the_tree_are_stated_on_the_page_of_losses() {
    let source = folder(TWO_B, TAGGED, &[("offer.pdf", plain_pdf())]);
    let (report, output) = convert_with_plan(&source, &laying_out("state-every-loss", TWO_B));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    for_verapdf("folder-tagged-stated-2b.pdf", &output);
    // The cover, the file's page and the losses after them.
    assert!(pages(&output) >= 3);
    let text = the_text_from(&output, 2);
    assert!(text.contains("offer.pdf"), "{text}");
}

#[test]
fn a_profile_that_keeps_every_tag_still_stops_at_a_file_of_a_tagged_folder() {
    let source = folder(TWO_B, TAGGED, &[("offer.pdf", plain_pdf())]);
    let (_, output) = convert_with_plan(&source, &laying_out("no-data-loss", TWO_B));
    assert!(output.is_none());
}

#[test]
fn a_folder_that_keeps_a_file_stays_a_folder() {
    let held = Conforming::part_two().build();
    let report = holds(&held, TWO_B);
    assert_eq!(report.verdict(), Verdict::Conforms, "{}", report.render());
    let source = folder(
        TWO_B,
        "",
        &[("archive.pdf", held), ("offer.pdf", plain_pdf())],
    );
    for_verapdf("source-folder.pdf", &source);
    let (report, output) = convert_with_plan(&source, &laying_out("at-least-a-scan", TWO_B));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
    for_verapdf("folder-with-one-file-2b.pdf", &output);
    assert!(is_a_folder(&output));
    let said = conversion(&report).collection.clone().expect("it is named");
    assert!(
        said.contains("1 stay files in it, 1 are set as appended pages"),
        "{said}"
    );
    assert!(!said.contains("no file is left"), "{said}");

    // PDF/A-4f holds a file of any kind, so the folder is as it was, and the report says what it is.
    let target = Target::Four(Flavour::F);
    let source = folder(target, "", &[("plan.docx", b"PK\x03\x04".to_vec())]);
    let (report, output) = convert_with_plan(&source, &shipped("no-data-loss", target));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    for_verapdf("folder-4f.pdf", &output);
    assert!(is_a_folder(&output));
    let said = conversion(&report).collection.clone().expect("it is named");
    assert!(said.contains("1 stay files in it"), "{said}");
}

#[test]
fn a_folder_of_pdfs_stays_a_folder_of_them_under_every_profile_that_lays_files_out() {
    // ADR 11651: each PDF is converted and stays in the folder, a tagged one's included, so nothing is
    // outside the tree and the profile that gives up no data converts it too.
    for name in [
        "as-shown",
        "at-least-a-scan",
        "state-every-loss",
        "no-data-loss",
    ] {
        for (tags, tagged) in [("untagged", ""), ("tagged", TAGGED)] {
            let source = folder(TWO_B, tagged, &[("offer.pdf", plain_pdf())]);
            let (report, output) = convert_with_plan(&source, &shipped(name, TWO_B));
            let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
            assert_eq!(holds(&output, TWO_B).verdict(), Verdict::Conforms);
            for_verapdf(&format!("folder-of-pdfs-{name}-{tags}-2b.pdf"), &output);
            assert!(is_a_folder(&output), "{name}, {tags}");
            let said = conversion(&report).collection.clone().expect("it is named");
            assert!(
                said.contains("1 stay files in it"),
                "{name}, {tags}: {said}"
            );
        }
    }
}
