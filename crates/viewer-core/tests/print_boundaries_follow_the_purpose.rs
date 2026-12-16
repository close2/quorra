//! A page placed on screen before a print operation is granted is printed on the print pair of
//! boundaries, ISO 32000-2 §12.2 Table 147's `/PrintArea` and `/PrintClip`, however many frames
//! the viewer settles between the grant and the page (ADR 7862).
//!
//! The fixture is `print_clip_audit.rs`'s: a 400 square medium, a crop box inset by 20, and two
//! marks. `/PrintArea /MediaBox` and `/PrintClip /MediaBox` make the printed page the whole
//! medium, 400 square; the screen's pair is Table 147's default for both, the crop box, 360
//! square, which would put every mark 20 pixels nearer the raster's corner.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::expect_used,
    clippy::panic,
    reason = "test fixture arithmetic and pixel indexing are bounded by this 400×400 hand-built PDF"
)]

use std::fmt::Write as _;

use pdf_render::{Raster, Rasterizer};
use render_cpu::CpuRasterizer;
use viewer_core::{Answer, Command, DocumentId, Event, Printing, Query, Rendered, Sheet, Viewer};

const CONTENT: &str = "0 g 30 30 40 40 re f\n0 g 150 150 40 40 re f";

/// The fixture, with Table 147's print pair naming the media box.
fn pdf() -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R \
         /ViewerPreferences << /PrintArea /MediaBox /PrintClip /MediaBox >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /CropBox [20 20 380 380] \
         /Resources << >> /Contents 4 0 R >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{CONTENT}\nendstream",
            CONTENT.len()
        ),
    ];
    let mut bytes = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        let _ = write!(bytes, "{} 0 obj\n{body}\nendobj\n", index + 1);
    }
    let xref_at = bytes.len();
    let _ = write!(
        bytes,
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len() + 1
    );
    for offset in offsets {
        let _ = writeln!(bytes, "{offset:010} 00000 n ");
    }
    let _ = write!(
        bytes,
        "trailer\n<< /Size {} /Root 1 0 R \
         /ID [<0123456789abcdef0123456789abcdef> \
         <0123456789abcdef0123456789abcdef>] >>\nstartxref\n{xref_at}\n%%EOF\n",
        objects.len() + 1
    );
    bytes.into_bytes()
}

/// Answers every render `events` asks for, and every render those answers ask for in turn;
/// answers how many it answered.
fn settle(viewer: &mut Viewer, events: Vec<Event>) -> usize {
    let mut pending = events;
    let mut answered = 0;
    for _ in 0..8 {
        let requests: Vec<_> = pending
            .into_iter()
            .filter_map(|event| match event {
                Event::NeedsRender(request) => Some(request),
                _ => None,
            })
            .collect();
        if requests.is_empty() {
            return answered;
        }
        pending = Vec::new();
        for request in requests {
            answered += 1;
            let rendered = CpuRasterizer::new()
                .rasterize(&request.list, request.target)
                .expect("the fixture rasterises");
            pending.extend(viewer.handle(Command::RenderReady {
                token: request.token,
                rendered: Rendered::Raster(rendered),
            }));
        }
    }
    answered
}

/// The page printed after the grant, with `frames` settled between the grant and the query, and
/// the extent the page's geometry and its print size then answer.
fn printed(frames: bool) -> (Raster, pdf_render::Size, pdf_render::Size) {
    let mut viewer = Viewer::new(500, 500, 1.0);
    let opened: Vec<Event> = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: pdf().into(),
            password: None,
            fragment: None,
        })
        .collect();
    assert!(
        settle(&mut viewer, opened) > 0,
        "the page is drawn on screen first"
    );
    let granted: Vec<Event> = viewer
        .handle(Command::Print(Printing::Start(Sheet {
            media: Some([0.0, 0.0, 400.0, 400.0]),
            scale: 1.0,
            page_scale: 1.0,
        })))
        .collect();
    if frames {
        assert!(
            settle(&mut viewer, granted) > 0,
            "a frame is drawn between the grant and the page"
        );
        // The read-ahead a host asks for between frames, which reads the placed page's object.
        let ahead: Vec<Event> = viewer.anticipate().collect();
        settle(&mut viewer, ahead);
    }
    let Answer::PrintPage(page) = viewer.query(Query::PrintPage(0)) else {
        panic!("the granted print operation returns page one");
    };
    let target = page.target.expect("the page is within the pixel budget");
    let raster = CpuRasterizer::new()
        .rasterize(&page.list, target)
        .expect("the printed page rasterises");
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("the open document answers page one's geometry");
    };
    let Answer::PrintSize(size) = viewer.query(Query::PrintSize(0)) else {
        panic!("the granted print operation answers page one's size");
    };
    (raster, geometry.page, size)
}

/// Whether the pixel at (`x`, `y`), counted from the raster's top-left corner, is inked.
fn marked(raster: &Raster, x: u32, y: u32) -> bool {
    let first = usize::try_from((y * raster.width + x) * 4).expect("small pixel offset");
    raster
        .data
        .get(first..first + 3)
        .expect("sample lies inside the raster")
        .iter()
        .all(|channel| *channel < 128)
}

/// Table 147: `/PrintArea` is "the area of a page that shall be rendered when printing the
/// document", and `/PrintClip` "the page boundary to which the contents of a page shall be
/// clipped when printing". The page was placed on screen through the view pair; a frame settled
/// after the grant reads it ahead, and the printed page must still be the print pair's.
#[test]
fn a_page_placed_before_the_grant_prints_on_the_print_boundaries() {
    let (direct, _, _) = printed(false);
    let (settled, geometry, size) = printed(true);
    assert_eq!((direct.width, direct.height), (400, 400), "the media box");
    assert_eq!(
        (settled.width, settled.height),
        (400, 400),
        "the media box, after a frame settled between the grant and the page"
    );
    // One point is one pixel and the raster's rows run down from the medium's top, so the mark
    // at (30, 30)–(70, 70) covers (50, 350) and the one at (150, 150)–(190, 190) covers
    // (170, 230) — on the medium's raster, and on no other.
    for raster in [&direct, &settled] {
        assert!(
            marked(raster, 50, 350),
            "the first mark, placed against the medium"
        );
        assert!(marked(raster, 170, 230), "the mark inside every box");
        assert!(
            !marked(raster, 10, 390),
            "the medium's corner outside every mark"
        );
    }
    assert_eq!(
        direct.data, settled.data,
        "the settled frame changes nothing the printed page shows"
    );
    assert_eq!(
        (geometry.width, geometry.height),
        (size.width, size.height),
        "the page's geometry during a print is its print size"
    );
}
