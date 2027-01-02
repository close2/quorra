use std::sync::Arc;

use pdf_render::{DisplayList, Raster, RasterFormat, Size, TargetSpec, Transform};
use viewer_confined::{Framed, Payload};
use viewer_core::{Answer, DocumentId, Event, PagePixels, RenderRequest, Rendered};

use super::{PagePart, Pages};

const DOCUMENT: DocumentId = DocumentId(1);
const VIEWPORT: (u32, u32) = (100, 100);

fn marks() -> Arc<DisplayList> {
    Arc::new(DisplayList::new(Size {
        width: 1.0,
        height: 1.0,
    }))
}

fn raster() -> Raster {
    Raster {
        width: 1,
        height: 1,
        format: RasterFormat::Rgba8,
        data: vec![0; 4],
    }
}

fn framed(page: usize, payload: Payload) -> Framed {
    Framed {
        page,
        payload,
        bytes: 0,
        again: false,
        origin: (5.0, 7.0),
        declined: false,
        ink: 0,
    }
}

/// `page` crossed as `list`, `width` pixels wide.
fn listed(page: usize, list: &Arc<DisplayList>, width: u32) -> Framed {
    framed(
        page,
        Payload::List {
            list: Arc::clone(list),
            target: TargetSpec {
                width,
                height: 1,
                transform: Transform::IDENTITY,
            },
        },
    )
}

fn only(events: Vec<Event>) -> RenderRequest {
    let Ok([Event::NeedsRender(request)]) = <[Event; 1]>::try_from(events) else {
        panic!("one request")
    };
    request
}

/// Where the lent pages are.
fn places(pages: &Pages) -> Vec<(f32, f32)> {
    match pages.frame() {
        Answer::Frame(frames) => frames.iter().map(|frame| frame.origin).collect(),
        other => panic!("{other:?}"),
    }
}

/// Marks are asked for once, are shown when they are drawn, and what was drawn before stands until the
/// next is there.
#[test]
fn marks_are_asked_for_once() {
    let mut pages = Pages::default();
    let list = marks();
    let request = only(pages.take(Some(DOCUMENT), vec![listed(0, &list, 1)]));
    assert!(
        pages
            .take(Some(DOCUMENT), vec![listed(0, &list, 1)])
            .is_empty()
    );
    assert!(places(&pages).is_empty(), "nothing is drawn yet");
    let events = pages.drawn(request.token, Rendered::Raster(raster()), VIEWPORT);
    assert!(matches!(events[..], [Event::Damage(_)]));
    assert_eq!(places(&pages), [(5.0, 7.0)]);
    assert!(
        pages
            .take(Some(DOCUMENT), vec![listed(0, &list, 1)])
            .is_empty()
    );

    let larger = only(pages.take(Some(DOCUMENT), vec![listed(0, &list, 2)]));
    assert_eq!(larger.ink, request.ink, "the same marks at another size");
    assert_eq!(places(&pages), [(5.0, 7.0)], "the smaller stands meanwhile");
    let typed = Framed {
        ink: 1,
        ..listed(0, &marks(), 2)
    };
    let other = only(pages.take(Some(DOCUMENT), vec![typed.clone()]));
    assert_ne!(other.ink, request.ink, "the document looks otherwise");
    assert!(
        pages
            .drawn(larger.token, Rendered::Raster(raster()), VIEWPORT)
            .is_empty(),
        "nobody waits for that one any longer"
    );
    let next = Framed { page: 1, ..typed };
    let next = only(pages.take(Some(DOCUMENT), vec![next.clone()]));
    assert_eq!(next.ink, other.ink, "another page of the same document");
    pages.counts_anew();
    let again = only(pages.take(Some(DOCUMENT), vec![listed(0, &marks(), 2)]));
    assert!(
        again.ink > next.ink,
        "another worker's count is not this one's"
    );
}

/// Pixels are lent as they crossed, a part of a page at its own place.
#[test]
fn pixels_are_lent_as_they_crossed() {
    let mut pages = Pages::default();
    let pixels = || Arc::new(PagePixels::new(raster()));
    let whole = framed(0, Payload::Raster(pixels()));
    let part = framed(
        1,
        Payload::Window {
            target: TargetSpec {
                width: 1,
                height: 1,
                transform: Transform::IDENTITY,
            },
            corner: (10, 20),
            raster: pixels(),
        },
    );
    assert!(pages.take(Some(DOCUMENT), vec![whole, part]).is_empty());
    assert_eq!(places(&pages), [(5.0, 7.0), (15.0, 27.0)]);
    assert_eq!(pages.in_sight(), [0, 1]);
    let part = PagePart {
        corner: (10, 20),
        page: (1, 1),
    };
    assert_eq!((pages.part_of(0), pages.part_of(1)), (None, Some(part)));
    let arrived = |pages: &mut Pages| -> Vec<(usize, Option<PagePart>)> {
        let arrived = pages.arrived();
        arrived.iter().map(|one| (one.page, one.part)).collect()
    };
    assert_eq!(arrived(&mut pages), [(0, None), (1, Some(part))]);
    assert!(arrived(&mut pages).is_empty(), "they are told of once");
    pages.take(Some(DocumentId(2)), Vec::new());
    assert!(pages.in_sight().is_empty(), "another document's");
}

/// A window that draws onto its own surface has no pixels to be lent, and one that could not draw says
/// which page and why.
#[test]
fn what_came_of_a_request_is_taken_as_a_viewer_takes_it() {
    let mut pages = Pages::default();
    let request = only(pages.take(Some(DOCUMENT), vec![listed(3, &marks(), 1)]));
    let events = pages.drawn(request.token, Rendered::Failed("no".to_owned()), VIEWPORT);
    assert!(matches!(
        &events[..],
        [Event::Reported { document: DOCUMENT, page: Some(3), notes }] if notes[..] == ["no"]
    ));
    let request = only(pages.take(Some(DOCUMENT), vec![listed(3, &marks(), 1)]));
    assert!(
        pages
            .drawn(request.token, Rendered::Presented, VIEWPORT)
            .is_empty()
    );
    assert!(matches!(pages.frame(), Answer::None));
}
