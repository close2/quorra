//! An `Adobe-Identity` composite font the file does not embed, re-keyed from its `/ToUnicode`
//! (owner answer A570, ADR 2378).
//!
//! The expected values come from ISO 32000-2: Table 116 (under `Identity-H` a two-byte code is
//! its CID), §9.10.3 (the `/ToUnicode` `CMap` states the character each code stands for), Table
//! 115 (a Type 2 `CIDFont`'s `/CIDToGIDMap` stream stores the glyph index for CID *c* in bytes
//! 2*c* and 2*c* + 1) and Table 124 (a TrueType program goes under `/FontFile2`); and from A570's
//! reading that the shipped face's glyphs chosen by those characters are two losses,
//! `machine-face` and `glyphs-from-to-unicode`, which `at-least-a-scan` discards and `as-shown`
//! does not. The machine offers no face in any of these, because one of its own would be embedded
//! ahead of the re-keying (ADR 10018).
use super::{Conforming, Decision, Level, Target, a_supplied_font, convert_with_plan, decision};
use super::{font_resource, stream};
use pdf_archive_convert::{Authorisations, Loss};
use pdf_syntax::{Document, Limits};
use skrifa::MetadataProvider as _;

/// The fixture's one font: `Identity-H` over an `Adobe-Identity` `CIDFontType2` named `Arial`
/// with no program, showing CIDs 36, 37 and 48, whose `/ToUnicode` names `A`, `B` and `A` again
/// — or, with `stated` false, leaves CID 48 out.
fn an_identity_font_not_embedded(stated: bool) -> Vec<u8> {
    if stated {
        an_identity_font(
            "3 beginbfchar\n<0024> <0041>\n<0025> <0042>\n<0030> <0041>\nendbfchar\n",
            b"<002400250030>",
            "48 [667]",
        )
    } else {
        an_identity_font(
            "2 beginbfchar\n<0024> <0041>\n<0025> <0042>\nendbfchar\n",
            b"<002400250030>",
            "48 [667]",
        )
    }
}

/// The same font with its `/ToUnicode` entries, the string it shows and a third `/W` run given.
fn an_identity_font(entries: &str, shown: &[u8], third: &str) -> Vec<u8> {
    an_identity_font_beside(entries, shown, third, Sibling::Absent, "Arial")
}

/// A second composite font that names the first one's descriptor object.
#[derive(Clone, Copy)]
enum Sibling {
    /// There is none.
    Absent,
    /// The page never shows it; its `CIDFont` states the producer's own `/BaseFont /{name}`.
    Unshown,
    /// The page never shows it, and its `CIDFont` is written directly inside its `/DescendantFonts`
    /// array rather than as an object.
    InlineUnshown,
    /// The page shows these codes in it, through the first font's `/ToUnicode`.
    Shown(&'static [u8]),
}

/// [`an_identity_font`], with a [`Sibling`] `CIDFont` that names the same descriptor object.
fn an_identity_font_beside(
    entries: &str,
    shown: &[u8],
    third: &str,
    sibling: Sibling,
    name: &str,
) -> Vec<u8> {
    an_identity_fixture(entries, shown, third, sibling, name).build()
}

/// [`an_identity_font_beside`] before it is built, for a test that adds to it.
fn an_identity_fixture(
    entries: &str,
    shown: &[u8],
    third: &str,
    sibling: Sibling,
    name: &str,
) -> Conforming {
    let present = !matches!(sibling, Sibling::Absent);
    let second = match sibling {
        Sibling::Shown(codes) => [&b" /F2 12 Tf 10 80 Td "[..], codes, &b" Tj"[..]].concat(),
        Sibling::Absent | Sibling::Unshown | Sibling::InlineUnshown => Vec::new(),
    };
    let sibling_cid_font = format!(
        "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo \
         << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor \
         8 0 R /DW 1000 >>"
    );
    let cmap = format!(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CMapName /Test def\n/CMapType 2 def\n\
         1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n{entries}\
         endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n"
    );
    Conforming {
        resources: format!(
            "/Font << /F1 6 0 R{} >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
             [0.9505 1.0 1.089] >>] >>",
            if present { " /F2 10 0 R" } else { "" }
        ),
        contents: Some((
            String::new(),
            [
                &b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td "[..],
                shown,
                &b" Tj"[..],
                &second,
                &b" ET"[..],
            ]
            .concat(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H \
                 /DescendantFonts [7 0 R] /ToUnicode 9 0 R >>"
            ),
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo \
             << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 8 0 R \
             /DW 1000 /W [36 [667 667] {third}] >>"
            ),
            format!(
                "<< /Type /FontDescriptor /FontName /{name} /Flags 32 \
                 /FontBBox [-665 -325 2000 1006] /ItalicAngle 0 /Ascent 905 /Descent -212 \
                 /CapHeight 716 /StemV 80 >>"
            ),
        ],
        binary_objects: [stream(&format!("/Length {}", cmap.len()), cmap.as_bytes())]
            .into_iter()
            .chain(present.then(|| {
                let descendants = if matches!(sibling, Sibling::InlineUnshown) {
                    format!("[{sibling_cid_font}]")
                } else {
                    "[11 0 R]".to_owned()
                };
                format!(
                    "<< /Type /Font /Subtype /Type0 /BaseFont /{name}-Sibling /Encoding \
                     /Identity-H /DescendantFonts {descendants} /ToUnicode 9 0 R >>"
                )
                .into_bytes()
            }))
            .chain(
                (present && !matches!(sibling, Sibling::InlineUnshown))
                    .then(|| sibling_cid_font.clone().into_bytes()),
            )
            .collect(),
        ..Conforming::part_two()
    }
}

/// With nothing authorised the font is a loss to authorise: `glyphs-from-to-unicode` whichever face
/// goes in, and `machine-face` as well where the machine's face the window drew cannot
/// (`doc/adr/2807`, `doc/adr/2828`), which is a fact of the machine and not asserted here.
#[test]
fn an_identity_font_is_a_loss_nobody_authorised() {
    if super::judged_without_machine_faces(an_identity_font_is_a_loss_nobody_authorised) {
        return;
    }
    let plan = a_supplied_font(Target::Two(Level::B), "NotThisFont", &[]);
    let (report, output) = convert_with_plan(&an_identity_font_not_embedded(true), &plan);
    assert!(output.is_none(), "the losses nobody authorised stop it");
    let Decision::Unauthorised { losses, .. } = decision(&report, "fonts/font-programs-embedded")
    else {
        panic!("a re-keyed font is a loss to authorise, not a refusal");
    };
    assert!(losses.iter().any(|loss| loss == Loss::GlyphsFromToUnicode));
}

#[test]
fn an_identity_font_is_given_the_glyphs_its_to_unicode_values_select_at_its_own_cids() {
    if super::judged_without_machine_faces(
        an_identity_font_is_given_the_glyphs_its_to_unicode_values_select_at_its_own_cids,
    ) {
        return;
    }
    let mut plan = a_supplied_font(Target::Two(Level::B), "NotThisFont", &[]);
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::MachineFace);
    authorised.authorise(Loss::GlyphsFromToUnicode);
    plan.authorised = authorised;
    let (_, output) = convert_with_plan(&an_identity_font_not_embedded(true), &plan);
    let held = Document::open_with_limits(output.expect("it converts"), Limits::DEFAULT)
        .expect("it opens");
    let font = font_resource(&held);
    assert_eq!(
        held.get_key(&font, "Encoding")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Identity-H".to_vec()),
        "the codes, and so the CIDs, are the document's"
    );
    let descendant = held
        .resolve(
            held.get_key(&font, "DescendantFonts")
                .as_array()
                .and_then(|array| array.first())
                .expect("§9.7.6.2's one-element array"),
        )
        .as_dict()
        .cloned()
        .expect("the descendant CIDFont");
    let pdf_syntax::object::Object::Stream(map) = held.get_key(&descendant, "CIDToGIDMap") else {
        panic!("Table 115's stream map");
    };
    let map = held.decoded_stream_data(&map).expect("the map decodes");
    let descriptor = held.get_key(&descendant, "FontDescriptor");
    let descriptor = held
        .resolve(&descriptor)
        .as_dict()
        .cloned()
        .expect("a descriptor");
    let pdf_syntax::object::Object::Stream(program) = held.get_key(&descriptor, "FontFile2") else {
        panic!("Table 124's FontFile2");
    };
    let program = held
        .decoded_stream_data(&program)
        .expect("the program decodes");
    let face = skrifa::FontRef::new(&program).expect("an sfnt");
    let glyph_of = |character: char| {
        u16::try_from(
            face.charmap()
                .map(character)
                .expect("the face has it")
                .to_u32(),
        )
        .expect("a 16-bit glyph")
    };
    let mapped = |cid: usize| u16::from_be_bytes([map[2 * cid], map[2 * cid + 1]]);
    assert_eq!(mapped(36), glyph_of('A'));
    assert_eq!(mapped(37), glyph_of('B'));
    assert_eq!(
        mapped(48),
        glyph_of('A'),
        "two CIDs stating one character show one glyph"
    );
    assert_eq!(mapped(40), 0, "a CID nothing shows reaches .notdef");
}

/// Every font dictionary that has a descriptor, as its `/BaseFont` and whether the descriptor
/// carries a program, after asserting Table 120's rule on each: the descriptor's `/FontName` is the
/// `/BaseFont` of the dictionary that refers to it.
fn fonts_and_their_descriptors(held: &Document) -> Vec<(Vec<u8>, bool)> {
    let mut named = Vec::new();
    for number in 1..held.xref().past_every_stated_number() {
        let object = held.get(pdf_syntax::object::ObjectId::new(number, 0));
        let Some(font) = object.as_dict() else {
            continue;
        };
        let Some(base_font) = held
            .get_key(font, "BaseFont")
            .as_name()
            .map(|name| name.as_bytes().to_vec())
        else {
            continue;
        };
        let descriptor = held.get_key(font, "FontDescriptor");
        let Some(descriptor) = held.resolve(&descriptor).as_dict().cloned() else {
            continue;
        };
        let font_name = held
            .get_key(&descriptor, "FontName")
            .as_name()
            .map(|name| name.as_bytes().to_vec());
        assert_eq!(
            font_name.as_deref(),
            Some(base_font.as_slice()),
            "Table 120: object {number}'s descriptor names the font its BaseFont names"
        );
        let embedded = ["FontFile", "FontFile2", "FontFile3"]
            .iter()
            .any(|key| !held.get_key(&descriptor, key).is_null());
        named.push((base_font, embedded));
    }
    named
}

// ISO 32000-2 Table 120's `/FontName`: "This name shall be the same as the value of BaseFont in
// the font or CIDFont dictionary that refers to this font descriptor." The re-keyed font's
// descriptor is renamed for the face it now carries, so a font the page never shows that names
// the same object must be pointed at a descriptor stating its own name instead.
#[test]
fn a_font_that_shares_a_rekeyed_descriptor_keeps_the_name_it_states() {
    if super::judged_without_machine_faces(
        a_font_that_shares_a_rekeyed_descriptor_keeps_the_name_it_states,
    ) {
        return;
    }
    let mut plan = a_supplied_font(Target::Two(Level::B), "NotThisFont", &[]);
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::MachineFace);
    authorised.authorise(Loss::GlyphsFromToUnicode);
    plan.authorised = authorised;
    let source = an_identity_font_beside(
        "3 beginbfchar\n<0024> <0041>\n<0025> <0042>\n<0030> <0041>\nendbfchar\n",
        b"<002400250030>",
        "48 [667]",
        Sibling::Unshown,
        "TimesNewRoman",
    );
    let (_, output) = convert_with_plan(&source, &plan);
    let held = Document::open_with_limits(output.expect("it converts"), Limits::DEFAULT)
        .expect("it opens");
    let named = fonts_and_their_descriptors(&held);
    assert!(
        named
            .iter()
            .any(|(name, embedded)| name == b"TimesNewRoman" && !embedded),
        "the font nothing shows keeps a descriptor with no program: {named:?}"
    );
    assert!(
        named.iter().any(|(_, embedded)| *embedded),
        "the font the page shows carries the face: {named:?}"
    );
}

// Table 120's rule again, for a font no object holds: the sibling's `CIDFont` is written directly
// inside its Type 0 font's `/DescendantFonts`, and §7.3.10 lets it stay a direct value, so it is
// pointed at the producer's descriptor by being written out as an object of its own.
#[test]
fn an_inline_font_that_shares_a_rekeyed_descriptor_keeps_the_name_it_states() {
    if super::judged_without_machine_faces(
        an_inline_font_that_shares_a_rekeyed_descriptor_keeps_the_name_it_states,
    ) {
        return;
    }
    let mut plan = a_supplied_font(Target::Two(Level::B), "NotThisFont", &[]);
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::MachineFace);
    authorised.authorise(Loss::GlyphsFromToUnicode);
    plan.authorised = authorised;
    let source = an_identity_font_beside(
        "3 beginbfchar\n<0024> <0041>\n<0025> <0042>\n<0030> <0041>\nendbfchar\n",
        b"<002400250030>",
        "48 [667]",
        Sibling::InlineUnshown,
        "TimesNewRoman",
    );
    let (_, output) = convert_with_plan(&source, &plan);
    let held = Document::open_with_limits(
        output.expect(
            "it converts: an inline CIDFont left over the renamed descriptor is a Type 2 font with \
             a program and no /CIDToGIDMap, and the conversion declines to write it",
        ),
        Limits::DEFAULT,
    )
    .expect("it opens");
    let named = fonts_and_their_descriptors(&held);
    assert!(
        named
            .iter()
            .any(|(name, embedded)| name == b"TimesNewRoman" && !embedded),
        "the inline font nothing shows keeps a descriptor with no program: {named:?}"
    );
    assert!(
        named.iter().any(|(_, embedded)| *embedded),
        "the font the page shows carries the face: {named:?}"
    );
}

// ISO 32000-2 Table 120's `/FontName`, and §9.9.2's subset tag, whose letters
// `pdf_font::embed` derives from the glyphs the subset holds (the clause leaves the letters
// arbitrary and requires only that two subsets differ): two shown descendants over one descriptor
// widen one program, so the name it carries changes with the second font's glyphs, and every
// descendant must state the name the descriptor ends with.
#[test]
fn two_shown_descendants_of_one_rekeyed_descriptor_state_the_descriptors_final_name() {
    if super::judged_without_machine_faces(
        two_shown_descendants_of_one_rekeyed_descriptor_state_the_descriptors_final_name,
    ) {
        return;
    }
    let mut plan = a_supplied_font(Target::Two(Level::B), "NotThisFont", &[]);
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::MachineFace);
    authorised.authorise(Loss::GlyphsFromToUnicode);
    plan.authorised = authorised;
    let source = an_identity_font_beside(
        "4 beginbfchar\n<0024> <0041>\n<0025> <0042>\n<0030> <0041>\n<0026> <0043>\nendbfchar\n",
        b"<002400250030>",
        "48 [667]",
        Sibling::Shown(b"<0026>"),
        "TimesNewRoman",
    );
    let (_, output) = convert_with_plan(&source, &plan);
    let held = Document::open_with_limits(output.expect("it converts"), Limits::DEFAULT)
        .expect("it opens");
    let named = fonts_and_their_descriptors(&held);
    assert_eq!(
        named.iter().filter(|(_, embedded)| *embedded).count(),
        2,
        "both shown descendants carry the one program: {named:?}"
    );
    assert!(
        named.iter().all(|(name, _)| name != b"TimesNewRoman"),
        "no shown descendant keeps the producer's name over the renamed program: {named:?}"
    );
}

#[test]
fn a_shown_code_the_to_unicode_does_not_state_keeps_the_refusal() {
    if super::judged_without_machine_faces(
        a_shown_code_the_to_unicode_does_not_state_keeps_the_refusal,
    ) {
        return;
    }
    let mut plan = a_supplied_font(Target::Two(Level::B), "NotThisFont", &[]);
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::MachineFace);
    authorised.authorise(Loss::GlyphsFromToUnicode);
    plan.authorised = authorised;
    let (report, output) = convert_with_plan(&an_identity_font_not_embedded(false), &plan);
    assert!(output.is_none(), "no file is written");
    let Decision::Refused(because) = decision(&report, "fonts/font-programs-embedded") else {
        panic!("a code with no character is refused by name");
    };
    assert!(
        because.sentence().contains("no single usable character"),
        "{}",
        because.sentence()
    );
}

/// A reader of the pack directory `QUORRA_CJK_PACK` names.
#[derive(Debug)]
struct Directory(std::path::PathBuf);

impl pdf_archive_convert::PackFiles for Directory {
    fn read(&self, file: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(file)).ok()
    }
}

#[test]
#[ignore = "needs the CJK pack, a second download that is not part of a checkout: \
            QUORRA_CJK_PACK=<dir> names it (doc/cjk-pack.md)"]
fn a_character_the_shipped_face_lacks_is_drawn_from_the_pack_at_the_documents_cid() {
    if super::judged_without_machine_faces(
        a_character_the_shipped_face_lacks_is_drawn_from_the_pack_at_the_documents_cid,
    ) {
        return;
    }
    let directory = std::env::var_os("QUORRA_CJK_PACK")
        .expect("QUORRA_CJK_PACK names the directory the pack was unpacked into");
    // CID 256 states あ, which no shipped Latin face draws and kana sends to Adobe-Japan1, whose
    // UniJIS-UTF32-H maps U+3042 to CID 843.
    let source = an_identity_font(
        "3 beginbfchar\n<0024> <0041>\n<0025> <0042>\n<0100> <3042>\nendbfchar\n",
        b"<002401000025>",
        "256 [1000]",
    );
    let mut plan = a_supplied_font(Target::Two(Level::B), "NotThisFont", &[]);
    plan.cjk_pack = Some(pdf_archive_convert::CjkPack::new(std::sync::Arc::new(
        Directory(directory.into()),
    )));
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::MachineFace);
    authorised.authorise(Loss::GlyphsFromToUnicode);
    plan.authorised = authorised;
    let (report, output) = convert_with_plan(&source, &plan);
    let Some(output) = output else {
        panic!(
            "it converts: {:?}",
            decision(&report, "fonts/font-programs-embedded")
        );
    };
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let font = font_resource(&held);
    let descendant = held
        .resolve(
            held.get_key(&font, "DescendantFonts")
                .as_array()
                .and_then(|array| array.first())
                .expect("§9.7.6.2's one-element array"),
        )
        .as_dict()
        .cloned()
        .expect("the descendant CIDFont");
    assert_eq!(
        held.get_key(&descendant, "Subtype")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"CIDFontType0".to_vec()),
        "Table 124 puts a CFF program under a CIDFontType0"
    );
    let descriptor = held.get_key(&descendant, "FontDescriptor");
    let descriptor = held
        .resolve(&descriptor)
        .as_dict()
        .cloned()
        .expect("a descriptor");
    let pdf_syntax::object::Object::Stream(program) = held.get_key(&descriptor, "FontFile3") else {
        panic!("Table 124's FontFile3");
    };
    let program = held
        .decoded_stream_data(&program)
        .expect("the program decodes");
    let Ok(pdf_font::cff::CodeToGlyph::Keyed { by_cid }) =
        pdf_font::cff::CodeToGlyph::read(&program)
    else {
        panic!("a CID-keyed subset");
    };
    assert_eq!(
        by_cid.keys().copied().collect::<Vec<_>>(),
        vec![0, 36, 37, 256],
        "the charset numbers every glyph by the document's own CID"
    );
}

/// The descendant `CIDFont`'s `/BaseFont` in a converted [`an_identity_fixture`].
fn written_name(output: Vec<u8>) -> Vec<u8> {
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    fonts_and_their_descriptors(&held);
    let font = font_resource(&held);
    let descendant = held
        .resolve(
            held.get_key(&font, "DescendantFonts")
                .as_array()
                .and_then(|array| array.first())
                .expect("§9.7.6.2's one-element array"),
        )
        .as_dict()
        .cloned()
        .expect("the descendant CIDFont");
    held.get_key(&descendant, "BaseFont")
        .as_name()
        .map(|name| name.as_bytes().to_vec())
        .expect("a BaseFont")
}

// ISO 32000-2 §9.9.2: "different subsets of the same font in the same PDF file shall have
// different tags". A converted file keeps every name its source states, so a subset this
// conversion writes under a name the source already states is a second subset under one tag,
// and moves to the next tag (ADR 2832's record, which the conversion's writers share, ADR 2838).
#[test]
fn a_rekeyed_subset_passes_over_a_tag_the_file_already_states() {
    if super::judged_without_machine_faces(
        a_rekeyed_subset_passes_over_a_tag_the_file_already_states,
    ) {
        return;
    }
    let mut plan = a_supplied_font(Target::Two(Level::B), "NotThisFont", &[]);
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::MachineFace);
    authorised.authorise(Loss::GlyphsFromToUnicode);
    plan.authorised = authorised;
    // A serif face is the shipped bare CFF one, which the route cuts to a subset (`compact`).
    let fixture = || {
        an_identity_fixture(
            "3 beginbfchar\n<0024> <0041>\n<0025> <0042>\n<0030> <0041>\nendbfchar\n",
            b"<002400250030>",
            "48 [667]",
            Sibling::Absent,
            "Times-Roman",
        )
    };
    let (_, output) = convert_with_plan(&fixture().build(), &plan);
    let first = written_name(output.expect("it converts"));
    assert_eq!(
        first.get(6),
        Some(&b'+'),
        "a subset's tag: {}",
        String::from_utf8_lossy(&first)
    );
    let mut fixture = fixture();
    // The name the subset was written under, stated by the source in a dictionary of its own.
    fixture.catalog = format!(
        "/Stated << /BaseFont /{} >>",
        String::from_utf8_lossy(&first)
    );
    let (report, output) = convert_with_plan(&fixture.build(), &plan);
    assert!(
        super::conversion(&report).settled.is_empty(),
        "a first-pass construction"
    );
    let second = written_name(output.expect("it still converts"));
    assert_ne!(second, first, "the stated tag is passed over");
    assert_eq!(second[6..], first[6..], "and only the tag moves");
    assert!(
        second[..6].iter().all(u8::is_ascii_uppercase),
        "§9.9.2's six uppercase letters"
    );
}

/// Two `Type0` fonts whose `CIDFont`s name one descriptor with no program. Each shows code 1, which
/// the first font's `/ToUnicode` states as `first` and the second's as `second`, at the widths
/// `widths` give CID 1; with `one_descendant` both name the first font's `CIDFont`.
fn two_fonts_over_one_descriptor(
    (first, second): (char, char),
    widths: (u16, u16),
    one_descendant: bool,
) -> Vec<u8> {
    let cmap = |character: char| {
        let program = format!(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
             /CMapName /Test def\n/CMapType 2 def\n\
             1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
             1 beginbfchar\n<0001> <{:04X}>\nendbfchar\n\
             endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n",
            u32::from(character)
        );
        stream(&format!("/Length {}", program.len()), program.as_bytes())
    };
    let font = |descendant: usize, to_unicode: usize| {
        format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /Arial /Encoding /Identity-H \
             /DescendantFonts [{descendant} 0 R] /ToUnicode {to_unicode} 0 R >>"
        )
    };
    let descendant = |width: u16| {
        format!(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Arial /CIDSystemInfo << /Registry \
             (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 10 0 R /DW 1000 \
             /W [1 [{width}]] >>"
        )
    };
    Conforming {
        resources: "/Font << /F1 6 0 R /F2 7 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td <0001> Tj /F2 12 Tf <0001> Tj ET".to_vec(),
        )),
        objects: vec![
            font(8, 11),
            font(if one_descendant { 8 } else { 9 }, 12),
            descendant(widths.0),
            descendant(widths.1),
            "<< /Type /FontDescriptor /FontName /Arial /Flags 32 /FontBBox [-665 -325 2000 1006] \
             /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 >>"
                .to_owned(),
        ],
        binary_objects: vec![cmap(first), cmap(second)],
        ..Conforming::part_two()
    }
    .build()
}

/// `source` converted to PDF/A-2b with the route's two losses authorised.
fn converted(source: &[u8]) -> (pdf_archive_convert::Converted, Option<Vec<u8>>) {
    let mut plan = a_supplied_font(Target::Two(Level::B), "NotThisFont", &[]);
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::MachineFace);
    authorised.authorise(Loss::GlyphsFromToUnicode);
    plan.authorised = authorised;
    convert_with_plan(source, &plan)
}

/// What code 1 draws in the font the first page selects as `name`: the character whose glyph it
/// reaches in the embedded program, of `candidates`, and the program's advance for it in
/// thousandths of an em.
fn drawn_by_code_one(held: &Document, name: &str, candidates: &str) -> (char, u16) {
    let page = pdf_model::Pages::new(held).get(0).expect("the page");
    let fonts = held.get_key(&page.resources, "Font");
    let font = held.get_key(fonts.as_dict().expect("the fonts"), name);
    let descendants = held.get_key(font.as_dict().expect("the font"), "DescendantFonts");
    let descendant = held.resolve(&descendants.as_array().expect("Table 119's array")[0]);
    let descendant = descendant.as_dict().expect("the CIDFont");
    let decoded = |value: pdf_syntax::object::Object| {
        held.decoded_stream_data(value.as_stream().expect("a stream"))
            .expect("it decodes")
    };
    let map = decoded(held.get_key(descendant, "CIDToGIDMap"));
    let glyph = u16::from_be_bytes([map[2], map[3]]);
    let descriptor = held.get_key(descendant, "FontDescriptor");
    let program = decoded(held.get_key(descriptor.as_dict().expect("a descriptor"), "FontFile2"));
    let face = skrifa::FontRef::new(&program).expect("an sfnt");
    let character = candidates
        .chars()
        .find(|character| {
            face.charmap()
                .map(*character)
                .is_some_and(|reached| reached.to_u32() == u32::from(glyph))
        })
        .expect("one of the characters the /ToUnicode maps state");
    let advance = pdf_font::restate::advance(&program, pdf_font::substitute::Format::Sfnt, glyph)
        .expect("the program's advance");
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "an advance of a few hundred thousandths"
    )]
    let thousandths = (advance * 1000.0).round() as u16;
    (character, thousandths)
}

// ISO 32000-2 §9.10.3: a font's `/ToUnicode` states the characters of that font's own codes, so
// one CID is `a` in one font and `b` in the other, and each draws its own letter.
#[test]
fn two_fonts_over_one_descriptor_each_draw_their_own_character() {
    if super::judged_without_machine_faces(
        two_fonts_over_one_descriptor_each_draw_their_own_character,
    ) {
        return;
    }
    let (_, output) = converted(&two_fonts_over_one_descriptor(
        ('a', 'b'),
        (556, 556),
        false,
    ));
    let held = Document::open_with_limits(output.expect("it converts"), Limits::DEFAULT)
        .expect("it opens");
    assert_eq!(drawn_by_code_one(&held, "F1", "ab"), ('a', 556));
    assert_eq!(drawn_by_code_one(&held, "F2", "ab"), ('b', 556));
    fonts_and_their_descriptors(&held);
}

// ISO 32000-2 §9.2.4 places a glyph by the width its font's dictionary states, and a program holds
// one advance a glyph: two `/W` widths of one CID are two programs.
#[test]
fn two_fonts_over_one_descriptor_each_keep_their_own_width() {
    if super::judged_without_machine_faces(two_fonts_over_one_descriptor_each_keep_their_own_width)
    {
        return;
    }
    let (_, output) = converted(&two_fonts_over_one_descriptor(
        ('a', 'a'),
        (556, 700),
        false,
    ));
    let held = Document::open_with_limits(output.expect("it converts"), Limits::DEFAULT)
        .expect("it opens");
    assert_eq!(drawn_by_code_one(&held, "F1", "a"), ('a', 556));
    assert_eq!(drawn_by_code_one(&held, "F2", "a"), ('a', 700));
    fonts_and_their_descriptors(&held);
}

// One `CIDFont` two `Type0` fonts name has one `/CIDToGIDMap` and one descriptor, so its CID 1
// cannot be `a` for one of them and `b` for the other: the font is not written, by name.
#[test]
fn two_characters_for_one_cid_of_one_descendant_are_refused() {
    if super::judged_without_machine_faces(two_characters_for_one_cid_of_one_descendant_are_refused)
    {
        return;
    }
    let (report, output) = converted(&two_fonts_over_one_descriptor(('a', 'b'), (556, 556), true));
    assert!(
        output.is_none(),
        "one of the two would draw the other's letter"
    );
    let Decision::Refused(because) = decision(&report, "fonts/font-programs-embedded") else {
        panic!("a refusal: {report:#?}");
    };
    assert!(
        because.sentence().contains("two characters"),
        "{}",
        because.sentence()
    );
    // The same two fonts agreeing are one program's.
    let (_, output) = converted(&two_fonts_over_one_descriptor(('a', 'a'), (556, 556), true));
    assert!(output.is_some());
}

// ISO 32000-2 §7.5.5's Table 15: `/Size` is one integer of the trailer, and what a conversion that
// renames a descriptor reads is the objects the file holds, whatever that integer says.
#[test]
fn a_size_far_past_the_files_objects_costs_a_renaming_conversion_nothing() {
    if super::judged_without_machine_faces(
        a_size_far_past_the_files_objects_costs_a_renaming_conversion_nothing,
    ) {
        return;
    }
    let source = an_identity_font_beside(
        "3 beginbfchar\n<0024> <0041>\n<0025> <0042>\n<0030> <0041>\nendbfchar\n",
        b"<002400250030>",
        "48 [667]",
        Sibling::Unshown,
        "TimesNewRoman",
    );
    let text = b"/Size ";
    let at = source
        .windows(text.len())
        .rposition(|window| window == text)
        .expect("the trailer's /Size");
    let (before, after) = source.split_at(at + text.len());
    let digits = after
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    let stated = [before, &b"100000000"[..], &after[digits..]].concat();
    let (_, output) = converted(&stated);
    let held = Document::open_with_limits(output.expect("it converts"), Limits::DEFAULT)
        .expect("it opens");
    assert_eq!(fonts_and_their_descriptors(&held).len(), 2);
}
