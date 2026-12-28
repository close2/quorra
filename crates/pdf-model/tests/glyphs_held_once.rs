//! A font is loaded once however its page states it, and every glyph outline a display list holds is
//! charged once (review 3423's C04, ADR 10662).
//!
//! ISO 32000-2 §7.8.3's Table 34 has a resource dictionary name each font, and nothing there says
//! by reference: "A dictionary that maps resource names to font dictionaries". Which way a font is
//! stated is therefore no difference between two pages, and the figures here compare the two ways.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "a test states its fixture; a failure there is a failure of the test"
)]

use std::fmt::Write as _;
use std::sync::Arc;

use pdf_model::Interpretation;
use pdf_model::content::{ListBound, Unsupported, divide::Division};
use pdf_render::Command;
use pdf_syntax::Document;

/// A one-page file of `objects` beside its catalogue, page tree, page and content.
fn page(content: &str, fonts: &str, objects: &[(u32, Vec<u8>)]) -> Document {
    let mut body = format!(
        "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 4 0 R \
         /Resources << /Font << {fonts} >> /XObject << /X 20 0 R >> >> >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
        content.len()
    )
    .into_bytes();
    for (number, object) in objects {
        body.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        body.extend_from_slice(object);
        body.extend_from_slice(b"\nendobj\n");
    }
    body.extend_from_slice(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n");
    Document::open(body).expect("the fixture opens")
}

fn stream(entries: &str, data: &[u8]) -> Vec<u8> {
    [
        format!("<< {entries} /Length {} >>\nstream\n", data.len()).as_bytes(),
        data,
        b"\nendstream",
    ]
    .concat()
}

/// The page read whole on this thread, so that a [`ListBound`] on it holds.
fn read(document: &Document) -> Interpretation {
    let page = pdf_model::Pages::new(document).get(0).unwrap();
    Division::NEVER.during(|| pdf_model::interpret(document, &page))
}

/// How many outlines the page's fills hold, each allocation once.
fn outlines(read: &Interpretation) -> usize {
    let mut held: Vec<_> = read
        .display_list
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Fill { path, .. } => Some(Arc::as_ptr(path)),
            _ => None,
        })
        .collect();
    held.sort_unstable();
    held.dedup();
    held.len()
}

const HELVETICA: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";

/// The finding's page: one font stated in the resources, selected 3 000 times.
#[test]
fn a_font_stated_in_place_is_loaded_once_however_often_it_is_selected() {
    let content = "BT /F 9 Tf (Honest) Tj ET\n".repeat(3_000);
    let direct = read(&page(&content, &format!("/F {HELVETICA}"), &[]));
    let object = read(&page(
        &content,
        "/F 5 0 R",
        &[(5, HELVETICA.as_bytes().to_vec())],
    ));
    // Six letters: H, o, n, e, s, t.
    assert_eq!(outlines(&direct), 6);
    assert_eq!(direct.resident.fonts, object.resident.fonts, "one font");
    assert_eq!(
        direct.list_bytes, object.list_bytes,
        "and one of each outline"
    );
    assert_eq!(direct.display_list, object.display_list);
}

/// §9.6.2.2's fourteen selected by a name no resource states, which this reader draws: one font too.
#[test]
fn a_standard_font_selected_by_its_own_name_is_loaded_once() {
    let content = "BT /Helvetica 9 Tf (Honest) Tj ET\n".repeat(300);
    assert_eq!(outlines(&read(&page(&content, "", &[]))), 6);
}

/// Two dictionaries that differ are two fonts, whatever they are called: the page's `/F` and a
/// form's own (§8.10.1), each stated in place.
#[test]
fn two_fonts_of_one_name_stated_in_place_stay_two() {
    let show = "BT /F 9 Tf (Honest) Tj ET\n";
    let content = format!("{show} /X Do {show} /X Do");
    let form = |font: &str| {
        stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 600 800] /Resources << /Font << /F {font} >> >>"
            ),
            show.as_bytes(),
        )
    };
    let courier = "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>";
    let direct = read(&page(
        &content,
        &format!("/F {HELVETICA}"),
        &[(20, form(courier))],
    ));
    let object = read(&page(
        &content,
        "/F 5 0 R",
        &[
            (5, HELVETICA.as_bytes().to_vec()),
            (6, courier.as_bytes().to_vec()),
            (20, form("6 0 R")),
        ],
    ));
    assert_eq!(outlines(&direct), 12, "six letters of each");
    assert_eq!(direct.display_list, object.display_list);
}

/// What the page says of a font is said whichever way it is stated, and once.
#[test]
fn a_font_stated_in_place_that_cannot_be_read_says_so_once() {
    let content = "BT /F 9 Tf (Honest) Tj ET\n".repeat(5);
    let broken = "<< /Type /Font /Subtype /Type3 /FontMatrix [1 0 0 1 0 0] >>";
    let reported = |fonts: &str, objects: &[(u32, Vec<u8>)]| {
        read(&page(&content, fonts, objects))
            .unsupported
            .iter()
            .filter(|report| matches!(report, Unsupported::Font { .. }))
            .count()
    };
    let direct = reported(&format!("/F {broken}"), &[]);
    assert!(direct > 0, "the font is not one that can be read");
    assert_eq!(
        direct,
        reported("/F 5 0 R", &[(5, broken.as_bytes().to_vec())])
    );
}

/// How many segments [`large_glyphs`] gives each glyph: 48 to a leaf, seven leaves to a node at
/// four levels.
const SEGMENTS: usize = 48 * 7 * 7 * 7 * 7;

/// A bare CFF (Adobe Technical Note #5176) of `count` glyphs past `.notdef`, under the predefined
/// `ISOAdobe` charset, every one a path of [`SEGMENTS`] lines in a few bytes.
fn large_glyphs(count: usize) -> Vec<u8> {
    fn index(items: &[Vec<u8>]) -> Vec<u8> {
        let mut out = u16::try_from(items.len()).unwrap().to_be_bytes().to_vec();
        if items.is_empty() {
            return out;
        }
        out.push(4);
        let mut at = 1_u32;
        out.extend(at.to_be_bytes());
        for item in items {
            at += u32::try_from(item.len()).unwrap();
            out.extend(at.to_be_bytes());
        }
        out.extend(items.concat());
        out
    }
    const CALLGSUBR: u8 = 29;
    const RETURN: u8 = 11;
    const RLINETO: u8 = 5;
    // Fewer than 1240 subroutines: the bias is 107, so subroutine `i` is the byte `i + 32`.
    let mut subrs: Vec<Vec<u8>> = (0..4_u8)
        .map(|level| {
            let mut calls = [level + 33, CALLGSUBR].repeat(7);
            calls.push(RETURN);
            calls
        })
        .collect();
    // Twelve steps out and back, so that the figure stays in its place: `1 0` and `-1 0`.
    // Twenty-four lines are the forty-eight operands the stack may hold.
    let mut leaf = [140, 139, 138, 139].repeat(12);
    leaf.push(RLINETO);
    let mut leaf = leaf.repeat(2);
    leaf.push(RETURN);
    subrs.push(leaf);
    let mut glyphs = vec![vec![14]];
    // `0 0 rmoveto`, a triangle, the figure, `endchar`.
    glyphs.extend((0..count).map(|_| vec![139, 139, 21, 239, 139, 139, 239, 5, 32, 29, 14]));

    let (name, strings, global) = (index(&[b"Large".to_vec()]), index(&[]), index(&subrs));
    let charstrings_at = 4 + name.len() + 2 + 1 + 2 * 4 + 6 + strings.len() + global.len();
    let mut top = vec![29];
    top.extend(i32::try_from(charstrings_at).unwrap().to_be_bytes());
    top.push(17);
    let mut out = vec![1, 0, 4, 4];
    for part in [name, index(&[top]), strings, global, index(&glyphs)] {
        out.extend(part);
    }
    out
}

/// A page showing `content` through `/F0` to `/F{fonts - 1}`, each a font of its own over one
/// program of [`large_glyphs`].
fn page_of_large_glyphs(content: &str, fonts: usize, glyphs: usize) -> Document {
    let last = 32 + glyphs - 1;
    let mut stated = String::new();
    for font in 0..fonts {
        write!(
            stated,
            "/F{font} << /Type /Font /Subtype /Type1 /BaseFont /Large /FirstChar 32 /LastChar \
             {last} /Widths [{}] /FontDescriptor 6 0 R >> ",
            "500 ".repeat(glyphs)
        )
        .unwrap();
    }
    page(
        content,
        &stated,
        &[
            (
                6,
                b"<< /Type /FontDescriptor /FontName /Large /Flags 32 /FontBBox [0 0 1000 1000] \
                  /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 /FontFile3 7 0 R >>"
                    .to_vec(),
            ),
            (7, stream("/Subtype /Type1C", &large_glyphs(glyphs))),
        ],
    )
}

/// The least an outline of [`large_glyphs`] can cost the list: two coordinates to a segment.
const LEAST: usize = SEGMENTS * 8;

/// The glyphs of a font past `pdf_font::MAX_OUTLINE_BYTES`, each shown three times: the list holds
/// one outline of each, and is charged for one of each.
#[test]
fn a_glyph_its_font_has_no_room_for_is_held_and_charged_once() {
    // At twelve bytes a segment, about 1.4 MB a glyph: ninety are past 64 MiB.
    let glyphs = 90;
    let mut shown = String::new();
    for code in 32..32 + glyphs {
        writeln!(shown, "<{code:02x}> Tj").unwrap();
    }
    let read = |times: usize| {
        let content = format!("BT /F0 9 Tf\n{} ET", shown.repeat(times));
        read(&page_of_large_glyphs(&content, 1, glyphs))
    };
    let (once, thrice) = (read(1), read(3));
    assert_eq!(outlines(&once), glyphs, "every glyph is drawn");
    assert!(
        once.list_bytes > pdf_font::MAX_OUTLINE_BYTES,
        "past the font's room"
    );
    assert!(
        once.list_bytes >= glyphs * LEAST,
        "every outline is charged"
    );
    assert_eq!(
        outlines(&thrice),
        glyphs,
        "and is one however often it is shown"
    );
    assert!(
        thrice.list_bytes - once.list_bytes < LEAST,
        "the shows after the first add their marks: {} and {}",
        once.list_bytes,
        thrice.list_bytes
    );
}

/// Many fonts of one large glyph: a small file whose outlines alone pass the bound is refused by
/// name, and one inside it is drawn.
#[test]
fn outlines_past_the_lists_bound_are_a_named_refusal() {
    let fonts = 40;
    let mut content = String::new();
    for font in 0..fonts {
        writeln!(content, "BT /F{font} 9 Tf (!) Tj ET").unwrap();
    }
    let document = page_of_large_glyphs(&content, fonts, 2);
    let bounded = |bytes| ListBound(bytes).during(|| read(&document));
    let refused = |read: &Interpretation| {
        read.unsupported
            .iter()
            .any(|report| matches!(report, Unsupported::ListBytes { .. }))
    };
    let whole = read(&document);
    assert_eq!(outlines(&whole), fonts);
    assert!(!refused(&whole));
    assert!(
        !refused(&bounded(whole.list_bytes + (1 << 20))),
        "the control"
    );
    let cut = bounded(10 * LEAST);
    assert!(refused(&cut), "{:?}", cut.unsupported);
    assert!(outlines(&cut) < fonts, "and the run stops there");
}

/// §9.3.6's stroked glyph is a path of its own in user space, so every one is charged.
#[test]
fn a_stroked_glyph_is_charged_at_every_show() {
    let of = |times: usize| {
        let content = format!("BT /F0 9 Tf 1 Tr\n{} ET", "(!) Tj\n".repeat(times));
        read(&page_of_large_glyphs(&content, 1, 2)).list_bytes
    };
    let (once, five) = (of(1), of(5));
    assert!(five - once >= 4 * LEAST, "{once} and {five}");
}
