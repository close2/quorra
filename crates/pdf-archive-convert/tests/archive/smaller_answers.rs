//! What a file keeps where the only fault was one small object: a text string with a byte that is no
//! character (ADR 11584), a packet in RDF the XMP standard does not present, an attached file whose
//! stated type is none, and a clip written straight into the annotation that played it (ADR 11589).
//! Each stood between a sound page and its archive.

use super::*;
use pdf_syntax::Object;

const PART_TWO: Target = Target::Two(Level::B);
const PART_FOUR: Target = Target::Four(Flavour::Plain);

/// The plan of the shipped profile `name`.
fn shipped(name: &str, target: Target) -> ArchivePlan {
    let profile = pdf_archive_convert::profiles::SHIPPED
        .iter()
        .find(|profile| profile.name == name)
        .expect("it is shipped");
    plan_from(profile.text, target)
}

/// `output`, which has to stand at `target` with its pages kept as pages.
fn kept(name: &str, target: Target, report: &Converted, output: Option<Vec<u8>>) -> Document {
    let output = output.unwrap_or_else(|| panic!("{name}: {}", conversion(report).render()));
    assert!(
        conversion(report).document_as_pictures.is_none(),
        "{name}: {}",
        conversion(report).render()
    );
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    for_verapdf(
        &format!("{name}-{}.pdf", target.to_string().replace('/', "-")),
        &output,
    );
    Document::open(output).expect("it opens")
}

/// A page with an outline of one entry titled `title`, a hexadecimal string.
fn titled(title: &str, part_two: bool) -> Vec<u8> {
    let base = if part_two {
        Conforming::part_two()
    } else {
        Conforming::default()
    };
    Conforming {
        catalog: "/Outlines 6 0 R".to_owned(),
        objects: vec![
            "<< /Type /Outlines /First 7 0 R /Last 7 0 R /Count 1 >>".to_owned(),
            format!("<< /Title <{title}> /Parent 6 0 R /Dest [3 0 R /Fit] >>"),
        ],
        ..base
    }
    .build()
}

/// The one outline entry's title, as written.
fn title(document: &Document) -> Vec<u8> {
    let catalog = document.catalog().expect("a catalog");
    let outlines = document.get_key(&catalog, "Outlines");
    let first = document.get_key(outlines.as_dict().expect("an outline"), "First");
    match document.get_key(first.as_dict().expect("an entry"), "Title") {
        Object::String(title) => title.to_vec(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn zero_bytes_after_a_title_go_and_nothing_is_lost() {
    // ISO 32000-2 Annex D.3: PDFDocEncoding defines no character for byte 0.
    for target in [PART_TWO, PART_FOUR] {
        let source = titled("4F6E650000", target == PART_TWO);
        let (report, output) = convert(&source, target, Authorisations::default());
        let said = conversion(&report).text_strings_restated.join("\n");
        assert!(said.contains("the 2 zero byte(s) at its end"), "{said}");
        let document = kept("title-with-zeros", target, &report, output);
        assert_eq!(title(&document), b"One");
    }
}

#[test]
fn a_byte_that_is_no_character_goes_at_the_loss_of_damaged_data() {
    // ISO 32000-2 Annex D.3: byte 0x7F is undefined in PDFDocEncoding.
    let source = titled("4F7F6E65", true);
    let (_, output) = convert(&source, PART_TWO, Authorisations::default());
    assert!(output.is_none(), "an unauthorised loss writes no file");
    let granted = Authorisations {
        damaged_data_as_decoded: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, PART_TWO, granted);
    let document = kept("title-with-a-lost-byte", PART_TWO, &report, output);
    assert_eq!(title(&document), b"One");
    assert!(the_packet_of(&document).contains("damaged-data-as-decoded"));
}

#[test]
fn a_type_that_is_no_media_type_is_written_as_the_unknown_one_at_its_loss() {
    // ISO 32000-2 §14.13.2 names application/octet-stream for a type that is not known.
    let source = Conforming {
        catalog: "/AF [6 0 R] /Names << /EmbeddedFiles << /Names [(a.txt) 6 0 R] >> >>".to_owned(),
        objects: vec![
            "<< /Type /Filespec /F (a.txt) /UF (a.txt) /EF << /F 7 0 R /UF 7 0 R >> \
             /AFRelationship /Data >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            "/Type /EmbeddedFile /Subtype /plain /Params << /ModDate (D:20260101000000Z) >>",
            b"words",
        )],
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::F);
    let row = "embedded-files/associated-file-media-type";
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none());
    assert!(matches!(
        decision(&report, row),
        Decision::Unauthorised { losses, .. } if losses == Losses::one(Loss::DamagedDataAsDecoded)
    ));
    let granted = Authorisations {
        damaged_data_as_decoded: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, granted);
    assert!(matches!(
        decision(&report, row),
        Decision::Authorised { .. }
    ));
    let written = output.clone().expect("a file");
    kept("type-that-is-none", target, &report, output);
    // The shipped profiles that take the loss take it at the row itself.
    let (report, output) = convert_with_plan(
        &source,
        &shipped("at-least-a-scan", Target::Four(Flavour::Plain)),
    );
    assert!(output.is_some(), "{}", conversion(&report).render());
    assert!(conversion(&report).document_as_pictures.is_none());
    assert!(
        written
            .windows(b"octet-stream".len())
            .any(|window| window == b"octet-stream")
    );
}

#[test]
fn a_packet_in_rdf_the_standard_does_not_present_gives_way_to_a_fresh_one() {
    // ISO 16684-1 clause 7.4: the children of rdf:RDF are rdf:Description elements.
    let packet = "<?xpacket begin='\u{feff}' id='W5M0MpCehiHzreSzNTczkc9d'?>\
        <rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\
        <rdf:Description rdf:about='' xmlns:pdf='http://ns.adobe.com/pdf/1.3/' \
        pdf:Producer='Press'/><dc:creator xmlns:dc='http://purl.org/dc/elements/1.1/'/>\
        </rdf:RDF><?xpacket end='r'?>";
    for target in [PART_TWO, PART_FOUR] {
        let base = if target == PART_TWO {
            Conforming::part_two()
        } else {
            Conforming::default()
        };
        let source = Conforming {
            metadata: Packet::Stated(packet.to_owned()),
            ..base
        }
        .build();
        let (_, output) = convert(&source, target, Authorisations::default());
        assert!(output.is_none(), "an unauthorised loss writes no file");
        let (report, output) = convert_with_plan(&source, &shipped("as-shown", target));
        kept("packet-in-other-rdf", target, &report, output);
    }
}

#[test]
fn a_clip_written_in_the_annotation_that_played_it_leaves_with_it() {
    // ISO 19005-2 section 6.3.1 admits no Screen annotation, and section 6.8 no file that is not
    // itself PDF/A; the specification here is no object of its own.
    let clip = "<< /Type /Annot /Subtype /Screen /Rect [20 30 40 60] /F 4 /AP << /N 7 0 R >> \
        /A << /S /Rendition /OP 0 /AN 6 0 R /R << /S /MR /C << /S /MCD /CT (video/mp4) \
        /D << /Type /Filespec /F (clip.mp4) /UF (clip.mp4) /EF << /F 8 0 R >> >> >> >> >> >>";
    for target in [PART_TWO, PART_FOUR] {
        let base = if target == PART_TWO {
            Conforming::part_two()
        } else {
            Conforming::default()
        };
        let source = Conforming {
            page: "/Annots [6 0 R]".to_owned(),
            objects: vec![clip.to_owned()],
            binary_objects: vec![
                stream(
                    "/Type /XObject /Subtype /Form /BBox [0 0 20 30]",
                    b"0 0 20 30 re f\n",
                ),
                stream(
                    "/Type /EmbeddedFile /Subtype /video#2Fmp4",
                    b"\0\0\0\x18ftyp",
                ),
            ],
            ..base
        }
        .build();
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        kept("clip-in-its-annotation", target, &report, output);
        assert!(conversion(&report).render().contains("clip.mp4"));
    }
}
