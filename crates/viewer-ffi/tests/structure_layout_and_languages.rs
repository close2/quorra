//! An element's layout and the languages inside its name, through the C ABI: what the readback
//! holds is what a C caller is handed (ISO 32000-2 §14.8.5.4.3 and §14.9.2.3; ADRs 3278, 8950).

use std::ffi::{CStr, c_char};

use pdf_model::structure::{StandardType, TextDecoration, TextPosition};
use viewer_core::{AccessibilityNode, LineAlignment, PageStructure, StructureCut, Tagging};
use viewer_ffi::answers::Structure;
use viewer_ffi::{AlignmentKind, ElementKind, Status};

/// The background a paragraph stands on, one colour of no two equal components.
const BACKGROUND: [f32; 3] = [0.25, 0.5, 0.75];

/// One paragraph, `good bonjour`, centred on [`BACKGROUND`], whose second word is French.
fn paragraph() -> AccessibilityNode {
    AccessibilityNode {
        parent: None,
        role: "P".to_owned(),
        standard: Ok(StandardType::Paragraph),
        name: "good bonjour".to_owned(),
        titled: false,
        substituted: false,
        language: Some("en-GB".to_owned()),
        name_languages: vec![(0, "en-GB".to_owned()), (5, "fr-FR".to_owned())],
        quads: Vec::new(),
        header_scope: None,
        cell: None,
        summary: None,
        short: None,
        bounds: None,
        allocation: None,
        artifact: None,
        print_field: None,
        control: None,
        field_flags: viewer_core::FieldFlags::default(),
        value: None,
        value_lines: Vec::new(),
        annotation: None,
        annotation_place: None,
        link_target: None,
        headers: Vec::new(),
        continues_a_list: false,
        continued_from: None,
        interleaving: Vec::new(),
        lines: Vec::new(),
        drawn: None,
        enclosed_a_refusal: false,
        decoration: TextDecoration::None,
        decoration_colour: None,
        position: TextPosition::Normal,
        alignment: Some(LineAlignment::Center),
        background: Some(BACKGROUND),
    }
}

/// One page holding that [`paragraph`].
fn a_paragraph_in_two_languages() -> Structure {
    Structure::new(vec![PageStructure {
        page: 0,
        nodes: vec![paragraph()],
        widgets: Vec::new(),
        tagging: Tagging::Reached,
        drawn: None,
        cut: StructureCut::default(),
    }])
}

/// The language of the name's run `run` of node `node`: the status, the byte it starts at and its
/// tag.
fn run_of(structure: &Structure, node: usize, run: usize) -> (i32, usize, String) {
    let (mut start, mut needed) = (usize::MAX, 0_usize);
    let mut room = [0 as c_char; 16];
    // SAFETY: `structure` lives across the call, `room` is writable for its length, the `cap`
    // passed, and the two counts are writable.
    let status = unsafe {
        viewer_ffi::abi::quorra_structure_language_run(
            structure,
            0,
            node,
            run,
            &raw mut start,
            room.as_mut_ptr(),
            room.len(),
            &raw mut needed,
        )
    };
    // SAFETY: `room` starts as zeros and the call writes a terminated string or nothing.
    let tag = unsafe { CStr::from_ptr(room.as_ptr()) };
    (status, start, tag.to_string_lossy().into_owned())
}

/// Each run of the name's languages crosses with the byte it starts at, and past the last run, as
/// past the last element, there is none.
#[test]
fn the_languages_inside_a_name_reach_a_c_caller_run_by_run() {
    let structure = a_paragraph_in_two_languages();
    assert_eq!(
        run_of(&structure, 0, 0),
        (Status::Ok.code(), 0, "en-GB".to_owned())
    );
    assert_eq!(
        run_of(&structure, 0, 1),
        (Status::Ok.code(), 5, "fr-FR".to_owned())
    );
    let refused = (Status::OutOfRange.code(), usize::MAX, String::new());
    assert_eq!(run_of(&structure, 0, 2), refused);
    assert_eq!(run_of(&structure, 1, 0), refused);
}

/// The annotations no element names are counted beside the elements and answered by the same calls,
/// numbered from the elements' count on (ADR 10055), so a host reads an untagged page's links and
/// fields without a second set of functions.
#[test]
fn an_annotation_no_element_names_is_a_node_past_the_elements() {
    let link = AccessibilityNode {
        role: "Link".to_owned(),
        standard: Ok(StandardType::Link),
        name: "the terms".to_owned(),
        ..paragraph()
    };
    let structure = Structure::new(vec![PageStructure {
        page: 0,
        nodes: Vec::new(),
        widgets: vec![link],
        tagging: Tagging::Untagged,
        drawn: None,
        cut: StructureCut::default(),
    }]);
    let mut count = usize::MAX;
    // SAFETY: `structure` lives across the call and the count is writable.
    let status = unsafe {
        viewer_ffi::abi::quorra_structure_unreached(&raw const structure, 0, &raw mut count)
    };
    assert_eq!((status, count), (Status::Ok.code(), 1));
    assert_eq!(structure.page(0), Ok((0, 0)), "the page has no element");
    assert_eq!(structure.text(0, 0, ElementKind::Name), Ok("the terms"));
    assert_eq!(
        structure.text(0, 1, ElementKind::Name),
        Err(Status::OutOfRange)
    );

    // Beside one element the link is node one, and node nought is still the element.
    let structure = Structure::new(vec![PageStructure {
        page: 0,
        nodes: vec![paragraph()],
        widgets: vec![AccessibilityNode {
            role: "Link".to_owned(),
            standard: Ok(StandardType::Link),
            name: "the terms".to_owned(),
            ..paragraph()
        }],
        tagging: Tagging::Untagged,
        drawn: None,
        cut: StructureCut::default(),
    }]);
    let element = paragraph().name;
    assert_ne!(element, "the terms");
    assert_eq!(
        structure.text(0, 0, ElementKind::Name),
        Ok(element.as_str())
    );
    assert_eq!(structure.text(0, 1, ElementKind::Name), Ok("the terms"));
    assert_eq!(
        structure.text(0, 2, ElementKind::Name),
        Err(Status::OutOfRange)
    );
}

/// The alignment and the background an element's text has cross as they are, and past the last
/// element nothing is written.
#[test]
fn an_element_s_layout_reaches_a_c_caller() {
    let structure = a_paragraph_in_two_languages();
    let read = |node: usize| {
        let (mut alignment, mut background, mut filled) = (u32::MAX, [0.0_f32; 3], false);
        // SAFETY: `structure` lives across the call, and the three outputs are writable, the
        // background for its three components.
        let status = unsafe {
            viewer_ffi::abi::quorra_structure_layout(
                &raw const structure,
                0,
                node,
                &raw mut alignment,
                background.as_mut_ptr(),
                &raw mut filled,
            )
        };
        (status, alignment, background, filled)
    };
    assert_eq!(
        read(0),
        (
            Status::Ok.code(),
            AlignmentKind::Center as u32,
            BACKGROUND,
            true
        )
    );
    assert_eq!(
        read(1),
        (Status::OutOfRange.code(), u32::MAX, [0.0; 3], false)
    );
}
