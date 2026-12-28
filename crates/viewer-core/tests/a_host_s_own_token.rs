//! A host names a render of its own with [`RenderToken::of_the_host`], and no viewer takes the answer
//! to it for the answer to one of its own (ADR 10460).

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use pdf_render::{Raster, RasterFormat};
use viewer_core::{
    Answer, Command, DocumentId, Event, Query, RenderRequest, RenderToken, Rendered, Viewer,
};

/// One empty page.
const PAGE: &[u8] = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] >>\nendobj\n\
trailer\n<< /Size 4 /Root 1 0 R >>\n%%EOF\n";

/// `request` answered under `token` with white.
fn drawn(viewer: &mut Viewer, request: &RenderRequest, token: RenderToken) {
    let (width, height) = (request.target.width, request.target.height);
    let bytes = [width, height, 4]
        .iter()
        .try_fold(1_usize, |bytes, &side| {
            bytes.checked_mul(usize::try_from(side).ok()?)
        })
        .expect("a page's pixels");
    viewer
        .handle(Command::RenderReady {
            token,
            rendered: Rendered::Raster(Raster {
                width,
                height,
                format: RasterFormat::Rgba8,
                data: vec![255; bytes],
            }),
        })
        .for_each(drop);
}

/// How many pages the viewer holds pixels of.
fn held(viewer: &Viewer) -> usize {
    match viewer.query(Query::Frame) {
        Answer::Frame(frames) => frames.len(),
        other => panic!("a host that hands pixels back is answered with them: {other:?}"),
    }
}

/// The first request of a viewer is its number nought, and so is the first of a host: the host's
/// answers nothing the viewer asked, which goes on waiting for its own.
#[test]
fn a_viewer_takes_no_answer_to_a_request_the_host_made() {
    let mut viewer = Viewer::new(400, 300, 1.0);
    let request = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: PAGE.to_vec().into(),
            password: None,
            fragment: None,
        })
        .find_map(|event| match event {
            Event::NeedsRender(request) => Some(request),
            _ => None,
        })
        .expect("the page is asked for");

    for count in 0..64 {
        drawn(&mut viewer, &request, RenderToken::of_the_host(count));
    }
    assert_eq!(held(&viewer), 0, "no host's token is the one waited for");

    drawn(&mut viewer, &request, request.token);
    assert_eq!(held(&viewer), 1, "the viewer's own still is");
}

/// Two requests of one host are two names, and one is itself.
#[test]
fn a_host_s_count_names_its_requests_apart() {
    assert_eq!(RenderToken::of_the_host(7), RenderToken::of_the_host(7));
    assert_ne!(RenderToken::of_the_host(7), RenderToken::of_the_host(8));
}
