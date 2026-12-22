//! Two fields of a document claiming PDF/UA, filled with different text in one unembedded `/DA`
//! font: the font a save embeds for them states, in its program, the width its dictionary states
//! for every code either of them shows.
//!
//! ISO 14289-1 section 7.21.5 asks that the glyph widths of the font dictionary and of the program
//! be consistent within 1/1000 unit, for every font used for rendering. The save embeds the face the
//! window draws, fitted to the producer's widths (ADR 5341), and one program states one advance per
//! glyph: so the program is made for the codes of both fields, and where two codes reach one glyph
//! at two widths each field has a font of its own (ADR 9530).
//!
//! Its own binary because it turns the machine's fonts off for the whole process, so that the face
//! is the one this program ships whichever machine runs it.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;

use pdf_model::pdfua::Settlement;
use pdf_model::view::{Entered, LanguageTag, ViewState};
use pdf_syntax::{Dictionary, Document, Object, ObjectId};

/// The producer's font, which the saved appearances may not name.
const PRODUCERS: ObjectId = ObjectId::new(11, 0);

/// ISO 14289-1 section 7.21.1's identification of part 1, with the title section 7.1 asks for.
const PART_1: &str = "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
<rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">A title</rdf:li></rdf:Alt></dc:title></rdf:Description>\
<rdf:Description rdf:about=\"\" xmlns:pdfuaid=\"http://www.aiim.org/pdfua/ns/id/\">\
<pdfuaid:part>1</pdfuaid:part></rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>";

/// A tagged part 1 file with two text fields, objects 7 and 8, set in object 11: an `/Arial` with
/// no descriptor and no program, whose `/Widths` run from code 1 to code 255 as `width` says.
fn form(width: fn(u8) -> u32) -> Document {
    let widths = (1..=255).fold(String::new(), |mut out, code| {
        let _ = write!(out, "{} ", width(code));
        out
    });
    let widget = |name: &str, bottom: u32, parent: u32| {
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /TU ({name}) /F 4 /P 3 0 R \
             /Rect [20 {bottom} 180 {}] /StructParent {parent} >>",
            bottom.saturating_add(24)
        )
    };
    let element = |widget: u32| {
        format!(
            "<< /Type /StructElem /S /Form /P 6 0 R /Pg 3 0 R /K << /Type /OBJR /Obj {widget} 0 R \
             /Pg 3 0 R >> >>"
        )
    };
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
         /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> /Lang (en-GB) \
         /AcroForm << /Fields [7 0 R 8 0 R] /DA (/F1 12 Tf 0 g) /DR << /Font << /F1 11 0 R >> >> \
         >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Tabs /S \
         /Annots [7 0 R 8 0 R] >>"
            .to_owned(),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_1}\nendstream",
            PART_1.len()
        ),
        "<< /Type /StructTreeRoot /K 6 0 R /ParentTree << /Nums [0 9 0 R 1 10 0 R] >> \
         /ParentTreeNextKey 2 >>"
            .to_owned(),
        "<< /Type /StructElem /S /Document /P 5 0 R /K [9 0 R 10 0 R] >>".to_owned(),
        widget("first", 120, 0),
        widget("second", 60, 1),
        element(7),
        element(8),
        format!(
            "<< /Type /Font /Subtype /TrueType /BaseFont /Arial /Encoding << /Type /Encoding \
             /BaseEncoding /WinAnsiEncoding /Differences [1 /bulletoperator] >> \
             /FirstChar 1 /LastChar 255 /Widths [{widths}] >>"
        ),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (body, number) in objects.iter().zip(1_u32..) {
        offsets.push(out.len());
        let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    Document::open(out.into_bytes()).expect("a valid file")
}

/// The file saved with `first` and `second` typed into the two fields, its claim kept.
fn saved(document: &Document, first: &str, second: &str) -> Document {
    pdf_font::substitute::no_machine_fonts();
    let mut view = ViewState::of(document);
    view.set_typing_language(LanguageTag::stated("en-GB").expect("a tag"));
    for (field, value) in [("first", first), ("second", second)] {
        assert_eq!(
            view.set_field(document, field, &Entered::Text(value.to_owned())),
            1
        );
    }
    let written = view.save(document).expect("it can be written");
    assert!(
        matches!(written.accessibility, Settlement::Kept(_)),
        "{:?}",
        written.accessibility
    );
    Document::open(written.bytes).expect("what was written opens")
}

/// The font the appearance of the widget `number` names under `/F1`, and its object.
fn font(saved: &Document, number: u32) -> (Dictionary, ObjectId) {
    let mut held = saved.get(ObjectId::new(number, 0));
    for key in ["AP", "N", "Resources", "Font"] {
        held = match &held {
            Object::Stream(stream) => saved.get_key(&stream.dict, key),
            other => saved.get_key(other.as_dict().expect(key), key),
        };
    }
    let id = held
        .as_dict()
        .and_then(|fonts| fonts.get("F1")?.as_reference())
        .expect("an indirect font");
    assert_ne!(id, PRODUCERS, "a font beside the producer's");
    (saved.get(id).as_dict().expect("the font").clone(), id)
}

/// The codes the appearance of the widget `number` shows.
fn shown(saved: &Document, number: u32) -> Vec<u8> {
    let widget = saved.get(ObjectId::new(number, 0));
    let appearances = saved.get_key(widget.as_dict().expect("the widget"), "AP");
    let normal = saved.get_key(appearances.as_dict().expect("an /AP"), "N");
    let content = saved
        .decoded_stream_data(normal.as_stream().expect("a stream"))
        .expect("it decodes");
    let mut lexer = pdf_syntax::Lexer::new(&content);
    let mut codes = Vec::new();
    while let Some(token) = lexer.next_token() {
        if let pdf_syntax::Token::String(bytes) = token {
            codes.extend(bytes);
        }
    }
    codes
}

/// Section 7.21.5 for each of `codes`: the program's advance is the dictionary's width.
fn widths_agree(saved: &Document, font: &Dictionary, codes: &[u8]) {
    let loaded = pdf_font::LoadedFont::load(saved, font, "F1").expect("the embedded font");
    assert!(loaded.substitute_program().is_none(), "an embedded program");
    for &byte in codes {
        let code = pdf_font::Code::single_byte(byte);
        let program = loaded.program_advance(code).expect("the program's advance");
        let stated = loaded.advance(code);
        assert!(
            (program - stated).abs() <= 0.001,
            "code {byte}: the program's {program} against the dictionary's {stated}"
        );
    }
}

/// Every width 700: no letter of the face has it, so the program is restated for each code shown.
#[test]
fn the_program_two_fields_share_states_the_width_of_every_code_either_shows() {
    let document = form(|_| 700);
    let saved = saved(&document, "AB", "XY");
    let (shared, first) = font(&saved, 7);
    let (_, second) = font(&saved, 8);
    assert_eq!(first, second, "one font object for one producer's font");
    widths_agree(&saved, &shared, b"ABXY");
}

/// The first field's letters have the face's own advances and the second's have not: a program
/// embedded for the first alone is the face unmodified, which is the wrong one for the second.
#[test]
fn a_field_at_the_faces_own_widths_does_not_settle_the_program_of_the_next() {
    // Arial's `A` and `B` advance 667 of 1 000 units, and its `X` 667 and `Y` 667 too.
    let document = form(|code| {
        if matches!(code, b'A' | b'B') {
            667
        } else {
            700
        }
    });
    let saved = saved(&document, "AB", "XY");
    let (shared, _) = font(&saved, 8);
    widths_agree(&saved, &shared, b"ABXY");
}

/// Code 183 is `WinAnsiEncoding`'s middle dot and code 1, by the font's `/Differences`, the bullet
/// operator, and the face draws both with one glyph. Two widths for them are two advances of that
/// glyph, which no one program states, so each field keeps a font whose program is right for its
/// own text.
#[test]
fn two_codes_of_one_glyph_at_two_widths_are_two_fonts() {
    let document = form(|code| if code == 1 { 500 } else { 700 });
    let saved = saved(&document, "A\u{b7}B", "A\u{2219}B");
    assert_eq!(shown(&saved, 7), b"A\xb7B");
    assert_eq!(shown(&saved, 8), b"A\x01B", "the other code");
    let (first, first_at) = font(&saved, 7);
    let (second, second_at) = font(&saved, 8);
    widths_agree(&saved, &first, b"A\xb7B");
    widths_agree(&saved, &second, b"A\x01B");
    assert_ne!(
        first_at, second_at,
        "one glyph has one advance in one program"
    );
}
