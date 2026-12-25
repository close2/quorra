//! A name given to `cs` is read in the resource dictionary in force, however often that name has
//! been read before and whatever another dictionary gave it (ADR 10123).
//!
//! ISO 32000-2 §7.8.3:
//!
//! > The scope of a resource name shall be local to a particular content stream
//!
//! So two forms may give one name to two spaces, and a form's own table is not its page's. The
//! expected colours are §8.6.6.4's: a `Separation` painted in its alternate space takes the colour
//! its tint transform gives, and a type 2 function (§7.10.3) gives `/C1` at a tint of 1.

#![expect(
    clippy::expect_used,
    reason = "test code: a malformed fixture should fail loudly"
)]

use std::fmt::Write as _;

use pdf_render::{Command, Paint};
use pdf_syntax::Document;

const RED: [f32; 3] = [1.0, 0.0, 0.0];
const GREEN: [f32; 3] = [0.0, 1.0, 0.0];
const BLUE: [f32; 3] = [0.0, 0.0, 1.0];

/// The fills of a page that states `content`, in the order drawn. The page and its two forms each
/// call a `Separation` of their own `/CS0`: full tint is red on the page, green in `/F1` and blue
/// in `/F2`; `/F3` states no space of that name.
fn fills(content: &str) -> Vec<[f32; 3]> {
    let ink = |full: [f32; 3]| {
        let [r, g, b] = full;
        format!(
            "/ColorSpace << /CS0 [/Separation /Ink /DeviceRGB << /FunctionType 2 /Domain [0 1] \
             /N 1 /C0 [1 1 1] /C1 [{r} {g} {b}] >>] >>"
        )
    };
    let stream = |entries: &str, data: &str| {
        format!(
            "<< {entries} /Length {} >>\nstream\n{data}\nendstream",
            data.len()
        )
    };
    let form = |resources: &str| {
        stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << {resources} >>"
            ),
            "/CS0 cs 1 sc 0 0 9 9 re f /CS0 cs 1 sc 0 0 9 9 re f",
        )
    };
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources << {} \
             /XObject << /F1 5 0 R /F2 6 0 R /F3 7 0 R >> >> >>",
            ink(RED)
        ),
        stream("", content),
        form(&ink(GREEN)),
        form(&ink(BLUE)),
        form(""),
    ];
    let mut file = String::from("%PDF-1.7\n");
    for (number, object) in (1..).zip(objects) {
        let _ = write!(file, "{number} 0 obj\n{object}\nendobj\n");
    }
    // No cross-reference table: `Document::open` rebuilds one by scanning.
    file.push_str("trailer\n<< /Root 1 0 R >>\n%%EOF\n");
    let document = Document::open(file.into_bytes()).expect("the fixture opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the fixture has a page");
    pdf_model::interpret(&document, &page)
        .display_list
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Fill {
                paint: Paint::Solid(colour),
                ..
            } => Some([colour.r, colour.g, colour.b]),
            _ => None,
        })
        .collect()
}

#[test]
fn one_name_is_each_dictionarys_own_space_and_the_same_one_every_time() {
    let mark = "/CS0 cs 1 sc 0 0 9 9 re f";
    assert_eq!(
        fills(&format!("{mark} /F1 Do {mark} /F2 Do /F1 Do {mark}")),
        [RED, GREEN, GREEN, RED, BLUE, BLUE, GREEN, GREEN, RED]
    );
}

/// ISO 32000-2 §8.6.8, Table 73, of `CS` and so of `cs`:
///
/// > The CS operator shall also set the current stroking colour to its initial value, which depends
/// > on the colour space
///
/// For a `Separation` that is a tint of 1 (§8.6.6.4), at the second reading as at the first and
/// whatever was set between.
#[test]
fn a_space_named_again_starts_at_its_initial_colour() {
    let named = "/CS0 cs 0 0 9 9 re f";
    assert_eq!(fills(&format!("{named} 0 sc {named}")), [RED, RED]);
}

/// A dictionary that states no such name finds none, though another's was read a moment before.
#[test]
fn a_name_a_dictionary_does_not_state_is_not_found_in_another() {
    let mark = "/CS0 cs 1 sc 0 0 9 9 re f";
    let marks = fills(&format!("{mark} /F3 Do"));
    assert_eq!(marks.first(), Some(&RED));
    assert_ne!(marks.get(1), Some(&RED));
}
