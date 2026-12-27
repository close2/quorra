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
//! - a serif request with the OpenType `CFF ` fixture, `fsType` 0x0004, and an italic one with the
//!   `glyf` fixture whose `A` answers to Greek small beta alone, which may be embedded;
//! - a fixed-pitch request with the `glyf` fixture restated to `fsType` 0x0002 (restricted), and an
//!   italic one with the same whose `A` answers to Greek small beta alone.

#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "a test's failure is its purpose, and these helpers run outside #[test] bodies \
              where `allow-panic-in-tests` does not reach; the fixtures' offsets are their own"
)]

use std::fmt::Write as _;
use std::sync::{Arc, Once};

use pdf_archive::{Level, Target};
use pdf_archive_convert::Converted;
use pdf_archive_convert::{
    ArchivePlan, Authorisations, Decision, FaceAuthority, FormAnswers, LgcPack, Loss, Losses,
    MetricRoute, PackFiles,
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

/// [`restricted`], its one `cmap` segment restated from U+0041 and U+0042 to U+03B2, which reaches
/// glyph 1: a face that draws what no shipped face does and may not be embedded.
fn restricted_greek() -> Vec<u8> {
    greek(restricted())
}

/// `face`, one of the `glyf` fixture's, with that segment restated.
fn greek(mut face: Vec<u8>) -> Vec<u8> {
    // The format 4 subtable's `endCode`, `reservedPad`, `startCode` and `idDelta` (OpenType `cmap`).
    let stated: [u8; 12] = [
        0x00, 0x42, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x41, 0xFF, 0xFF, 0xFF, 0xC0,
    ];
    let found: Vec<usize> = face
        .windows(stated.len())
        .enumerate()
        .filter(|(_, window)| *window == stated)
        .map(|(at, _)| at)
        .collect();
    let [at] = found.as_slice() else {
        panic!("the fixture's one segment: {found:?}");
    };
    // 0x03B2 + 0xFC4F is 1 modulo 65 536.
    face[*at..at + stated.len()].copy_from_slice(&[
        0x03, 0xB2, 0xFF, 0xFF, 0x00, 0x00, 0x03, 0xB2, 0xFF, 0xFF, 0xFC, 0x4F,
    ]);
    face
}

/// [`GLYF`] with a `name` table of a version nobody has defined, so that its names cannot be read
/// nor made another's: it draws, and no modified copy of it may be written.
fn unnameable() -> Vec<u8> {
    let mut face = GLYF.to_vec();
    let count = usize::from(u16::from_be_bytes([face[4], face[5]]));
    let name = (0..count)
        .map(|record| 12 + 16 * record)
        .find(|&record| &face[record..record + 4] == b"name")
        .map(|record| {
            u32::from_be_bytes([0, face[record + 9], face[record + 10], face[record + 11]])
        })
        .map(|at| usize::try_from(at).expect("an offset"))
        .expect("the fixture's name table");
    // The version is the table's first field, and the OpenType specification has 0 and 1.
    face[name..name + 2].copy_from_slice(&0x7FFF_u16.to_be_bytes());
    face
}

/// The port's answer: one fixture face per generic family the request names.
fn ask(request: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let (request, _, skip) = pdf_font::provider::decode_request(request)?;
    if skip > 0 {
        return None;
    }
    let (name, face) = match request.family {
        pdf_font::substitute::Family::SansSerif if request.italic => {
            ("AuditGlyfUnnameable", unnameable())
        }
        pdf_font::substitute::Family::SansSerif => ("AuditGlyf", GLYF.to_vec()),
        pdf_font::substitute::Family::Serif if request.italic => {
            ("AuditGreek", greek(GLYF.to_vec()))
        }
        pdf_font::substitute::Family::Serif => ("AuditCFF", CFF.to_vec()),
        pdf_font::substitute::Family::Monospace if request.italic => {
            ("AuditRestrictedGreek", restricted_greek())
        }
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
fn a_page_showing(text: &str, entries: &str, described: (&str, u32)) -> Vec<u8> {
    a_page_of(&format!("({text}) Tj"), entries, described, "null")
}

/// [`a_page_showing`] with the operators `shown` after the first font is selected and `second` as
/// object 8, the font `/F2` where it is one.
fn a_page_of(shown: &str, entries: &str, (base_font, flags): (&str, u32), second: &str) -> Vec<u8> {
    let content = format!("/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td {shown} ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Resources << \
             /Font << /F1 6 0 R{} >> /ColorSpace << /CS0 5 0 R >> >> >>",
            if second.contains("/Type /Font") {
                " /F2 8 0 R"
            } else {
                ""
            }
        ),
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
        second.to_owned(),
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
    convert_with(bytes, &a_plan(target, authorised))
}

/// The plan of [`convert`].
fn a_plan(target: Target, authorised: Authorisations) -> ArchivePlan {
    ArchivePlan {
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
        source_modified: None,
        envelope: None,
    }
}

/// The document converted by `plan`.
fn convert_with(bytes: &[u8], plan: &ArchivePlan) -> (Converted, Option<Vec<u8>>) {
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        plan,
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
    // Which font, and which bar (`doc/questions/A2746`): in the report and in the file's history.
    let left = font.machine_face_left.as_ref().expect("the face left out");
    assert!(
        left.face.contains("restricted embedding") && left.why.contains("permits no embedding"),
        "{left:?}"
    );
    let recorded = report.conversion.recorded.clone().expect("a history");
    for said in [report.conversion.render(), recorded] {
        assert!(said.contains(&left.describe()), "{said}");
    }
    let (_, program) = embedded(&output);
    assert!(
        !states(&program, "AuditGlyf"),
        "the restricted face is not what is embedded"
    );
}

/// The losses of embedding another face than the one the window drew, all accepted: what
/// `at-least-a-scan` and `state-every-loss` answer at `fonts/font-programs-embedded`.
fn another_face_accepted() -> Authorisations {
    Authorisations {
        machine_face: true,
        substitute_stretch: true,
        ..Authorisations::default()
    }
}

/// `doc/questions/A2746`: the window's font goes in first under every profile that converts. ISO
/// 19005-2 section 6.2.11.4.1 asks for the program of every font shown; the one that shows what the
/// window showed is the one the window drew, so accepting the loss of its shapes does not cause it.
#[test]
fn a_profile_that_accepts_another_face_is_still_given_the_one_the_window_drew() {
    faces_from_the_fixtures();
    for (subtype, name, flags) in [("TrueType", "AuditSans", 32), ("Type1", "AuditSerif", 34)] {
        for width in [400, 500] {
            let source = a_page(subtype, name, flags, width);
            let (report, output) = convert(&source, TWO_B, another_face_accepted());
            let output = written(&report, output);
            let font = substituted(&report);
            assert_eq!(
                (font.authority, font.losses, font.machine_face_left),
                (FaceAuthority::Machine, Losses::default(), None),
                "{name} at {width}"
            );
            let (withheld, as_shown) = convert(&source, TWO_B, Authorisations::default());
            assert_eq!(
                embedded(&output),
                embedded(&written(&withheld, as_shown)),
                "{name} at {width}: the program a profile that accepts no loss is given"
            );
        }
    }
}

/// ADR 10019: a font that states no descriptor is given the machine's face the window drew it from,
/// with a descriptor measured off that face. ISO 32000-2 §9.6.2.1's Table 109 lets the entry be
/// missing for the standard 14 alone, and real files leave it out elsewhere.
#[test]
fn a_font_without_a_descriptor_is_given_the_face_the_window_drew() {
    faces_from_the_fixtures();
    for (subtype, name) in [("TrueType", "AuditSans"), ("Type1", "AuditSans")] {
        let source = a_page_showing(
            "AB",
            &format!(
                "/Type /Font /Subtype /{subtype} /BaseFont /{name} /FirstChar 65 /LastChar 66 \
                 /Widths [500 500] /Encoding /WinAnsiEncoding"
            ),
            (name, 32),
        );
        for authorised in [Authorisations::default(), another_face_accepted()] {
            let (report, output) = convert(&source, TWO_B, authorised);
            let output = written(&report, output);
            let font = substituted(&report);
            assert_eq!(
                (font.authority, font.losses, font.machine_face_left),
                (FaceAuthority::Machine, Losses::default(), None),
                "{subtype}"
            );
            let (_, program) = embedded(&output);
            assert!(
                states(&program, "AuditGlyf"),
                "{subtype}: the fixture's program"
            );
        }
    }
}

/// `doc/questions/A566`'s precondition: one embedding decision carries every loss it incurs. A font
/// whose machine's face may not be written and a Helvetica whose face goes in without its fitting
/// are both at one row, which names both losses and converts only once both are accepted.
#[test]
fn one_embedding_decision_names_every_loss_it_incurs() {
    faces_from_the_fixtures();
    let source = a_page_of(
        "(AB) Tj /F2 12 Tf 0 20 Td (H) Tj",
        "/Type /Font /Subtype /TrueType /BaseFont /AuditMono /FirstChar 65 /LastChar 66 /Widths \
         [500 500] /FontDescriptor 7 0 R /Encoding /WinAnsiEncoding",
        ("AuditMono", 33),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding /FirstChar \
         72 /LastChar 72 /Widths [721.9] >>",
    );
    let machine = Losses::one(Loss::MachineFace);
    let both = machine.with(Loss::SubstituteStretch);
    let decided = |report: &Converted| {
        report
            .conversion
            .decided
            .iter()
            .find(|decided| decided.requirement == "fonts/font-programs-embedded")
            .map(|decided| decided.decision.clone())
            .expect("the fonts are not embedded")
    };
    // Withheld, the fitting is written into the face (ADR 2769) and `machine-face` is the one loss
    // left; accepted, the face goes in unmodified and the decision names both.
    for (substitute_stretch, losses) in [(false, machine), (true, both)] {
        let partial = Authorisations {
            substitute_stretch,
            ..Authorisations::default()
        };
        let (report, output) = convert(&source, TWO_B, partial);
        assert!(output.is_none(), "{losses:?}");
        assert!(
            matches!(decided(&report), Decision::Unauthorised { losses: named, .. } if named == losses),
            "{:?}",
            decided(&report)
        );
    }
    let (report, output) = convert(&source, TWO_B, another_face_accepted());
    written(&report, output);
    assert!(
        matches!(decided(&report), Decision::Authorised { losses, .. } if losses == both),
        "{:?}",
        decided(&report)
    );
    let named: Vec<Losses> = report
        .conversion
        .substituted
        .iter()
        .map(|font| font.losses)
        .collect();
    assert_eq!(named, [machine, Losses::one(Loss::SubstituteStretch)]);
    let recorded = report.conversion.recorded.clone().unwrap_or_default();
    for loss in ["losing machine-face", "losing substitute-stretch"] {
        assert!(recorded.contains(loss), "{loss}: {recorded}");
    }
}

/// A pack reader whose every file holds the same bytes, none of them a pack program.
#[derive(Debug)]
struct NotThePack;

impl PackFiles for NotThePack {
    fn read(&self, _: &str) -> Option<Vec<u8>> {
        Some(b"a bare CFF, but not the program this tree's builder writes".to_vec())
    }
}

/// Where the machine's face may not be written and no shipped face draws the character, the refusal
/// names the pack that does (`doc/adr/2938`), and a file that is not the pack's program is not one.
#[test]
fn a_barred_face_whose_character_no_shipped_face_draws_names_the_pack() {
    faces_from_the_fixtures();
    let source = a_page_showing(
        "A",
        "/Type /Font /Subtype /Type1 /BaseFont /Courier-Oblique /FirstChar 65 /LastChar 65 /Widths \
         [600] /FontDescriptor 7 0 R /Encoding << /Type /Encoding /BaseEncoding /WinAnsiEncoding \
         /Differences [65 /beta] >>",
        ("Courier-Oblique", 97),
    );
    let refused = |pack: Option<LgcPack>| {
        let mut plan = a_plan(TWO_B, another_face_accepted());
        plan.lgc_pack = pack;
        let (report, output) = convert_with(&source, &plan);
        assert!(output.is_none(), "no file is written");
        report
            .conversion
            .decided
            .iter()
            .find_map(|decided| match &decided.decision {
                Decision::Refused(because) => Some(because.sentence().to_owned()),
                _ => None,
            })
            .expect("a character no installed face draws is refused by name")
    };
    let sentence = refused(None);
    assert!(
        sentence.contains("Latin-Greek-Cyrillic pack") && sentence.contains(".notdef"),
        "{sentence}"
    );
    let sentence = refused(Some(LgcPack::new(Arc::new(NotThePack))));
    assert!(sentence.contains("SHA-256"), "{sentence}");
}

/// `doc/questions/A2746`: the face the window drew comes before the pack's and before the shipped
/// one, whichever dictionary the font has and whether or not it states a descriptor. No shipped serif
/// face draws Greek small beta, so the pack would be asked next; the pack here is none, and a route
/// that asks it is refused for that. The font declares the one code it shows, or a second the
/// shipped face draws.
#[test]
fn the_face_the_window_drew_goes_in_before_the_pack_is_asked() {
    faces_from_the_fixtures();
    for (subtype, descriptor, declared) in [
        ("TrueType", "", "/LastChar 66 /Widths [500 500]"),
        ("Type1", "", "/LastChar 66 /Widths [500 500]"),
        ("TrueType", "", "/LastChar 65 /Widths [500]"),
        ("Type1", "", "/LastChar 65 /Widths [500]"),
        (
            "TrueType",
            "/FontDescriptor 7 0 R ",
            "/LastChar 66 /Widths [500 500]",
        ),
        (
            "TrueType",
            "/FontDescriptor 7 0 R ",
            "/LastChar 65 /Widths [500]",
        ),
        (
            "Type1",
            "/FontDescriptor 7 0 R ",
            "/LastChar 65 /Widths [500]",
        ),
    ] {
        let case = format!("{subtype} {descriptor}{declared}");
        let source = a_page_showing(
            "A",
            &format!(
                "/Type /Font /Subtype /{subtype} /BaseFont /AuditTimes-Italic /FirstChar 65 \
                 {declared} {descriptor}/Encoding << /Type /Encoding /BaseEncoding \
                 /WinAnsiEncoding /Differences [65 /beta] >>"
            ),
            ("AuditTimes-Italic", 98),
        );
        let mut plan = a_plan(TWO_B, Authorisations::default());
        plan.lgc_pack = Some(LgcPack::new(Arc::new(NotThePack)));
        let (report, output) = convert_with(&source, &plan);
        assert!(output.is_some(), "{case}: {:#?}", report.conversion.decided);
        let output = written(&report, output);
        let font = substituted(&report);
        assert_eq!(
            (font.authority, font.losses),
            (FaceAuthority::Machine, Losses::default()),
            "{case}"
        );
        let after = Document::open(output).expect("it opens");
        let loaded = pdf_font::LoadedFont::load(&after, &the_font(&after), "F1").expect("it loads");
        assert!(!loaded.is_substituted(), "{case}");
        assert_eq!(
            loaded.glyph_index(pdf_font::Code::single_byte(65)),
            Some(1),
            "{case}: the machine's glyph for U+03B2"
        );
    }
}

/// Table 109 has the descriptor carry the program, so a font stating no descriptor is given one
/// beside the face the operator named with `--font`, measured off that face, and the face the window
/// drew the font from has no part in it (ADR 10101). The operator names the `CFF ` fixture for a font
/// the window draws from the `glyf` one: Table 124 then has the dictionary be a `Type1` one.
#[test]
fn a_font_without_a_descriptor_is_given_the_face_the_operator_named() {
    faces_from_the_fixtures();
    for (named, key, subtype, width, route) in [
        (GLYF, "FontFile2", "TrueType", 500, MetricRoute::FaceMetrics),
        (CFF, "FontFile3", "Type1", 500, MetricRoute::FaceMetrics),
        (
            GLYF,
            "FontFile2",
            "TrueType",
            400,
            MetricRoute::RestatedProgram,
        ),
        (CFF, "FontFile3", "Type1", 400, MetricRoute::RestatedProgram),
    ] {
        for stated in ["TrueType", "Type1"] {
            let source = a_page_showing(
                "AB",
                &format!(
                    "/Type /Font /Subtype /{stated} /BaseFont /AuditSans /FirstChar 65 /LastChar \
                     66 /Widths [{width} {width}] /Encoding /WinAnsiEncoding"
                ),
                ("AuditSans", 32),
            );
            let mut plan = a_plan(TWO_B, Authorisations::default());
            plan.supplied_fonts
                .insert("AuditSans".to_owned(), Arc::from(named));
            let (report, output) = convert_with(&source, &plan);
            let output = written(&report, output);
            let font = substituted(&report);
            assert_eq!(
                (font.authority, font.losses, font.route, font.face.as_str()),
                (
                    FaceAuthority::Operator,
                    Losses::default(),
                    route,
                    "AuditSans"
                ),
                "{stated} given {key} at {width}"
            );
            let (written_under, program) = embedded(&output);
            assert_eq!(written_under, key, "{stated}");
            if width == 500 {
                assert_eq!(
                    program, named,
                    "{stated}: the program goes in as it was named"
                );
            }
            let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
            let font = the_font(&document);
            let name = |key: &str| {
                document
                    .get_key(&font, key)
                    .as_name()
                    .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
            };
            assert_eq!(name("Subtype").as_deref(), Some(subtype), "{stated}");
            assert_eq!(name("BaseFont").as_deref(), Some("AuditSans"), "{stated}");
        }
    }
}

/// A program the operator named that draws none of what the page shows is refused as that program's,
/// and no other face is put in its place unsaid.
#[test]
fn a_face_the_operator_named_that_lacks_a_shown_code_is_refused() {
    faces_from_the_fixtures();
    let source = a_page_showing(
        "AC",
        "/Type /Font /Subtype /TrueType /BaseFont /AuditSans /FirstChar 65 /LastChar 67 /Widths \
         [500 500 500] /Encoding /WinAnsiEncoding",
        ("AuditSans", 32),
    );
    let mut plan = a_plan(TWO_B, another_face_accepted());
    plan.supplied_fonts
        .insert("AuditSans".to_owned(), Arc::from(GLYF));
    let (report, output) = convert_with(&source, &plan);
    assert!(output.is_none(), "{:#?}", report.conversion.substituted);
    let refused: Vec<(&str, &str)> = report
        .conversion
        .decided
        .iter()
        .filter_map(|decided| match &decided.decision {
            Decision::Refused(why) => Some((decided.requirement, why.sentence())),
            _ => None,
        })
        .collect();
    let [(requirement, why)] = refused.as_slice() else {
        panic!("one requirement is refused: {refused:#?}");
    };
    assert_eq!(*requirement, "fonts/font-programs-embedded");
    assert!(
        why.starts_with("the font program named with --font has no glyph for every code"),
        "{why}"
    );
}

/// The composite route names the bar as the simple ones do: an `Adobe-Identity` font the window drew
/// from a face whose licence forbids embedding is re-keyed over a face this program ships, and the
/// report says which face was left and that its licence kept it out.
#[test]
fn a_composite_font_names_the_licence_that_kept_the_windows_face_out() {
    faces_from_the_fixtures();
    let map = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /M def \
               /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange 2 beginbfchar \
               <0001> <0041> <0002> <0042> endbfchar endcmap end end";
    let source = a_page_of(
        "<00010002> Tj",
        "/Type /Font /Subtype /Type0 /BaseFont /AuditMono /Encoding /Identity-H /DescendantFonts \
         [<< /Type /Font /Subtype /CIDFontType2 /BaseFont /AuditMono /CIDSystemInfo << /Registry \
         (Adobe) /Ordering (Identity) /Supplement 0 >> /DW 500 /CIDToGIDMap /Identity \
         /FontDescriptor 7 0 R >>] /ToUnicode 8 0 R",
        ("AuditMono", 33),
        &format!("<< /Length {} >>\nstream\n{map}\nendstream", map.len()),
    );
    let mut authorised = Authorisations::default();
    for loss in Loss::ALL {
        authorised.authorise(loss);
    }
    let (report, output) = convert(&source, TWO_B, authorised);
    let _ = written(&report, output);
    let font = substituted(&report);
    assert_eq!(font.authority, FaceAuthority::Shipped);
    let left = font.machine_face_left.as_ref().expect("the face left out");
    assert!(
        left.face.contains("restricted embedding") && left.why.contains("permits no embedding"),
        "{left:?}"
    );
}

/// The face's `cmap` is written for the codes of a font whose descriptor states the Symbolic flag
/// beside an `/Encoding` (ISO 32000-2 §9.6.5.4, ADR 10175). That is a modified copy, at the face's own
/// widths too, and keeps none of the face's names.
#[test]
fn a_machines_face_given_a_cmap_for_a_symbolic_font_names_no_face() {
    faces_from_the_fixtures();
    let (report, output) = convert(
        &a_page("TrueType", "AuditSans", 4, 500),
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
    assert!(names.iter().all(|name| name == "QuorraText"), "{names:?}");
}

/// 3330-C02, ADR 10221: a face that needs a `cmap` written for the font, whose names cannot be made
/// another's, so that no modified copy of it is written. A profile that accepts another face is given
/// the shipped one and told why the window's is not there; one that accepts none is refused.
#[test]
fn a_machines_face_whose_cmap_cannot_be_written_leaves_its_place_to_the_shipped_one() {
    faces_from_the_fixtures();
    // Symbolic, which owes the `cmap`, and italic, which selects the face (Table 121).
    let source = a_page("TrueType", "AuditSans", 4 + 64, 500);
    let (report, output) = convert(&source, TWO_B, another_face_accepted());
    let output = written(&report, output);
    let font = substituted(&report);
    assert_eq!(font.authority, FaceAuthority::Shipped);
    let left = font.machine_face_left.as_ref().expect("the face left out");
    assert!(
        left.face.starts_with("AuditGlyf, a face") && left.why.contains("cmap"),
        "{left:?}"
    );
    let (key, _) = embedded(&output);
    assert_eq!(key, "FontFile2");

    let (report, output) = convert(&source, TWO_B, Authorisations::default());
    assert!(output.is_none(), "{report:?}");
}

/// A simple font whose one declared code names Greek small beta, which neither the port's sans-serif
/// face nor the shipped one draws: the window draws nothing of it, and the face the operator named
/// holds the glyph. ISO 19005-2 section 6.2.11.4.1 asks a program of every font a page shows text
/// with, and says nothing of what the converting machine offers.
#[test]
fn a_font_no_face_of_the_machine_draws_takes_the_face_the_operator_named() {
    faces_from_the_fixtures();
    for descriptor in ["/FontDescriptor 7 0 R ", ""] {
        let source = a_page_showing(
            "A",
            &format!(
                "/Type /Font /Subtype /TrueType /BaseFont /AuditSans /FirstChar 65 /LastChar 65 \
                 /Widths [500] {descriptor}/Encoding << /Type /Encoding /BaseEncoding \
                 /WinAnsiEncoding /Differences [65 /beta] >>"
            ),
            ("AuditSans", 32),
        );
        let mut plan = a_plan(TWO_B, Authorisations::default());
        plan.supplied_fonts
            .insert("AuditSans".to_owned(), Arc::from(greek(GLYF.to_vec())));
        let (report, output) = convert_with(&source, &plan);
        let output = written(&report, output);
        let font = substituted(&report);
        assert_eq!(
            (font.authority, font.losses),
            (FaceAuthority::Operator, Losses::default()),
            "{descriptor}"
        );
        let after = Document::open(output).expect("it opens");
        let loaded = pdf_font::LoadedFont::load(&after, &the_font(&after), "F1").expect("it loads");
        assert!(!loaded.is_substituted(), "{descriptor}");
        assert_eq!(
            loaded.glyph_index(pdf_font::Code::single_byte(65)),
            Some(1),
            "{descriptor}: the operator's glyph for U+03B2"
        );
    }
}

/// A content stream naming a standard font no resource dictionary defines (ISO 32000-2 §9.6.2.2, §7.8.3)
/// is given the definition by this conversion, and its program by the search every other font has: the
/// face the operator named first.
#[test]
fn a_standard_font_nothing_defines_takes_the_face_the_operator_named() {
    faces_from_the_fixtures();
    let source = a_page_of(
        "/Helvetica 12 Tf (AB) Tj",
        "/Type /Font /Subtype /TrueType /BaseFont /AuditSans",
        ("AuditSans", 32),
        "null",
    );
    let mut plan = a_plan(TWO_B, Authorisations::default());
    plan.supplied_fonts
        .insert("Helvetica".to_owned(), Arc::from(GLYF));
    let (report, output) = convert_with(&source, &plan);
    written(&report, output);
    let font = substituted(&report);
    assert_eq!(
        (font.authority, font.requested.as_str(), font.losses),
        (FaceAuthority::Operator, "Helvetica", Losses::default())
    );
}
