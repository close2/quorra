//! A machine's face the archive restates is renamed as this program's own, and one it embeds at
//! its own advances goes in unmodified (ADR 5517, ADR 5493's construction, ADR 2773's route).
//!
//! The archive embeds the face the window drew a font from where its `OS/2` `fsType` admits
//! embedding (ADR 2773). Where the file's widths are not the face's, the program is modified:
//! scaled, its advances restated to the file's (ISO 19005-2 section 6.2.11.5). A modified copy of
//! a face keeps none of the identity its licence may reserve, and no record a face carries says
//! which names those are, so every identity record is this program's (`modified_name::own`).
//!
//! Its own binary because it turns the machine's fonts off for the whole process —
//! `pdf_font::substitute::no_machine_fonts` cannot be undone — and hands the window its faces
//! through `pdf_font::provider`'s port. So the faces are the repository's synthetic fixtures
//! (`crates/pdf-model/tests/fixtures/opentype-selection`), and nothing here depends on which faces
//! this machine has:
//!
//! - a sans-serif request is answered with the `glyf` fixture, `fsType` 0x0004 (preview and print);
//! - a serif request with the OpenType `CFF ` fixture, `fsType` 0x0004;
//! - a fixed-pitch request with the `glyf` fixture restated to `fsType` 0x0002 (restricted).

#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "a test's failure is its purpose, and these helpers run outside #[test] bodies \
              where `allow-panic-in-tests` does not reach; the fixtures' offsets are their own"
)]

use std::fmt::Write as _;
use std::sync::Once;

use pdf_archive::{Level, Target};
use pdf_archive_convert::Converted;
use pdf_archive_convert::{
    ArchivePlan, Authorisations, Decision, FaceAuthority, FormAnswers, Loss, Losses,
};
use pdf_syntax::{Document, Limits};
use pdf_transform::tool::ToolOutputs;
use pdf_transform::{Budget, MemorySinks, Policy, Source};

/// The `glyf` fixture: `.notdef`, `A` and `B`, each advanced 500 of 1 000 units, every identity
/// record `AuditGlyf`.
const GLYF: &[u8] = include_bytes!("../../pdf-model/tests/fixtures/opentype-selection/glyf.ttf");

/// The OpenType `CFF ` fixture, name-keyed, `A` and `B` advanced 500, every identity `AuditCFF`,
/// in its `name` table and in its `CFF ` table's Name INDEX, `FullName` and `FamilyName`.
const CFF: &[u8] = include_bytes!("../../pdf-model/tests/fixtures/opentype-selection/cff.otf");

/// The `glyf` fixture with its `OS/2` `fsType` restated as restricted-licence embedding (bit 1),
/// its checksums left as they were: the permission is read from the field, and the face is drawn.
fn restricted() -> Vec<u8> {
    let mut face = GLYF.to_vec();
    let count = usize::from(u16::from_be_bytes([face[4], face[5]]));
    let os2 = (0..count)
        .map(|record| 12 + 16 * record)
        .find(|&record| &face[record..record + 4] == b"OS/2")
        .map(|record| {
            usize::try_from(u32::from_be_bytes([
                face[record + 8],
                face[record + 9],
                face[record + 10],
                face[record + 11],
            ]))
            .expect("an offset")
        })
        .expect("the fixture's OS/2 table");
    // `fsType` is the `OS/2` table's fifth field, at byte 8.
    face[os2 + 8..os2 + 10].copy_from_slice(&0x0002_u16.to_be_bytes());
    face
}

/// The port's answer: one fixture face per generic family the request names.
fn ask(request: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let (request, _, skip) = pdf_font::provider::decode_request(request)?;
    if skip > 0 {
        return None;
    }
    let (name, face) = match request.family {
        pdf_font::substitute::Family::SansSerif => ("AuditGlyf", GLYF.to_vec()),
        pdf_font::substitute::Family::Serif => ("AuditCFF", CFF.to_vec()),
        pdf_font::substitute::Family::Monospace => ("AuditRestricted", restricted()),
        _ => return None,
    };
    Some((pdf_font::provider::encode_identity(name), face))
}

/// Turns the machine's fonts off and arms the port, once for the process.
fn faces_from_the_fixtures() {
    static ARMED: Once = Once::new();
    ARMED.call_once(|| {
        pdf_font::substitute::no_machine_fonts();
        pdf_font::provider::faces_come_from(ask);
    });
}

/// A page showing `AB` in an unembedded simple font of `subtype` named `base_font`, object 6,
/// described without a program by `flags` (Table 121: 1 fixed pitch, 2 serif, 32 nonsymbolic) and
/// stating `width` for both codes. The colour is a `CalGray` space, so no output intent is asked.
fn a_page(subtype: &str, base_font: &str, flags: u32, width: u32) -> Vec<u8> {
    a_page_showing(
        "AB",
        &format!(
            "/Type /Font /Subtype /{subtype} /BaseFont /{base_font} /FirstChar 65 /LastChar 66 \
             /Widths [{width} {width}] /FontDescriptor 7 0 R /Encoding /WinAnsiEncoding"
        ),
        (base_font, flags),
    )
}

/// [`a_page`] showing `text` in a font whose dictionary holds `entries`, its descriptor naming
/// `base_font` and stating `flags`.
fn a_page_showing(text: &str, entries: &str, (base_font, flags): (&str, u32)) -> Vec<u8> {
    let content = format!("/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td ({text}) Tj ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Resources << \
         /Font << /F1 6 0 R >> /ColorSpace << /CS0 5 0 R >> >> >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "[/CalGray << /WhitePoint [0.9505 1.0 1.089] >>]".to_owned(),
        format!("<< {entries} >>"),
        format!(
            "<< /Type /FontDescriptor /FontName /{base_font} /Flags {flags} /FontBBox \
             [0 0 1000 1000] /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 >>"
        ),
    ];
    let mut out = String::from("%PDF-1.7\n%\u{e2}\u{e3}\u{cf}\u{d3}\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index + 1);
    }
    let xref_at = out.len();
    let size = objects.len() + 1;
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<00112233445566778899aabbccddeeff> \
         <00112233445566778899aabbccddeeff>] >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// The document converted to `target` with `authorised`: the report and the file, where written.
fn convert(
    bytes: &[u8],
    target: Target,
    authorised: Authorisations,
) -> (Converted, Option<Vec<u8>>) {
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        &ArchivePlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            target,
            authorised,
            profile: None,
            press: None,
            substitute_fonts: true,
            supplied_fonts: std::collections::BTreeMap::new(),
            cjk_pack: None,
            lgc_pack: None,
            departures: Vec::new(),
            claim_conformance: false,
            forms: FormAnswers::default(),
            derivations: Vec::new(),
            supplies: Vec::new(),
            preservations: Vec::new(),
            annotation_flags: None,
            stopped: pdf_archive_convert::SiteAnswers::default(),
            resolutions: Vec::new(),
            tool_outputs: ToolOutputs::new(),
            external_data: std::collections::BTreeMap::new(),
            clock: pdf_archive_convert::Clock::System,
        },
        &[&Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the conversion applies");
    (report, sinks.into_outputs().pop().map(|(_, bytes)| bytes))
}

/// The file written, or the refusals that stopped it, by name.
fn written(report: &Converted, output: Option<Vec<u8>>) -> Vec<u8> {
    output.unwrap_or_else(|| {
        let refused: Vec<String> = report
            .conversion
            .decided
            .iter()
            .filter_map(|decided| match &decided.decision {
                Decision::Refused(because) => {
                    Some(format!("{}: {}", decided.requirement, because.sentence()))
                }
                _ => None,
            })
            .collect();
        panic!("the document did not convert: {refused:#?}")
    })
}

/// The one font the conversion substituted, as its report states it.
fn substituted(report: &Converted) -> pdf_archive_convert::SubstitutedFont {
    report
        .conversion
        .substituted
        .first()
        .cloned()
        .unwrap_or_else(|| panic!("no font substituted: {:#?}", report.conversion))
}

/// The font the page selects as `/F1`, found through the page tree: the writer may renumber.
fn the_font(document: &Document) -> pdf_syntax::Dictionary {
    let step = |dict: &pdf_syntax::Dictionary, key: &str| {
        let value = document.get_key(dict, key);
        document
            .resolve(&value)
            .as_dict()
            .cloned()
            .unwrap_or_else(|| panic!("/{key} is a dictionary"))
    };
    let catalog = document.catalog().expect("a catalog");
    let pages = step(&catalog, "Pages");
    let kids = document.get_key(&pages, "Kids");
    let first = document
        .resolve(&kids)
        .as_array()
        .and_then(|kids| kids.first().cloned())
        .expect("a page");
    let page = document.resolve(&first).as_dict().cloned().expect("a page");
    step(&step(&step(&page, "Resources"), "Font"), "F1")
}

/// The program the page's font's descriptor embeds, decoded, and the key it is embedded under.
fn embedded(bytes: &[u8]) -> (String, Vec<u8>) {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = the_font(&document);
    let descriptor = document.get_key(&font, "FontDescriptor");
    let descriptor = document
        .resolve(&descriptor)
        .as_dict()
        .cloned()
        .expect("a descriptor");
    for key in ["FontFile2", "FontFile3", "FontFile"] {
        let stream = document.get_key(&descriptor, key);
        if let Some(stream) = document.resolve(&stream).as_stream() {
            let data = document.decoded_stream_data(stream).expect("it decodes");
            return (key.to_owned(), data.to_vec());
        }
    }
    panic!("no program is embedded")
}

/// Whether `program` states `name` anywhere, as ASCII or as UTF-16BE: the encodings a `name`
/// record and a `CFF ` string state it in.
fn states(program: &[u8], name: &str) -> bool {
    let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_be_bytes).collect();
    [name.as_bytes(), wide.as_slice()].iter().any(|needle| {
        program
            .windows(needle.len())
            .any(|window| window == *needle)
    })
}

/// Every identity record of an `sfnt`'s `name` table, as text: the family, unique, full,
/// PostScript and typographic family names. The records are what a reader reads; the rename
/// appends its own strings and leaves no record pointing at the old ones.
fn identities(program: &[u8]) -> Vec<String> {
    use skrifa::MetadataProvider as _;
    use skrifa::string::StringId;
    let face = skrifa::FontRef::new(program).expect("an sfnt");
    [
        StringId::FAMILY_NAME,
        StringId::UNIQUE_ID,
        StringId::FULL_NAME,
        StringId::POSTSCRIPT_NAME,
        StringId::TYPOGRAPHIC_FAMILY_NAME,
    ]
    .into_iter()
    .flat_map(|id| {
        face.localized_strings(id)
            .map(|string| string.to_string())
            .collect::<Vec<_>>()
    })
    .collect()
}

/// The bytes of an `sfnt`'s `CFF ` table.
fn cff_table(program: &[u8]) -> Vec<u8> {
    let face = skrifa::FontRef::new(program).expect("an sfnt");
    face.table_data(skrifa::Tag::new(b"CFF "))
        .expect("a CFF table")
        .as_bytes()
        .to_vec()
}

/// PDF/A-2b, every loss withheld.
const TWO_B: Target = Target::Two(Level::B);

#[test]
fn a_machines_glyf_face_restated_to_the_files_widths_names_no_face() {
    faces_from_the_fixtures();
    let (report, output) = convert(
        &a_page("TrueType", "AuditSans", 32, 400),
        TWO_B,
        Authorisations::default(),
    );
    let output = written(&report, output);
    let font = substituted(&report);
    assert_eq!(
        (font.authority, font.losses),
        (FaceAuthority::Machine, Losses::default())
    );
    let (key, program) = embedded(&output);
    assert_eq!(key, "FontFile2");
    let names = identities(&program);
    assert_ne!(names, [] as [String; 0], "the copy states its identity");
    assert!(
        names.iter().all(|name| name == "QuorraText"),
        "a modified copy keeps none of its face's identity: {names:?}"
    );
    let style: Vec<String> = {
        use skrifa::MetadataProvider as _;
        skrifa::FontRef::new(&program)
            .expect("an sfnt")
            .localized_strings(skrifa::string::StringId::SUBFAMILY_NAME)
            .map(|string| string.to_string())
            .collect()
    };
    assert!(
        !style.is_empty() && style.iter().all(|name| name == "Regular"),
        "the subfamily names a style, not a face, and stays: {style:?}"
    );
}

#[test]
fn a_machines_cff_face_restated_names_no_face_in_its_cff_table_either() {
    faces_from_the_fixtures();
    let (report, output) = convert(
        &a_page("Type1", "AuditSerif", 34, 400),
        TWO_B,
        Authorisations::default(),
    );
    let output = written(&report, output);
    let font = substituted(&report);
    assert_eq!(
        (font.authority, font.losses),
        (FaceAuthority::Machine, Losses::default())
    );
    let (key, program) = embedded(&output);
    assert_eq!(key, "FontFile3");
    let names = identities(&program);
    assert!(names.iter().all(|name| name == "QuorraText"), "{names:?}");
    let cff = cff_table(&program);
    assert!(
        !states(&cff, "AuditCFF"),
        "the CFF table's Name INDEX, FullName and FamilyName name no face"
    );
}

/// ADR 5517's first decision renames a modified copy on every route the archive writes one, and a
/// face that agrees with every width is modified all the same by the glyph drawing nothing that a
/// code no route reaches is given (ADR 3493). The dictionary is a `TrueType` one restated as `Type1`,
/// which is where a face with `CFF ` outlines is given such a glyph.
#[test]
fn a_machines_cff_face_given_an_empty_glyph_at_its_own_widths_names_no_face() {
    faces_from_the_fixtures();
    let (report, output) = convert(
        &a_page_showing(
            "ABC",
            "/Type /Font /Subtype /TrueType /BaseFont /AuditSerif /FirstChar 65 /LastChar 67 \
             /Widths [500 500 500] /FontDescriptor 7 0 R /Encoding << /Type /Encoding \
             /BaseEncoding /WinAnsiEncoding /Differences [67 /noroutereachesthis] >>",
            ("AuditSerif", 34),
        ),
        TWO_B,
        Authorisations::default(),
    );
    let output = written(&report, output);
    assert_eq!(substituted(&report).authority, FaceAuthority::Machine);
    let (key, program) = embedded(&output);
    assert_eq!(key, "FontFile3");
    let names = identities(&program);
    assert_ne!(names, [] as [String; 0], "the copy states its identity");
    assert!(names.iter().all(|name| name == "QuorraText"), "{names:?}");
    assert!(
        !states(&cff_table(&program), "AuditCFF"),
        "the CFF table's Name INDEX, FullName and FamilyName name no face"
    );
}

#[test]
fn a_machines_face_at_its_own_widths_goes_in_unmodified_under_its_own_names() {
    faces_from_the_fixtures();
    let (report, output) = convert(
        &a_page("TrueType", "AuditSans", 32, 500),
        TWO_B,
        Authorisations::default(),
    );
    let output = written(&report, output);
    assert_eq!(substituted(&report).authority, FaceAuthority::Machine);
    let (key, program) = embedded(&output);
    assert_eq!(key, "FontFile2");
    assert_eq!(program, GLYF, "nothing was modified, so nothing is renamed");
}

#[test]
fn a_machines_face_whose_licence_forbids_embedding_is_the_loss_machine_face() {
    faces_from_the_fixtures();
    let source = a_page("TrueType", "AuditMono", 33, 400);
    let (report, output) = convert(&source, TWO_B, Authorisations::default());
    assert!(
        output.is_none(),
        "the loss is withheld, so nothing is written"
    );
    let embedded_decision = report
        .conversion
        .decided
        .iter()
        .find(|decided| decided.requirement == "fonts/font-programs-embedded")
        .map(|decided| decided.decision.clone())
        .expect("the font is not embedded");
    assert!(
        matches!(
            embedded_decision,
            Decision::Unauthorised { losses, .. } if losses == Losses::one(Loss::MachineFace)
        ),
        "the shipped face goes in for it, and that is the loss machine-face: {embedded_decision:?}"
    );
    let authorised = Authorisations {
        machine_face: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, TWO_B, authorised);
    let output = written(&report, output);
    let font = substituted(&report);
    assert_eq!(
        (font.authority, font.losses),
        (FaceAuthority::Shipped, Losses::one(Loss::MachineFace))
    );
    let (_, program) = embedded(&output);
    assert!(
        !states(&program, "AuditGlyf"),
        "the restricted face is not what is embedded"
    );
}
