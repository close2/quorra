//! What the viewer already holds it lends, and its seat with it: a window's question copies no pixel and no
//! word (ADRs 10458, 11565).
//!
//! The answers can also be owned, for a host whose viewer is behind a pipe, so the types do not
//! promise it and it is counted here. Each question is asked twice with both answers held: what
//! is lent is then at one address in both, and a copy is at two.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::borrow::Cow;
use std::fmt::Write as _;

use pdf_render::{Raster, RasterFormat};
use viewer_core::{Answer, Command, DocumentId, Event, Query, Rendered};
use viewer_seat::Seat;

/// One page with a word on it and a `Stamp` that states no `/AP`, which the page reports: §12.5.6.12
/// names the standard stamps and gives no artwork for one.
fn a_page_with_something_to_say() -> Vec<u8> {
    let content = "BT /F1 12 Tf 20 40 Td (word) Tj ET";
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Annots [6 0 R] \
         /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Annot /Subtype /Stamp /F 4 /Rect [20 20 120 60] /Name /Draft >>".to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = bodies.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A viewer showing that page, its pixels handed back.
fn showing() -> Seat {
    let mut viewer = Seat::here(400, 300, 1.0);
    let asked: Vec<Event> = viewer.handle(Command::Open {
        id: DocumentId(1),
        bytes: a_page_with_something_to_say().into(),
        password: None,
        fragment: None,
    });
    for event in asked {
        let Event::NeedsRender(request) = event else {
            continue;
        };
        let (width, height) = (request.target.width, request.target.height);
        let bytes = [width, height, 4]
            .iter()
            .try_fold(1_usize, |bytes, &side| {
                bytes.checked_mul(usize::try_from(side).ok()?)
            })
            .expect("a page's pixels");
        viewer
            .handle(Command::RenderReady {
                token: request.token,
                rendered: Rendered::Raster(Raster {
                    width,
                    height,
                    format: RasterFormat::Rgba8,
                    data: vec![255; bytes],
                }),
            })
            .into_iter()
            .for_each(drop);
    }
    viewer
}

/// How much one answer carries, and how much of it is not where the other answer has it.
#[derive(Debug, Default, PartialEq, Eq)]
struct Carried {
    /// Bytes of pixels and of text, and items of a list.
    whole: usize,
    /// Those that were copied.
    copied: usize,
}

impl Carried {
    /// Counts `one`, which the other answer has as `other`.
    fn count<T>(&mut self, one: &[T], other: &[T]) {
        self.whole = self.whole.saturating_add(one.len());
        if !std::ptr::eq(one, other) {
            self.copied = self.copied.saturating_add(one.len());
        }
    }
}

/// What `query`'s answer carries of what the viewer holds.
fn carried(viewer: &Seat, query: Query<'_>) -> Carried {
    let mut carried = Carried::default();
    match (viewer.query(query), viewer.query(query)) {
        (Answer::Frame(one), Answer::Frame(other)) => {
            for (one, other) in one.iter().zip(&other) {
                carried.count(&one.raster.data, &other.raster.data);
            }
        }
        (Answer::Reports(one), Answer::Reports(other)) => {
            for (one, other) in one.iter().zip(&other) {
                carried.count(&one.notes, &other.notes);
            }
        }
        (Answer::Text(one), Answer::Text(other)) => {
            for (one, other) in one.iter().zip(&other) {
                carried.count(one.text.as_bytes(), other.text.as_bytes());
            }
        }
        (one, _) => panic!("{query:?} is answered with what is on the page: {one:?}"),
    }
    carried
}

/// The page's pixels, its sentences and its text are lent, however often they are asked for.
#[test]
fn what_is_on_the_page_is_lent() {
    let viewer = showing();
    let mut copied = Vec::new();
    for query in [Query::Frame, Query::Reports, Query::Text] {
        let carried = carried(&viewer, query);
        assert!(carried.whole > 0, "{query:?} carries something to copy");
        if carried.copied > 0 {
            copied.push((query, carried));
        }
    }
    assert!(copied.is_empty(), "copied: {copied:?}");
}

/// So are the two lists a window asks for before it fetches anything. The document names neither a
/// list nor a certificate, so what is held here is that the answer is not an owned one.
#[test]
fn what_a_fetch_would_ask_for_is_lent() {
    let viewer = showing();
    let lists = matches!(
        viewer.query(Query::TrustedListReferences),
        Answer::TrustedListReferences(Cow::Borrowed(_))
    );
    let locations = matches!(
        viewer.query(Query::RevocationLocations),
        Answer::RevocationLocations(Cow::Borrowed(_))
    );
    assert_eq!((lists, locations), (true, true));
}
