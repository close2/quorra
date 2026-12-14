//! A mesh stream that is not a whole number of triangles, rows or patches is drawn as far as its
//! fault and said out loud, and a whole one is drawn complete and says nothing.
//!
//! ISO 32000-2 §8.7.4.5.5: "The stream shall provide vertex data for a whole number of triangles
//! with appropriate edge flags; otherwise, an error occurs." Table 81 admits the edge flags 0, 1
//! and 2 for a free-form mesh, Table 82 fixes the vertices in each row of a lattice, and Table 84
//! names the data values each patch flag is followed by. Each case below breaks one of them after
//! a whole first triangle, row pair or patch, so the prefix the reader keeps is visible in the
//! display list; each control is the same stream made whole.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not open or a page that is missing is the failure \
              these tests report"
)]

use std::fmt::Write as _;

use pdf_model::Unsupported;
use pdf_model::mesh::MeshFault;
use pdf_render::{Command, Paint, ShadingKind};
use pdf_syntax::Document;

/// One vertex of a type 4 or 5 mesh: an edge flag of `flag_bits` bits (none for type 5), eight-bit
/// coordinates and three eight-bit components, padded to a whole byte as §8.7.4.5.5 asks.
fn vertex(flag: Option<u8>, x: u8, y: u8) -> Vec<u8> {
    let mut bits = flag.map_or_else(String::new, |flag| format!("{flag:02b}"));
    for value in [x, y, 255, 0, 0] {
        let _ = write!(bits, "{value:08b}");
    }
    while !bits.len().is_multiple_of(8) {
        bits.push('0');
    }
    bits.as_bytes()
        .chunks(8)
        .map(|octet| {
            u8::from_str_radix(std::str::from_utf8(octet).expect("ASCII bits"), 2)
                .expect("eight bits")
        })
        .collect()
}

/// A one-page document whose content paints `/Sh0`, a mesh of `dictionary` over `data`, with the
/// data hex-encoded so the stream's bytes are exactly `data`.
fn document(dictionary: &str, data: &[u8]) -> Document {
    let mut hex: String = data.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02X}");
        hex
    });
    hex.push('>');
    let content = "/Sh0 sh";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /Shading << /Sh0 5 0 R >> >> /Contents 4 0 R >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        format!(
            "<< {dictionary} /ColorSpace /DeviceRGB /BitsPerCoordinate 8 /BitsPerComponent 8 \
             /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}\nendstream",
            hex.len()
        ),
    ];
    let header = "%PDF-1.7\n";
    let mut body = String::new();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(header.len().saturating_add(body.len()));
        let _ = writeln!(body, "{} 0 obj\n{object}\nendobj", index.saturating_add(1));
    }
    let xref = header.len().saturating_add(body.len());
    let size = offsets.len().saturating_add(1);
    let mut out = format!("{header}{body}xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    let document = Document::open(out.into_bytes()).expect("an exact-xref PDF");
    assert!(!document.was_recovered(), "the single xref is exact");
    document
}

/// What the page reports, and the triangles and patches its one mesh fill carries.
fn drawn(dictionary: &str, data: &[u8]) -> (Vec<Unsupported>, usize, usize) {
    let document = document(dictionary, data);
    let page = pdf_model::Pages::new(&document).get(0).expect("one page");
    let interpretation = pdf_model::interpret(&document, &page);
    let (triangles, patches) = interpretation
        .display_list
        .commands()
        .iter()
        .find_map(|command| match command {
            Command::Fill {
                paint: Paint::Shading(shading),
                ..
            } => match shading.kind.as_ref() {
                ShadingKind::Mesh {
                    triangles, patches, ..
                } => Some((
                    triangles.len(),
                    patches.as_ref().map_or(0, |mesh| mesh.patches.len()),
                )),
                _ => None,
            },
            _ => None,
        })
        .unwrap_or((0, 0));
    (
        interpretation.unsupported.into_iter().collect(),
        triangles,
        patches,
    )
}

fn malformed(fault: MeshFault) -> Vec<Unsupported> {
    vec![Unsupported::MalformedMesh {
        name: "/Sh0".to_owned(),
        fault,
    }]
}

const FREE_FORM: &str = "/ShadingType 4 /BitsPerFlag 2 /Decode [0 255 0 255 0 1 0 1 0 1]";
const LATTICE: &str = "/ShadingType 5 /VerticesPerRow 2 /Decode [0 255 0 255 0 1 0 1 0 1]";
const COONS: &str = "/ShadingType 6 /BitsPerFlag 8 /Decode [0 255 0 255 0 1 0 1 0 1]";

/// A free-form triangle and, after it, one more vertex carrying `flag`.
fn two_triangles(flag: u8) -> Vec<u8> {
    [
        vertex(Some(0), 10, 10),
        vertex(Some(0), 90, 10),
        vertex(Some(0), 10, 90),
        vertex(Some(flag), 90, 90),
    ]
    .concat()
}

#[test]
fn edge_flag_3_stops_a_free_form_mesh_after_its_whole_triangles_and_says_so() {
    let (reports, triangles, _) = drawn(FREE_FORM, &two_triangles(3));
    assert_eq!(reports, malformed(MeshFault::EdgeFlagNotAdmitted));
    assert_eq!(triangles, 1, "the triangle before the fault is drawn");

    let (reports, triangles, _) = drawn(FREE_FORM, &two_triangles(1));
    assert_eq!(reports, [], "flag 1 continues the first triangle");
    assert_eq!(triangles, 2);
}

#[test]
fn a_free_form_stream_ending_inside_a_triangle_says_so() {
    // One whole triangle, then a flag-0 vertex and one more: two of the three a new one needs.
    let mut data = two_triangles(0);
    data.extend(vertex(Some(0), 50, 50));
    let (reports, triangles, _) = drawn(FREE_FORM, &data);
    assert_eq!(reports, malformed(MeshFault::PartTriangle));
    assert_eq!(triangles, 1);

    // One byte past a whole triangle is a vertex begun and not finished.
    let mut data = two_triangles(1);
    data.push(0);
    let (reports, triangles, _) = drawn(FREE_FORM, &data);
    assert_eq!(reports, malformed(MeshFault::PartTriangle));
    assert_eq!(triangles, 2);
}

#[test]
fn a_continuation_before_any_triangle_draws_nothing_and_says_so() {
    let data = [
        vertex(Some(1), 10, 10),
        vertex(Some(0), 90, 10),
        vertex(Some(0), 10, 90),
    ]
    .concat();
    let (reports, triangles, _) = drawn(FREE_FORM, &data);
    assert_eq!(triangles, 0);
    assert!(
        matches!(reports.as_slice(), [Unsupported::Shading { name }]
            if name.starts_with("/Sh0") && name.ends_with(
                &MeshFault::ContinuationWithNothingToContinue { flag: 1 }.to_string())),
        "a mesh with no whole triangle is a shading not drawn, by its fault: {reports:?}"
    );
}

#[test]
fn a_lattice_ending_inside_a_row_draws_its_whole_rows_and_says_so() {
    let rows = |count: u8| -> Vec<u8> {
        (0..count)
            .flat_map(|row| {
                let y = row.saturating_mul(40);
                [vertex(None, 10, y), vertex(None, 90, y)].concat()
            })
            .collect()
    };
    let (reports, triangles, _) = drawn(LATTICE, &rows(3));
    assert_eq!(reports, [], "three whole rows");
    assert_eq!(triangles, 4);

    let mut data = rows(2);
    data.extend(vertex(None, 10, 80));
    let (reports, triangles, _) = drawn(LATTICE, &data);
    assert_eq!(reports, malformed(MeshFault::PartRow));
    assert_eq!(triangles, 2, "the two whole rows make one band");
}

/// One Coons patch with flag 0: its twelve boundary points, clockwise from the bottom left, and
/// four corner colours.
fn coons_patch() -> Vec<u8> {
    let mut data = vec![0];
    let points: [(u8, u8); 12] = [
        (10, 10),
        (10, 40),
        (10, 60),
        (10, 90),
        (40, 90),
        (60, 90),
        (90, 90),
        (90, 60),
        (90, 40),
        (90, 10),
        (60, 10),
        (40, 10),
    ];
    for (x, y) in points {
        data.extend([x, y]);
    }
    for _ in 0..4 {
        data.extend([255, 0, 0]);
    }
    data
}

#[test]
fn a_patch_mesh_ending_inside_a_patch_draws_its_whole_patches_and_says_so() {
    let (reports, _, patches) = drawn(COONS, &coons_patch());
    assert_eq!(reports, [], "one whole patch");
    assert_eq!(patches, 1);

    // A second flag-0 patch with only three of its twelve points.
    let mut data = coons_patch();
    data.extend([0, 1, 1, 2, 2, 3, 3]);
    let (reports, _, patches) = drawn(COONS, &data);
    assert_eq!(reports, malformed(MeshFault::PartPatch));
    assert_eq!(patches, 1);
}

#[test]
fn a_patch_continuation_with_no_previous_patch_draws_nothing_and_says_so() {
    let mut data = coons_patch();
    if let Some(flag) = data.first_mut() {
        *flag = 2;
    }
    let (reports, _, patches) = drawn(COONS, &data);
    assert_eq!(patches, 0);
    assert!(
        matches!(reports.as_slice(), [Unsupported::Shading { name }]
            if name.starts_with("/Sh0") && name.ends_with(
                &MeshFault::ContinuationWithNothingToContinue { flag: 2 }.to_string())),
        "a patch mesh with no whole patch is a shading not drawn, by its fault: {reports:?}"
    );
}

/// The control for the two patch faults: Table 84's flag 1 after a whole patch states eight
/// points and two colours, and a stream that states them is whole.
#[test]
fn a_flag_1_continuation_of_a_whole_patch_is_whole() {
    let mut data = coons_patch();
    // Flag 1 shares the previous patch's fourth edge: eight more points and two more colours.
    data.push(1);
    for (x, y) in [(90, 90), (90, 95), (95, 95), (95, 90)] {
        data.extend([x, y]);
    }
    for (x, y) in [(95, 60), (95, 40), (95, 10), (92, 10)] {
        data.extend([x, y]);
    }
    data.extend([0, 0, 255, 0, 0, 255]);
    let (reports, _, patches) = drawn(COONS, &data);
    assert_eq!(reports, [], "a whole continuation");
    assert_eq!(patches, 2);
}
