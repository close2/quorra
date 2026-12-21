//! Review 2388's Y03: the C ABI carries an untagged page's drawn text, as the in-process bridges
//! do (ADRs 3993, 4464, 9401).

use std::ffi::{CStr, c_char};

use viewer_core::{
    Character, DrawnOrder, DrawnText, PageStructure, StructureCut, Tagging, TextLine,
};
use viewer_ffi::Status;
use viewer_ffi::answers::Structure;

/// Review 2388's Y03: an untagged page's drawn text crosses the C ABI with its order, line by
/// line, and a page whose structure reaches it answers no drawn text (ADR 9401).
#[test]
fn an_untagged_pages_drawn_text_crosses_the_abi_with_its_order() {
    let line = |text: &str| TextLine {
        text: text.to_owned(),
        characters: text
            .chars()
            .map(|_| Character {
                bytes: 1,
                bounds: [0.0; 4],
            })
            .collect(),
        languages: Vec::new(),
    };
    let page = |drawn: Option<DrawnText>| PageStructure {
        page: 0,
        nodes: Vec::new(),
        widgets: Vec::new(),
        tagging: Tagging::Untagged,
        drawn,
        cut: StructureCut::default(),
    };
    let structure = Structure::new(vec![
        page(Some(DrawnText {
            order: DrawnOrder::PageContent,
            lines: vec![line("Hello"), line("world")],
            language: None,
        })),
        page(None),
    ]);
    let (mut order, mut lines) = (-1_i32, 0_usize);
    // SAFETY: `structure` lives across the call and both out-parameters are writable.
    let status = unsafe {
        viewer_ffi::abi::quorra_structure_drawn(
            &raw const structure,
            0,
            &raw mut order,
            &raw mut lines,
        )
    };
    assert_eq!(status, Status::Ok.code());
    assert_eq!((order, lines), (viewer_ffi::answers::DRAWN_PAGE_CONTENT, 2));
    let mut room = [0 as c_char; 16];
    let (mut characters, mut needed) = (0_usize, 0_usize);
    // SAFETY: `room` is writable for its length, the `cap` passed.
    let status = unsafe {
        viewer_ffi::abi::quorra_structure_drawn_line(
            &raw const structure,
            0,
            0,
            &raw mut characters,
            room.as_mut_ptr(),
            room.len(),
            &raw mut needed,
        )
    };
    assert_eq!(status, Status::Ok.code());
    // SAFETY: the call wrote a terminated string into `room`.
    let text = unsafe { CStr::from_ptr(room.as_ptr()) };
    assert_eq!((text.to_str(), characters, needed), (Ok("Hello"), 5, 6));
    assert_eq!(structure.drawn(1), Ok((viewer_ffi::answers::DRAWN_NONE, 0)));
    assert_eq!(structure.drawn_line(0, 2), Err(Status::OutOfRange));
    assert_eq!(structure.drawn(2), Err(Status::OutOfRange));
}
