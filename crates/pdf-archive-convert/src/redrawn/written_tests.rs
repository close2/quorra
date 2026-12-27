//! One font written from its outlines, and held to the source's by [`stands`].
//!
//! The expected values are the source font's own: the codes ISO 32000-2 §9.7.6.2 splits its
//! strings into, the advances its `/Widths` or `/W` state, the vertical metrics its `/W2` states
//! and the characters §9.10.2 gives each code.

use super::super::super::prepare::Spare;
use super::*;
use pdf_archive::survey::Replacement;

const PROGRAM: &[u8] = include_bytes!("../../../../data/standard-fonts/LiberationSans-Regular.ttf");

/// A target that asks no character of a code, and none of a private-use one.
const TARGET: Target = Target::Two(pdf_archive::Level::B);

const DESCRIPTOR: &str = "/Type /FontDescriptor /FontName /LiberationSans /Flags 32 /FontBBox \
     [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80";

fn stream_of(entries: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {entries} /Length {} >>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

/// A document of these objects, numbered from 1.
fn file_of(objects: &[Vec<u8>]) -> Document {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (number, body) in (1..).zip(objects) {
        offsets.push(out.len());
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let table = out.len();
    let mut xref = format!(
        "xref\n0 {}\n0000000000 65535 f\r\n",
        objects.len().saturating_add(1)
    );
    for offset in offsets {
        write!(xref, "{offset:010} 00000 n\r\n").expect("a string takes text");
    }
    write!(
        xref,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n",
        objects.len().saturating_add(1)
    )
    .expect("a string takes text");
    out.extend_from_slice(xref.as_bytes());
    Document::open(out).expect("the fixture opens")
}

/// The font at object 3, over the program at 5, with `more` after them, showing `strings`.
fn showing(font: &str, more: &[Vec<u8>], strings: &[&[u8]]) -> (Document, SelectedFont) {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [] /Count 0 >>".to_vec(),
        font.as_bytes().to_vec(),
        format!("<< {DESCRIPTOR} /FontFile2 5 0 R >>").into_bytes(),
        stream_of(&format!("/Length1 {}", PROGRAM.len()), PROGRAM),
    ];
    objects.extend_from_slice(more);
    let document = file_of(&objects);
    let id = ObjectId::new(3, 0);
    let used = SelectedFont {
        dict: document.get(id).as_dict().cloned().expect("a dictionary"),
        id: Some(id),
        page: 0,
        name: "F1".to_owned(),
        rendered: true,
        shown: strings
            .iter()
            .map(|text| (text.to_vec(), Replacement::default()))
            .collect(),
        shown_complete: true,
    };
    (document, used)
}

/// What a profile that accepts no loss has become of a code past a range's last byte.
fn counting() -> Counting {
    Counting::under(crate::decision::Authorisations::default(), TARGET)
}

/// `used` written, and whether the font read back out of the second file stands for it.
fn redrawn(document: &Document, used: &SelectedFont) -> Result<(Written, bool), &'static str> {
    let font = LoadedFont::load(document, &used.dict, "F1").expect("the source's font loads");
    if let Some(why) = obstacle(document, used, &font) {
        return Err(why);
    }
    let mut spare = Spare {
        next: document.next_object_number_searched(),
    };
    let written = written(
        (document, TARGET, counting()),
        used,
        &font,
        (&mut spare, &mut SubsetNames::default()),
    )?;
    let after = super::super::super::as_drawn::second_file(document, &written.objects)
        .expect("a second file");
    let stands = stands((document, TARGET), &font, used, &after, &written);
    Ok((written, stands))
}

const SIMPLE: &str = "<< /Type /Font /Subtype /TrueType /BaseFont /ABCDEF+LiberationSans \
     /FirstChar 32 /LastChar 67 /Widths [278 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 \
     0 0 0 0 0 0 667 500 722.5] /Encoding << /Type /Encoding /BaseEncoding /WinAnsiEncoding \
     /Differences [66 /A] >> /FontDescriptor 4 0 R >>";

#[test]
fn a_simple_font_giving_one_glyph_two_widths_keeps_its_bytes_its_widths_and_its_text() {
    // 0x41 and 0x42 both name `A`, at 667 and at 500 thousandths.
    let (document, used) = showing(SIMPLE, &[], &[b"AB CA", b"B"]);
    let (written, stands) = redrawn(&document, &used).expect("it is written");
    assert!(stands);
    assert_eq!((written.codes, written.characters), (4, 4));
    let (tag, face) = written.name.split_once('+').expect("§9.9.2's tag");
    assert!(tag.len() == 6 && tag.bytes().all(|byte| byte.is_ascii_uppercase()));
    assert_ne!(tag, "ABCDEF", "another subset has another tag");
    assert_eq!(face, "LiberationSans");
}

#[test]
fn a_font_whose_width_moved_does_not_stand() {
    let (document, used) = showing(SIMPLE, &[], &[b"AB"]);
    let (mut written, _) = redrawn(&document, &used).expect("it is written");
    let descendant = written
        .objects
        .values_mut()
        .find_map(|object| match object {
            Object::Dictionary(dict) if dict.get("W").is_some() => Some(dict),
            _ => None,
        })
        .expect("the CIDFont");
    descendant.insert(
        key("W"),
        Object::Array(
            vec![
                Object::Integer(1),
                Object::Array(vec![Object::Integer(667), Object::Integer(501)].into()),
            ]
            .into(),
        ),
    );
    let after = super::super::super::as_drawn::second_file(&document, &written.objects)
        .expect("a second file");
    let font = LoadedFont::load(&document, &used.dict, "F1").expect("it loads");
    assert!(!stands((&document, TARGET), &font, &used, &after, &written));
}

/// A `CIDFontType2` at 6 over the program, its `/CIDToGIDMap` at 7 sending CIDs 1 and 2 to
/// glyph 36 and CID 3 to glyph 0.
fn descendant(entries: &str) -> Vec<Vec<u8>> {
    vec![
        format!(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo << \
             /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 4 0 R \
             /CIDToGIDMap 7 0 R {entries} >>"
        )
        .into_bytes(),
        stream_of("", &[0, 0, 0, 36, 0, 36, 0, 0]),
    ]
}

fn composite(encoding: &str) -> String {
    format!(
        "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding {encoding} \
         /DescendantFonts [6 0 R] >>"
    )
}

#[test]
fn a_vertical_font_giving_one_glyph_two_heights_keeps_both() {
    let (document, used) = showing(
        &composite("/Identity-V"),
        &descendant("/DW 1000 /W2 [1 [-900 333 880] 2 [-500.25 250 700]]"),
        &[&[0, 1, 0, 2]],
    );
    let (written, stands) = redrawn(&document, &used).expect("it is written");
    assert!(stands);
    assert_eq!(written.codes, 2);
}

#[test]
fn a_notdef_glyph_that_was_drawn_is_a_glyph_of_its_own() {
    // CID 3 reaches glyph 0, whose box the window draws: the archive shows the box through a glyph
    // that is not `.notdef`.
    let (document, used) = showing(
        &composite("/Identity-H"),
        &descendant("/DW 1000 /W [1 [667 500 365]]"),
        &[&[0, 3]],
    );
    let (written, stands) = redrawn(&document, &used).expect("it is written");
    assert!(stands);
    let after = super::super::super::as_drawn::second_file(&document, &written.objects)
        .expect("a second file");
    let dict = after.get(written.font);
    let font =
        LoadedFont::load(&after, dict.as_dict().expect("a dictionary"), "F1").expect("it loads");
    let code = font.decode(&[0, 3])[0];
    assert!(font.outline(code).is_some(), "the box is drawn");
}

#[test]
fn codes_of_one_and_two_bytes_keep_their_lengths() {
    // §9.7.6.2: `<20>` is a whole code and `<8140>` another.
    let cmap = b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /T def \
        /CMapType 1 def 2 begincodespacerange <00> <80> <8140> <9FFC> endcodespacerange \
        1 begincidchar <20> 1 endcidchar 1 begincidchar <8140> 2 endcidchar endcmap end end";
    let mut more = descendant("/DW 1000 /W [1 [250 500]]");
    more.push(stream_of(
        "/Type /CMap /CMapName /T /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) \
         /Supplement 0 >>",
        cmap,
    ));
    let (document, used) = showing(
        &composite("8 0 R"),
        &more,
        &[&[0x20, 0x81, 0x40, 0x20], &[0x81, 0x40]],
    );
    let (written, stands) = redrawn(&document, &used).expect("it is written");
    assert!(stands);
    assert_eq!(written.codes, 2);
}

#[test]
fn a_string_ending_inside_a_code_is_refused_by_name() {
    let (document, used) = showing(
        &composite("/Identity-H"),
        &descendant("/DW 1000"),
        &[&[0, 1, 0]],
    );
    assert_eq!(redrawn(&document, &used).err(), Some(NOT_ONE_READING));
}

#[test]
fn the_shapes_no_outline_answers_are_refused_by_name() {
    let (document, mut used) = showing(SIMPLE, &[], &[b"AB"]);
    used.shown_complete = false;
    assert_eq!(redrawn(&document, &used).err(), Some(NOT_ALL_SHOWN));
    used.shown_complete = true;
    used.shown.clear();
    assert_eq!(redrawn(&document, &used).err(), Some(NOTHING_SHOWN));

    let (document, used) = showing(
        "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [1 0 0 1 0 0] /CharProcs \
         << >> /Encoding << /Differences [65 /a] >> /FirstChar 65 /LastChar 65 /Widths [1] >>",
        &[],
        &[b"A"],
    );
    // Its procedures are asked about before it is loaded as an outline font, which it is not.
    let (other, simple) = showing(SIMPLE, &[], &[b"A"]);
    let loaded = LoadedFont::load(&other, &simple.dict, "F1").expect("it loads");
    assert_eq!(obstacle(&document, &used, &loaded), Some(TYPE3));
}

#[test]
fn a_name_is_one_a_compact_font_states() {
    // Adobe Technical Note #5176 section 7: printable ASCII with none of PostScript's delimiters.
    assert_eq!(face_name("ABCDEF+Some Face(1)/%"), "SomeFace1");
    assert_eq!(face_name("\u{5b8b}\u{4f53}"), OWN_NAME);
    assert_eq!(face_name(&"x".repeat(400)).len(), MOST_NAME_BYTES);
}

#[test]
fn a_width_is_written_as_the_number_it_was_read_from() {
    for stated in [0.0_f32, 278.0, 722.5, 333.333, -12.0] {
        let Object::Real(written) = thousandths(stated / 1000.0) else {
            panic!("a number");
        };
        #[expect(clippy::cast_possible_truncation, reason = "the reader's own width")]
        let read = written as f32 / 1000.0;
        assert_eq!(read.to_bits(), (stated / 1000.0).to_bits(), "{stated}");
    }
}
