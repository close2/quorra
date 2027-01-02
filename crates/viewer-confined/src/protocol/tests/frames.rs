//! A frame's three payloads: marks, window, raster, and the route.

use super::*;

/// One frame carrying ADR 0607's list arm, written the way [`encode_answer`] writes it.
///
/// Hand-built rather than taken off a [`Marks`], which is filled from a viewer's own requests: the
/// *choosing* half is tested end to end, against the real worker, in `tests/confined.rs`.
/// What is under test here is the half a hostile worker controls: the bytes.
fn a_list_frame(width: u32, height: u32) -> Vec<u8> {
    a_list_frame_of(0, width, height)
}

/// [`a_list_frame`] for the page `page`.
fn a_list_frame_of(page: usize, width: u32, height: u32) -> Vec<u8> {
    use pdf_render::{
        BlendMode, Color, Command as Mark, DisplayList, FillRule, Paint, Path, Transform,
    };

    let mut list = DisplayList::new(Size::new(10.0, 20.0));
    list.push(Mark::Fill {
        path: std::sync::Arc::new(Path::new()),
        paint: Paint::Solid(Color::BLACK),
        fill_rule: FillRule::NonZero,
        transform: Transform::IDENTITY,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    a_frame_carrying(page, width, height, &list)
}

/// One frame carrying `list` as page `page`'s marks, at a target of `width` by `height`.
fn a_frame_carrying(
    page: usize,
    width: u32,
    height: u32,
    list: &pdf_render::DisplayList,
) -> Vec<u8> {
    use pdf_render::Transform;

    let mut writer = Writer::new();
    writer.u8(answer_kind::FRAME).u64(1).usize(1);
    writer.usize(page).u8(PAYLOAD_LIST).u32(width).u32(height);
    display_list::write_transform(&mut writer, Transform::IDENTITY);
    writer.bytes(&display_list::encode(list).expect("a hand-built page encodes"));
    writer.point((1.5, -2.5)).bool(false).u64(0);
    writer.finish()
}

/// The list arm decodes, and it decodes into the target the message named.
///
/// The control for the three refusals below: a bound that refused everything would pass all
/// of them and carry no page at all.
#[test]
fn a_frame_crossing_as_marks_decodes_into_a_target_a_host_can_draw() {
    let Reply::Frame(frames) = decode_answer(&a_list_frame(100, 200)).expect("a frame") else {
        panic!("a frame answer decodes as one");
    };
    let [shown] = frames.as_slice() else {
        panic!("one page was written")
    };
    assert_eq!(shown.origin, (1.5, -2.5));
    let crate::Payload::List { list, target } = &shown.payload else {
        panic!("the marks were written, so the marks are what crossed")
    };
    assert_eq!((target.width, target.height), (100, 200));
    assert_eq!(list.page_size, Size::new(10.0, 20.0));
    assert_eq!(list.commands().len(), 1);
}

/// The list of one page in a frame, for the reuse tests below.
fn the_list_of(reply: &Reply) -> std::sync::Arc<pdf_render::DisplayList> {
    let Reply::Frame(frames) = reply else {
        panic!("a frame answer decodes as one");
    };
    let [shown] = frames.as_slice() else {
        panic!("one page was written")
    };
    let crate::Payload::List { list, .. } = &shown.payload else {
        panic!("the marks were written, so the marks are what crossed")
    };
    std::sync::Arc::clone(list)
}

/// A page whose bytes did not change comes back as the same `Arc` — across two frames, which
/// is where every real scroll and zoom lives (ADR 0725).
///
/// The worker re-sends a page's encoded marks unchanged until a re-render replaces them
/// ([`Marks`] holds them encoded), so byte-identical re-crossings are the ordinary case. The
/// contrast decode at the end is the defect this exists to pin: two stateless decodes are
/// exactly what [`crate::Confined::query`] did for the whole of this crate's life before,
/// and they hand back two identities for one unchanged page — which is why the screen's
/// same-drawing-moved arm and every `Arc`-keyed cache behind a host missed on every frame.
#[test]
fn an_unchanged_list_recrosses_as_the_same_arc() {
    let mut held = HeldLists::default();
    let first = decode_answer_reusing(&a_list_frame(100, 200), &mut held).expect("a frame");
    let second = decode_answer_reusing(&a_list_frame(100, 200), &mut held).expect("a frame");
    assert!(
        std::sync::Arc::ptr_eq(&the_list_of(&first), &the_list_of(&second)),
        "the same bytes are the same list"
    );

    // A zoom re-renders the page: the *same* marks re-encode under a new target, so the
    // identity survives while the target moves — which is what makes a zoom a new
    // `TargetSpec` over the same list, as `Payload::List` promises.
    let zoomed = decode_answer_reusing(&a_list_frame(200, 400), &mut held).expect("a frame");
    assert!(
        std::sync::Arc::ptr_eq(&the_list_of(&second), &the_list_of(&zoomed)),
        "a new target over unchanged bytes keeps the list's identity"
    );

    // The contrast: stateless decodes — what the host did before — give two identities.
    let one = decode_answer(&a_list_frame(100, 200)).expect("a frame");
    let two = decode_answer(&a_list_frame(100, 200)).expect("a frame");
    assert!(
        !std::sync::Arc::ptr_eq(&the_list_of(&one), &the_list_of(&two)),
        "a throwaway state cannot carry an identity, which is why Confined keeps one"
    );
}

/// What is held is bounded by the frame on hand: a page that stops crossing as marks is
/// forgotten, and the same bytes arriving later are a new list rather than a stale one.
///
/// The bound is the point — the host-side store must not grow by one decoded list per page a
/// reader ever saw — and forgetting on the pixels arm is what keeps "the same bytes" a
/// statement about the frame on hand rather than about history.
#[test]
fn a_page_that_stops_crossing_as_marks_is_forgotten() {
    let mut held = HeldLists::default();
    let first = decode_answer_reusing(&a_list_frame(100, 200), &mut held).expect("a frame");

    // The same page crosses as pixels: one 2×2 raster, page 0, any origin.
    let mut writer = Writer::new();
    writer.u8(answer_kind::FRAME).u64(1).usize(1);
    writer.usize(0).u8(PAYLOAD_RASTER).u32(2).u32(2).u8(0);
    writer.bytes(&[0u8; 16]);
    writer.point((0.0, 0.0)).bool(false).u64(0);
    let pixels = decode_answer_reusing(&writer.finish(), &mut held).expect("a frame");
    assert!(matches!(
        &pixels,
        Reply::Frame(frames) if matches!(frames[0].payload, crate::Payload::Raster(_))
    ));

    let third = decode_answer_reusing(&a_list_frame(100, 200), &mut held).expect("a frame");
    assert!(
        !std::sync::Arc::ptr_eq(&the_list_of(&first), &the_list_of(&third)),
        "the pixels arm evicted the held list, so the same bytes decode afresh"
    );
}

/// A turn back onto the page just left finds the list it left as the same `Arc` (ADR 4269).
///
/// The worker keeps the page a reader just left (`viewer-core`'s `open/kept.rs`, ADR 4228) and
/// re-sends its unchanged bytes on the turn back; a host that had forgotten the page with the frame
/// it left decoded those bytes into new `Arc`s, so every `Arc`-keyed device cache uploaded the page
/// whole again (ADR 4256, section 3). Two pages back is not kept, as the worker keeps one.
#[test]
fn a_turn_back_onto_the_page_just_left_finds_the_same_arc() {
    let mut held = HeldLists::default();
    let one = decode_answer_reusing(&a_list_frame_of(0, 100, 200), &mut held).expect("a frame");
    let two = decode_answer_reusing(&a_list_frame_of(1, 100, 200), &mut held).expect("a frame");
    let back = decode_answer_reusing(&a_list_frame_of(0, 100, 200), &mut held).expect("a frame");
    assert!(
        std::sync::Arc::ptr_eq(&the_list_of(&one), &the_list_of(&back)),
        "the page just left is held, so its unchanged bytes are its list"
    );

    // Page two was left by the turn back, and page three leaves page two behind it in turn:
    // page one is two pages back, which neither side keeps.
    let again = decode_answer_reusing(&a_list_frame_of(1, 100, 200), &mut held).expect("a frame");
    assert!(std::sync::Arc::ptr_eq(
        &the_list_of(&two),
        &the_list_of(&again)
    ));
    decode_answer_reusing(&a_list_frame_of(2, 100, 200), &mut held).expect("a frame");
    let far = decode_answer_reusing(&a_list_frame_of(0, 100, 200), &mut held).expect("a frame");
    assert!(
        !std::sync::Arc::ptr_eq(&the_list_of(&back), &the_list_of(&far)),
        "a page two turns back is not held"
    );
}

/// A page of two marks: a line from the origin to `(x, x)` filled, which two pages share where
/// they are given the same `x`, and a 2-by-2 image of `grey` samples, likewise.
///
/// Each call allocates its own `Arc`s, as two pages a worker interpreted and encoded separately
/// arrive: what two pages share on the wire is equal bytes, never an identity.
fn a_page_of(x: f32, grey: u8) -> pdf_render::DisplayList {
    use pdf_render::{
        BlendMode, Color, Command as Mark, DisplayList, FillRule, Image, ImageSource, Paint, Path,
        PathCommand, Point, SampleAlpha, Transform,
    };

    let mut path = Path::new();
    path.extend(&[
        PathCommand::MoveTo(Point::new(0.0, 0.0)),
        PathCommand::LineTo(Point::new(x, x)),
        PathCommand::Close,
    ]);
    let mut list = DisplayList::new(Size::new(10.0, 20.0));
    list.push(Mark::Fill {
        path: std::sync::Arc::new(path),
        paint: Paint::Solid(Color::BLACK),
        fill_rule: FillRule::NonZero,
        transform: Transform::IDENTITY,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    list.push(Mark::Image {
        image: ImageSource::Decoded(Image {
            width: 2,
            height: 2,
            data: vec![grey; 16].into(),
            interpolate: false,
            sample_alpha: SampleAlpha::Opacity,
            layout: pdf_render::SampleLayout::Rgba,
        }),
        transform: Transform::IDENTITY,
        alpha: 1.0,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    list
}

/// The outline and the samples of `list`'s two marks, as [`a_page_of`] placed them.
fn outline_and_samples(
    list: &pdf_render::DisplayList,
) -> (std::sync::Arc<pdf_render::Path>, std::sync::Arc<Vec<u8>>) {
    let [
        pdf_render::Command::Fill { path, .. },
        pdf_render::Command::Image {
            image: pdf_render::ImageSource::Decoded(image),
            ..
        },
    ] = list.commands()
    else {
        panic!("a page of a fill and an image decodes as one");
    };
    (
        std::sync::Arc::clone(path),
        std::sync::Arc::clone(&image.data),
    )
}

/// A turn forward onto a page the host never held finds the outlines and samples it shares with
/// the page on hand as the `Arc`s the host already holds, so a device cache keyed by them hits
/// (ADR 4289).
///
/// Two pages of one document share a font's glyph outlines and often an image; the in-process
/// window hands both pages the same `Arc`s out of its own caches, and a stateless decode handed
/// the second page new ones, which every `Arc`-keyed device cache uploaded again — 1.4 to 2.4 ms
/// of a forward turn the in-process window does not pay. Equal bytes are the test, as
/// [`HeldLists`] tests a whole list: the worker is the untrusted side.
#[test]
fn a_new_page_finds_the_outlines_and_samples_it_shares_with_the_page_on_hand() {
    let mut held = HeldLists::default();
    let one = decode_answer_reusing(
        &a_frame_carrying(0, 100, 200, &a_page_of(3.0, 0x40)),
        &mut held,
    )
    .expect("a frame");
    let two = decode_answer_reusing(
        &a_frame_carrying(1, 100, 200, &a_page_of(3.0, 0x40)),
        &mut held,
    )
    .expect("a frame");
    let (outline_one, samples_one) = outline_and_samples(&the_list_of(&one));
    let (outline_two, samples_two) = outline_and_samples(&the_list_of(&two));
    assert!(
        std::sync::Arc::ptr_eq(&outline_one, &outline_two),
        "the outline two pages share is the one the host holds"
    );
    assert!(
        std::sync::Arc::ptr_eq(&samples_one, &samples_two),
        "the samples two pages share are the ones the host holds"
    );

    // A page whose outline and samples differ in a byte shares neither.
    let three = decode_answer_reusing(
        &a_frame_carrying(2, 100, 200, &a_page_of(4.0, 0x41)),
        &mut held,
    )
    .expect("a frame");
    let (outline_three, samples_three) = outline_and_samples(&the_list_of(&three));
    assert!(!std::sync::Arc::ptr_eq(&outline_two, &outline_three));
    assert!(!std::sync::Arc::ptr_eq(&samples_two, &samples_three));
}

/// What a page shared is found only while something still holds it: once no list the host holds
/// and no cache of its own keeps an outline, the same bytes decode afresh, so the store of shared
/// objects never holds what it shares (ADR 4289).
#[test]
fn a_shared_outline_nothing_holds_any_longer_decodes_afresh() {
    let mut held = HeldLists::default();
    held.told(&Command::MemoBudget(0));
    let one = decode_answer_reusing(
        &a_frame_carrying(0, 100, 200, &a_page_of(3.0, 0x40)),
        &mut held,
    )
    .expect("a frame");
    let (outline, _) = outline_and_samples(&the_list_of(&one));
    let weak = std::sync::Arc::downgrade(&outline);
    drop((one, outline));
    decode_answer_reusing(
        &a_frame_carrying(1, 100, 200, &a_page_of(5.0, 0x50)),
        &mut held,
    )
    .expect("a frame");
    assert!(
        weak.upgrade().is_none(),
        "page one was left under a budget of nothing, so nothing holds its outline"
    );
}

/// A host that set the memo's budget to nothing keeps no page it left, as the worker keeps none
/// (`Command::MemoBudget`, ADR 4171): the frame on hand is all that is held.
#[test]
fn a_memo_budget_of_nothing_keeps_no_page_left() {
    let mut held = HeldLists::default();
    held.told(&Command::MemoBudget(0));
    let one = decode_answer_reusing(&a_list_frame_of(0, 100, 200), &mut held).expect("a frame");
    decode_answer_reusing(&a_list_frame_of(1, 100, 200), &mut held).expect("a frame");
    let back = decode_answer_reusing(&a_list_frame_of(0, 100, 200), &mut held).expect("a frame");
    assert!(!std::sync::Arc::ptr_eq(
        &the_list_of(&one),
        &the_list_of(&back)
    ));
}

/// A page the worker drew as pixels says whether its draw declined a mark, after its origin, and
/// the ink it was made under, so the host can name it in its title and knows an older picture; the
/// payload's bytes are the payload's alone (ADRs 2316, 11717).
#[test]
fn a_page_drawn_as_pixels_says_its_draw_declined_a_mark() {
    for declined in [true, false] {
        let mut writer = Writer::new();
        writer.u8(answer_kind::FRAME).u64(1).usize(1);
        writer.usize(3).u8(PAYLOAD_RASTER).u32(2).u32(2).u8(0);
        writer.bytes(&[0u8; 16]);
        writer.point((4.0, 5.0)).bool(declined).u64(3);
        let Reply::Frame(frames) = decode_answer(&writer.finish()).expect("a frame") else {
            panic!("a frame answer decodes as one");
        };
        let [shown] = frames.as_slice() else {
            panic!("one page was written")
        };
        assert_eq!(
            (shown.page, shown.origin, shown.declined, shown.ink),
            (3, (4.0, 5.0), declined, 3)
        );
    }
}

/// **A frame answer holding no pixels at all still carries the page**, out of this store.
///
/// That is the whole of what ADR 0640 moved on this side. A page whose marks are what
/// crosses now answers [`viewer_core::Rendered::Listed`], so the worker draws nothing for it,
/// the viewer holds nothing of it and [`Answer::Frame`] is silent about it — and the reply
/// has to carry it anyway, at the origin the viewer places it at. Before the change the page
/// was in that answer because the worker had drawn a raster it then threw away, so an empty
/// `Answer::Frame` produced an empty reply.
///
/// Driven by a real [`viewer_core::Viewer`], so that the request is one it made and its answer one it
/// takes. The document is the committed note, which
/// every checkout has, and its first page is sparse — which is what makes [`Carries::Marks`]
/// the answer rather than an assumption.
#[test]
fn a_page_the_viewer_holds_no_pixels_of_still_crosses_as_marks() {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf"),
    )
    .expect("the committed note is readable");
    let mut viewer = viewer_core::Viewer::new(900, 1200, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = events
        .iter()
        .find_map(|event| match event {
            Event::NeedsRender(request) => Some(request.clone()),
            _ => None,
        })
        .expect("opening a document asks for its first page");
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(request.page)) else {
        panic!("the page a render was asked for is a page the arrangement places");
    };

    let mut marks = Marks::default();
    assert_eq!(
        marks.decide(&request, Some(geometry.origin)),
        Carries::Marks,
        "a page of text is a small fraction of its own pixels"
    );
    marks.place(|page| (page == request.page).then_some(geometry.origin));

    // An empty list, which is exactly what the viewer answers once the only page on the
    // screen has been taken as marks.
    let encoded = encode_answer(&Answer::Frame(Vec::new()), &marks).expect("a frame crosses");
    let Reply::Frame(frames) = decode_answer(&encoded).expect("what was written reads back") else {
        panic!("a frame answer decodes as one");
    };
    let [only] = frames.as_slice() else {
        panic!("the page this store holds is the page that crossed: {frames:?}");
    };
    assert_eq!(only.page, request.page);
    assert_eq!(only.origin, geometry.origin);
    let crate::Payload::List { target, .. } = &only.payload else {
        panic!("the marks are what this store holds: {only:?}");
    };
    assert_eq!(
        (target.width, target.height),
        (request.target.width, request.target.height)
    );

    // And the eviction rule: a page the viewer will not place is one this store forgets, so
    // the reply goes back to carrying nothing rather than a page that has scrolled away.
    marks.place(|_| None);
    let encoded = encode_answer(&Answer::Frame(Vec::new()), &marks).expect("a frame crosses");
    let Reply::Frame(frames) = decode_answer(&encoded).expect("what was written reads back") else {
        panic!("a frame answer decodes as one");
    };
    assert!(frames.is_empty(), "{frames:?}");
}

/// A page past the bound whose marks cannot cross is drawn here as the window shows it, and
/// crosses as that window, to a host that said it draws such a page and to no other; the
/// window is drawn again only where a scroll leaves it (ADR 1986).
#[test]
fn a_window_drawn_here_crosses_where_the_page_could_not() {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf"),
    )
    .expect("the committed note is readable");
    let mut viewer = viewer_core::Viewer::new(800, 1000, 1.0);
    let mut request = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .find_map(|event| match event {
            Event::NeedsRender(request) => Some(request),
            _ => None,
        })
        .expect("opening a document asks for its first page");
    // The page at a target past the bound, its corner a thousand pixels up and left of the
    // viewport's: the viewport shows columns 1 000 to 1 799 and rows 1 000 to 1 999.
    request.target.width = 40_000;
    request.target.height = 50_000;
    let viewport = (800, 1000);
    let mut marks = Marks::default();
    marks.hold_window(&request, (-1000.0, -1000.0));

    // Nothing crosses until a window is drawn.
    let empty = encode_answer(&Answer::Frame(Vec::new()), &marks).expect("a frame crosses");
    let mut told = HeldLists::default();
    told.told(&Command::Oversize(viewer_core::Oversize::Listed));
    let Ok(Reply::Frame(frames)) = decode_answer_reusing(&empty, &mut told) else {
        panic!("a frame answer decodes as one");
    };
    assert!(frames.is_empty(), "{frames:?}");

    let owed = marks.windows_owed(viewport);
    let [(page, _, target, window)] = owed.as_slice() else {
        panic!("the one page held owes one window: {owed:?}");
    };
    assert_eq!((*page, *target), (request.page, request.target));
    assert_eq!(
        (window.x, window.y, window.width, window.height),
        (800, 750, 1200, 1500)
    );
    let raster = Raster {
        width: window.width,
        height: window.height,
        format: RasterFormat::Rgba8,
        data: vec![7; 1200 * 1500 * 4],
    };
    marks.drew(*page, *window, raster.clone());

    let encoded = encode_answer(&Answer::Frame(Vec::new()), &marks).expect("a frame crosses");
    let Ok(Reply::Frame(frames)) = decode_answer_reusing(&encoded, &mut told) else {
        panic!("a host that draws past the bound reads the window");
    };
    let [only] = frames.as_slice() else {
        panic!("the window is the page that crossed: {frames:?}");
    };
    assert_eq!((only.page, only.origin), (request.page, (-1000.0, -1000.0)));
    assert_eq!(
        only.payload,
        crate::Payload::Window {
            target: request.target,
            corner: (800, 750),
            raster: std::sync::Arc::new(raster.into()),
        }
    );
    // A host that never said so is handed nothing it did not ask for.
    assert!(decode_answer(&encoded).is_err());

    // A scroll inside the margin owes nothing; one past it owes the next window.
    marks.place(|_| Some((-1150.0, -1100.0)));
    assert_eq!(
        marks.windows_owed(viewport),
        [] as [(
            usize,
            std::sync::Arc<pdf_render::DisplayList>,
            pdf_render::TargetSpec,
            windowed::Window
        ); 0]
    );
    marks.place(|_| Some((-1300.0, -1000.0)));
    assert_eq!(marks.windows_owed(viewport).len(), 1);
    // A refused window lets the page go, naming its document for the sentence.
    assert_eq!(marks.refused_window(request.page), Some(DocumentId(1)));
    assert_eq!(
        marks.windows_owed(viewport),
        [] as [(
            usize,
            std::sync::Arc<pdf_render::DisplayList>,
            pdf_render::TargetSpec,
            windowed::Window
        ); 0]
    );
}

/// **A page the host asked for as windows is not encoded again** (ADR 2017): its next render
/// is held as windows without the list's encoding, which on the owner's witness is 0.6 s a
/// notch (ADR 1986 §1); and asked back, its next render crosses as its marks.
#[test]
fn a_page_asked_for_as_windows_is_held_as_windows_at_its_next_render() {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf"),
    )
    .expect("the committed note is readable");
    let mut viewer = viewer_core::Viewer::new(800, 1000, 1.0);
    let mut request = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .find_map(|event| match event {
            Event::NeedsRender(request) => Some(request),
            _ => None,
        })
        .expect("opening a document asks for its first page");
    request.target.width = 40_000;
    request.target.height = 50_000;
    let mut marks = Marks::default();
    let origin = Some((-1000.0, -1000.0));
    assert_eq!(marks.decide(&request, origin), Carries::Marks);
    marks.route(request.page, crate::Route::Window);
    assert_eq!(marks.decide(&request, origin), Carries::Window);
    assert!(marks.by_page.is_empty() && marks.windows.contains_key(&request.page));
    marks.route(request.page, crate::Route::Marks);
    assert_eq!(marks.decide(&request, origin), Carries::Marks);
    assert!(marks.windows.is_empty());
    // A page that leaves the arrangement is forgotten with the asking.
    marks.route(request.page, crate::Route::Window);
    marks.place(|_| None);
    assert!(marks.routed.is_empty());
}

/// A route crosses as the page and the route, and nothing else does (ADR 2017).
#[test]
fn a_route_crosses_as_its_page_and_its_route_and_nothing_else_does() {
    for route in [crate::Route::Marks, crate::Route::Window] {
        assert_eq!(
            decode_route(&encode_route(7, route)).expect("a route decodes"),
            (7, route)
        );
    }
    let mut unknown = encode_route(7, crate::Route::Window);
    if let Some(last) = unknown.last_mut() {
        *last = 2;
    }
    assert!(matches!(
        decode_route(&unknown),
        Err(ProtocolError::Unrecognised { value: 2, .. })
    ));
    let mut long = encode_route(7, crate::Route::Marks);
    long.push(0);
    assert!(matches!(
        decode_route(&long),
        Err(ProtocolError::Trailing { .. })
    ));
    let header = confined_transport::frame::header(FRAME_ROUTE, 9);
    assert_eq!(parse_frame_header(header), Some((FRAME_ROUTE, 9)));
}

/// A window is refused where no honest worker could have sent it: to a host that places none,
/// or not a part of its page (ADRs 1986, 2016).
#[test]
fn a_window_no_worker_could_have_drawn_is_refused() {
    let frame = |width: u32, height: u32, corner: (u32, u32), size: (u32, u32)| {
        let mut writer = Writer::new();
        writer.u8(answer_kind::FRAME).u64(1).usize(1);
        writer.usize(0).u8(PAYLOAD_WINDOW).u32(width).u32(height);
        display_list::write_transform(&mut writer, pdf_render::Transform::IDENTITY);
        let pixels = vec![0; (size.0 * size.1 * 4) as usize];
        writer
            .u32(corner.0)
            .u32(corner.1)
            .u32(size.0)
            .u32(size.1)
            .u8(0)
            .bytes(&pixels);
        writer.point((0.0, 0.0)).bool(false).u64(0);
        writer.finish()
    };
    // A host that never said it places a window refuses one of a page under the bound, and
    // reads it once it has (ADR 2016).
    let mut told = HeldLists::default();
    let refused = decode_answer_reusing(&frame(100, 100, (0, 0), (4, 4)), &mut told)
        .expect_err("a window to a host that places none");
    assert!(
        matches!(refused, ProtocolError::Unbuildable { what, .. } if what == "a window of a page"),
        "a window to a host that places none was refused as {refused}"
    );
    told.told(&Command::Oversize(viewer_core::Oversize::Listed));
    let past = 1 << 20;
    assert!(decode_answer_reusing(&frame(past, past, (5, 5), (4, 4)), &mut told).is_ok());
    assert!(decode_answer_reusing(&frame(100, 100, (0, 0), (4, 4)), &mut told).is_ok());
    for (width, height, corner, size, why) in [
        (
            100,
            100,
            (98, 0),
            (4, 4),
            "a window across a small page's edge",
        ),
        (
            past,
            past,
            (past - 2, 0),
            (4, 4),
            "a window across the page's edge",
        ),
        (past, past, (0, 0), (0, 4), "a window of no pixels"),
    ] {
        let refused =
            decode_answer_reusing(&frame(width, height, corner, size), &mut told).expect_err(why);
        assert!(
            matches!(refused, ProtocolError::Unbuildable { what, .. } if what == "a window of a page"),
            "{why} was refused as {refused}"
        );
    }
}

/// **A target is the one length on this boundary with no bytes behind it.**
///
/// ADR 0597's rule in a new place: a raster's dimensions are checked against samples the sender
/// had to write, so a claim costs the sender what it costs the reader — and a render target is
/// eight bytes that become however many pixels the *host* asks its allocator for. The last of
/// these four frames names a terabyte of pixels in a message the assertion below holds to a
/// couple of hundred bytes.
#[test]
fn a_target_no_render_request_could_have_asked_for_is_refused() {
    for (width, height, why) in [
        (0, 200, "a dimension of zero"),
        (100, 0, "a dimension of zero"),
        (
            pdf_render::MAX_EXTENT + 1,
            1,
            "a dimension past what an f32 resolves",
        ),
        (1 << 20, 1 << 20, "more pixels than a render request"),
    ] {
        let frame = a_list_frame(width, height);
        assert!(
            frame.len() < 256,
            "the point of this test is that the message is small: {} bytes",
            frame.len()
        );
        let refused = decode_answer(&frame).expect_err("a target this size is refused");
        // A host that draws a page past the bound from its marks admits the last, whose
        // pixels it never allocates, and still refuses the three no target can be (ADR 1944).
        let mut listing = HeldLists::default();
        listing.told(&Command::Oversize(viewer_core::Oversize::Listed));
        assert_eq!(
            decode_answer_reusing(&frame, &mut listing).is_ok(),
            why == "more pixels than a render request",
            "{width}x{height} ({why}) to a host that draws it from its marks"
        );
        assert!(
            matches!(refused, ProtocolError::Unbuildable { what, .. } if what == "a render target"),
            "{width}x{height} ({why}) was refused as {refused}"
        );
    }
}

/// A payload byte this build does not define is a refusal, not a raster read as a list.
#[test]
fn a_frame_payload_this_build_does_not_define_is_refused() {
    let mut writer = Writer::new();
    writer.u8(answer_kind::FRAME).u64(1).usize(1);
    writer.usize(0).u8(200);
    let refused = decode_answer(&writer.finish()).expect_err("200 is not a payload");
    assert_eq!(
        refused,
        ProtocolError::Unrecognised {
            what: "a frame payload",
            value: 200,
        }
    );
}

/// A command that does not wait for its page, and a page read on, are kinds this protocol defines, and
/// how long a page is read on is one of two things (ADR 10620).
#[test]
fn a_page_read_beside_the_answers_crosses_and_how_long_round_trips() {
    for kind in [
        FRAME_COMMAND_BESIDE,
        FRAME_READ_ON,
        FRAME_EVENTS_READING,
        FRAME_EVENTS_DRAWING,
    ] {
        let header = confined_transport::frame::header(kind, 0);
        assert_eq!(parse_frame_header(header), Some((kind, 0)));
    }
    for to_its_end in [false, true] {
        assert_eq!(decode_read_on(&encode_read_on(to_its_end)), Ok(to_its_end));
    }
    for refused in [&[][..], &[2], &[1, 0]] {
        assert!(decode_read_on(refused).is_err(), "{refused:?}");
    }
}

/// The read ahead's two frames are kinds this protocol defines, and its answer crosses each of
/// its three states and refuses anything else (ADR 4244).
#[test]
fn a_read_ahead_and_its_cancel_cross_and_its_answer_round_trips() {
    for kind in [
        FRAME_READ_AHEAD,
        FRAME_CANCEL_READ_AHEAD,
        FRAME_ANTICIPATE,
        FRAME_STEPS,
        FRAME_ALLOWED,
        FRAME_MARKED_PAGES,
        FRAME_METHOD,
    ] {
        let header = confined_transport::frame::header(kind, 0);
        assert_eq!(parse_frame_header(header), Some((kind, 0)));
    }
    for ahead in [
        crate::Ahead::Nothing,
        crate::Ahead::Started,
        crate::Ahead::Reading,
    ] {
        assert_eq!(
            decode_ahead_state(&encode_ahead_state(ahead)).ok(),
            Some(ahead)
        );
    }
    assert!(matches!(
        decode_ahead_state(&[]),
        Err(ProtocolError::Truncated { .. })
    ));
    assert!(matches!(
        decode_ahead_state(&[3]),
        Err(ProtocolError::Unrecognised { value: 3, .. })
    ));
    assert!(matches!(
        decode_ahead_state(&[0, 0]),
        Err(ProtocolError::Trailing { .. })
    ));
}

/// A one-page form whose one text field states `/V (Hello)` and no appearance, so ISO 32000-2
/// §12.7.4.3 constructs the appearance that prints, with a cross-reference table that is the
/// file's own.
fn a_filled_form() -> Vec<u8> {
    use std::fmt::Write as _;
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 12 Tf 0 g) \
         /DR << /Font << /Helv 4 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << >> /Annots [5 0 R] >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /F 4 /Rect [20 240 200 270] \
         /P 3 0 R /DA (/Helv 12 Tf 0 g) /V (Hello) >>",
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, body) in (1_usize..).zip(objects) {
        offsets.push(out.len());
        let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
    }
    let xref = out.len();
    // Object zero, the free list's head, and the five above it.
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// ADR 4340's first check crosses with the page it was run on: the confined process interprets
/// for paper and runs the check (`viewer_core::PrintPage::fields`), and a host that prints what
/// came back must be able to refuse a job for a field the check found missing, which it can only
/// do with the field's verdict in hand and not only its sentence (ADR 4337 point 5).
#[test]
fn a_print_page_carries_its_fields_across() {
    let mut viewer = viewer_core::Viewer::new(400, 400, 1.0);
    let _: Vec<Event> = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: a_filled_form().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let _: Vec<Event> = viewer
        .handle(Command::Print(viewer_core::Printing::Start(
            viewer_core::Sheet {
                media: Some([0.0, 0.0, 595.0, 842.0]),
                scale: 300.0 / 72.0,
                page_scale: 1.0,
            },
        )))
        .collect();
    let answer = viewer.query(Query::PrintPage(0));
    let Answer::PrintPage(page) = &answer else {
        panic!("a job is running, so page one prints: {answer:?}");
    };
    assert_eq!(
        page.fields.len(),
        1,
        "the field holds a value: {:?}",
        page.fields
    );
    let encoded = encode_answer(&answer, &Marks::default()).expect("a print page crosses");
    let Reply::PrintPage {
        fields,
        reports,
        annotations_lost,
        ..
    } = decode_answer(&encoded).expect("what was written reads back")
    else {
        panic!("a print page answer decodes as one");
    };
    assert_eq!(
        fields, page.fields,
        "the check's verdicts changed on the way through"
    );
    assert_eq!(reports, page.reports);
    assert_eq!(annotations_lost, page.annotations_lost);
}

/// Every path a list's fills share, nested groups included, by address.
fn filled_outlines(commands: &[pdf_render::Command], into: &mut Vec<usize>) {
    for command in commands {
        match command {
            pdf_render::Command::Fill { path, .. } => {
                into.push(std::sync::Arc::as_ptr(path) as usize);
            }
            pdf_render::Command::Group { commands, .. } => filled_outlines(commands, into),
            _ => {}
        }
    }
}

/// ADR 4494: a print page's glyph marks cross with it, each naming the decoded list's own outline,
/// so that a spool on the host's side finds the fill a mark names by the `Arc` it shares, which is
/// how `print_job::xps` matches them (`pdf_render::provenance`).
#[test]
fn a_print_page_carries_its_glyph_marks_across_holding_the_decoded_lists_outlines() {
    let mut viewer = viewer_core::Viewer::new(400, 400, 1.0);
    let _: Vec<Event> = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: a_filled_form().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let _: Vec<Event> = viewer
        .handle(Command::Print(viewer_core::Printing::Start(
            viewer_core::Sheet {
                media: Some([0.0, 0.0, 595.0, 842.0]),
                scale: 300.0 / 72.0,
                page_scale: 1.0,
            },
        )))
        .collect();
    let answer = viewer.query(Query::PrintPage(0));
    let Answer::PrintPage(page) = &answer else {
        panic!("a job is running, so page one prints: {answer:?}");
    };
    assert!(
        !page.glyphs.is_empty(),
        "the field's value is filled glyphs, so the page marks them"
    );
    let encoded = encode_answer(&answer, &Marks::default()).expect("a print page crosses");
    let Reply::PrintPage {
        list,
        glyphs,
        images,
        unmarked_glyphs,
        ..
    } = decode_answer(&encoded).expect("what was written reads back")
    else {
        panic!("a print page answer decodes as one");
    };
    let mut outlines = Vec::new();
    filled_outlines(list.commands(), &mut outlines);
    assert_eq!(glyphs.len(), page.glyphs.len(), "every mark crossed");
    for (crossed, mark) in glyphs.iter().zip(page.glyphs.iter()) {
        assert!(
            outlines.contains(&(std::sync::Arc::as_ptr(&crossed.outline) as usize)),
            "the crossed mark names a fill of the decoded list"
        );
        assert_eq!(*crossed.outline, *mark.outline);
        assert_eq!(
            (crossed.transform, crossed.font, crossed.code, &crossed.text),
            (mark.transform, mark.font, mark.code, &mark.text)
        );
        assert_eq!(crossed.advance.to_bits(), mark.advance.to_bits());
    }
    assert_eq!(*images, *page.images);
    assert_eq!(unmarked_glyphs, page.unmarked_glyphs);
}

/// A page whose text, an `f*` ring and a stroke are each painted with one coloured tiling
/// (ISO 32000-2 §8.7.3), a blue and a green square in a ten-unit cell.
fn a_tiled_page() -> Vec<u8> {
    use std::fmt::Write as _;
    let content = "/Pattern cs /P scn /Pattern CS /P SCN BT /F1 48 Tf 40 220 Td (Ab) Tj ET \
                   40 40 200 100 re 100 70 60 40 re f* 6 w 30 170 m 250 190 l S";
    let cell = "0.1 0.2 0.7 rg 1 1 4 4 re f 0.1 0.6 0.2 rg 6 6 3 3 re f";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /Font << /F1 6 0 R >> /Pattern << /P 5 0 R >> >> /Contents 4 0 R >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len().saturating_add(1)
        ),
        format!(
            "<< /Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 10 10] \
             /XStep 10 /YStep 10 /Resources << >> /Length {} >>\nstream\n{cell}\nendstream",
            cell.len().saturating_add(1)
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, body) in (1_usize..).zip(&objects) {
        offsets.push(out.len());
        let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A viewer holding `bytes` with a 300 dpi job running, as the confined process holds one.
fn printing(bytes: Vec<u8>) -> viewer_core::Viewer {
    let mut viewer = viewer_core::Viewer::new(400, 400, 1.0);
    let _: Vec<Event> = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let _: Vec<Event> = viewer
        .handle(Command::Print(viewer_core::Printing::Start(
            viewer_core::Sheet {
                media: Some([0.0, 0.0, 595.0, 842.0]),
                scale: 300.0 / 72.0,
                page_scale: 1.0,
            },
        )))
        .collect();
    viewer
}

/// Whether two tiling records say the same thing, the cell compared by value.
fn same_tiling(crossed: &pdf_render::TilingMark, sent: &pdf_render::TilingMark) -> bool {
    (
        &crossed.commands,
        crossed.region_clip,
        crossed.matrix,
        crossed.step,
        crossed.site,
        crossed.bbox,
    ) == (
        &sent.commands,
        sent.region_clip,
        sent.matrix,
        sent.step,
        sent.site,
        sent.bbox,
    ) && *crossed.cell == *sent.cell
}

/// ADR 5046: a print page's tiling records cross with it — a tiled glyph's on its mark, a tiled
/// fill's and a tiled stroke's in their own table — each naming the decoded list's own outline and
/// a cell the list's body carried, so that a confined print gets the brushes one in process gets.
#[test]
fn a_print_page_carries_its_tiling_records_across() {
    let viewer = printing(a_tiled_page());
    let answer = viewer.query(Query::PrintPage(0));
    let Answer::PrintPage(page) = &answer else {
        panic!("a job is running, so page one prints: {answer:?}");
    };
    let tiled_glyphs = page
        .glyphs
        .iter()
        .filter(|mark| mark.tiling.is_some())
        .count();
    assert_eq!(tiled_glyphs, 2, "both glyphs are tiled");
    assert_eq!(
        page.tiled_fills.len(),
        2,
        "the ring's fill and the line's stroke"
    );
    let encoded = encode_answer(&answer, &Marks::default()).expect("a print page crosses");
    let Reply::PrintPage {
        list,
        glyphs,
        tiled_fills,
        ..
    } = decode_answer(&encoded).expect("what was written reads back")
    else {
        panic!("a print page answer decodes as one");
    };
    assert_eq!(
        list.commands(),
        page.list.commands(),
        "the list crossed whole"
    );
    assert_eq!(glyphs.len(), page.glyphs.len(), "every mark crossed");
    for (crossed, sent) in glyphs.iter().zip(page.glyphs.iter()) {
        match (&crossed.tiling, &sent.tiling) {
            (Some(crossed), Some(sent)) => assert!(same_tiling(crossed, sent)),
            (None, None) => {}
            other => panic!("a glyph's record changed crossing: {other:?}"),
        }
    }
    assert_eq!(
        tiled_fills.len(),
        page.tiled_fills.len(),
        "every record crossed"
    );
    for (crossed, sent) in tiled_fills.iter().zip(page.tiled_fills.iter()) {
        assert_eq!(*crossed.outline, *sent.outline);
        assert_eq!(
            (crossed.transform, &crossed.part),
            (sent.transform, &sent.part)
        );
        assert!(same_tiling(&crossed.tiling, &sent.tiling));
    }
    let stroke = tiled_fills
        .iter()
        .find_map(|fill| match &fill.part {
            pdf_render::TiledPart::Stroke { shape, .. } => Some((fill, *shape)),
            pdf_render::TiledPart::Fill(_) => None,
        })
        .expect("the line's stroke crossed");
    let shaping = list
        .soft_mask(stroke.1)
        .expect("the shape is the decoded list's");
    let [pdf_render::Command::Stroke { path, .. }] = shaping.commands.as_slice() else {
        panic!("the shape strokes the line: {:?}", shaping.commands);
    };
    assert!(
        std::sync::Arc::ptr_eq(path, &stroke.0.outline),
        "the record names the decoded shape's own outline"
    );
}

/// ADR 5046: a tiling record the list does not hold is refused by the field it names — tiles past
/// the list's commands, a clip past its clips, a cell past the body's, a lattice of no step in
/// either direction or with a number that is not one — and never handed to a writer that would
/// replace commands by it.
#[test]
fn a_hostile_tiling_record_is_refused_by_name() {
    let viewer = printing(a_tiled_page());
    let answer = viewer.query(Query::PrintPage(0));
    let Answer::PrintPage(page) = &answer else {
        panic!("a job is running, so page one prints: {answer:?}");
    };
    let sent = page.tiled_fills.first().expect("a record").clone();
    let encoded = |edit: &dyn Fn(&mut pdf_render::TilingMark)| {
        let mut tiling = sent.tiling.as_ref().clone();
        edit(&mut tiling);
        let marked = display_list::Marked {
            tiled_fills: vec![pdf_render::TiledFill {
                tiling: std::sync::Arc::new(tiling),
                ..sent.clone()
            }],
            ..display_list::Marked::default()
        };
        display_list::encode_marked(&page.list, &marked).expect("the page encodes")
    };
    let refusal = |edit: &dyn Fn(&mut pdf_render::TilingMark)| {
        let bytes = encoded(edit);
        display_list::decode_marked(&mut Reader::new(&[]), &bytes)
            .expect_err("the record is refused")
    };
    let clips = u32::try_from(page.list.clip_count()).expect("a page's clips are few");
    assert!(matches!(
        refusal(&|tiling| tiling.region_clip = Some(pdf_render::ClipId::new(clips))),
        ProtocolError::OutOfTable {
            what: "a tiling mark's clip",
            ..
        }
    ));
    // The cell is an index the encoder writes and no field of the record, so it is edited where it
    // stands: after the record's commands and its absent clip. The body holds this record's cell
    // alone, so the first index past it is one.
    let mut bytes = encoded(&|tiling| tiling.region_clip = None);
    let commands = &sent.tiling.commands;
    let mut record = Vec::new();
    for bound in [commands.start, commands.end] {
        record.extend_from_slice(&(bound as u64).to_be_bytes());
    }
    record.extend_from_slice(&[0, 0, 0, 0, 0]);
    let at = bytes
        .windows(record.len())
        .rposition(|window| window == record)
        .expect("the record is in the body");
    *bytes
        .get_mut(at.saturating_add(record.len()).saturating_sub(1))
        .expect("the cell's last byte") = 1;
    assert!(matches!(
        display_list::decode_marked(&mut Reader::new(&[]), &bytes)
            .expect_err("the record is refused"),
        ProtocolError::OutOfTable {
            what: "a tiling mark's cell",
            index: 1,
            held: 1,
        }
    ));
    let past = page.list.command_count().saturating_add(1);
    assert!(matches!(
        refusal(&|tiling| tiling.commands = 0..past),
        ProtocolError::OutOfTable {
            what: "a tiling mark's commands",
            ..
        }
    ));
    assert!(matches!(
        refusal(&|tiling| tiling.commands = 3..3),
        ProtocolError::OutOfTable {
            what: "a tiling mark's commands",
            ..
        }
    ));
    let lattices: [&dyn Fn(&mut pdf_render::TilingMark); 4] = [
        &|tiling| tiling.step = (0.0, 10.0),
        &|tiling| tiling.step = (10.0, 0.0),
        &|tiling| tiling.site = (f32::NAN, 0.0),
        &|tiling| tiling.bbox = Some([f32::NAN, 0.0, 1.0, 1.0]),
    ];
    for (which, edit) in lattices.into_iter().enumerate() {
        let refused = refusal(edit);
        assert!(
            matches!(
                refused,
                ProtocolError::Unbuildable {
                    what: "a tiling mark's lattice",
                    ..
                }
            ),
            "lattice {which}: {refused:?}"
        );
    }
}

/// A page that fills and strokes in one `ICCBased` space over sRGB2014 (§8.6.5.5), and fills once
/// in `DeviceRGB`.
fn an_iccbased_page() -> Vec<u8> {
    use std::fmt::Write as _;
    let profile = include_bytes!("../../../../../data/icc/sRGB2014.icc");
    let mut hex = String::new();
    for byte in profile {
        let _ = write!(hex, "{byte:02X}");
    }
    let content = "/A cs 0.2 0.4 0.6 sc 10 10 100 100 re f /A CS 1 0 0 SC 4 w 10 200 m 200 200 l S \
                   0 0 1 rg 150 10 50 50 re f";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /ColorSpace << /A [/ICCBased 5 0 R] >> >> /Contents 4 0 R >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        format!(
            "<< /N 3 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\nendstream",
            hex.len().saturating_add(1)
        ),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, body) in (1_usize..).zip(&objects) {
        offsets.push(out.len());
        let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// ADR 4618 point 1: a print page's colour marks cross with it, each naming a path of the decoded
/// list, and the profile both share crosses once and is one allocation on this side.
#[test]
fn a_print_page_carries_its_colour_marks_across_holding_the_decoded_lists_paths() {
    let mut viewer = viewer_core::Viewer::new(400, 400, 1.0);
    let _: Vec<Event> = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: an_iccbased_page().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let _: Vec<Event> = viewer
        .handle(Command::Print(viewer_core::Printing::Start(
            viewer_core::Sheet {
                media: Some([0.0, 0.0, 595.0, 842.0]),
                scale: 300.0 / 72.0,
                page_scale: 1.0,
            },
        )))
        .collect();
    let answer = viewer.query(Query::PrintPage(0));
    let Answer::PrintPage(page) = &answer else {
        panic!("a job is running, so page one prints: {answer:?}");
    };
    assert_eq!(page.colours.len(), 2, "the ICCBased fill and stroke");
    let encoded = encode_answer(&answer, &Marks::default()).expect("a print page crosses");
    let Reply::PrintPage {
        list,
        colours,
        colours_in_srgb,
        ..
    } = decode_answer(&encoded).expect("what was written reads back")
    else {
        panic!("a print page answer decodes as one");
    };
    assert_eq!(colours_in_srgb, page.colours_in_srgb);
    assert_eq!(colours.len(), page.colours.len(), "every mark crossed");
    let paths: Vec<usize> = list
        .commands()
        .iter()
        .filter_map(|command| match command {
            pdf_render::Command::Fill { path, .. } | pdf_render::Command::Stroke { path, .. } => {
                Some(std::sync::Arc::as_ptr(path) as usize)
            }
            _ => None,
        })
        .collect();
    for (crossed, mark) in colours.iter().zip(page.colours.iter()) {
        assert!(
            paths.contains(&(std::sync::Arc::as_ptr(&crossed.path) as usize)),
            "the crossed mark names a path of the decoded list"
        );
        assert_eq!(
            (
                &*crossed.path,
                crossed.transform,
                crossed.stroke,
                crossed.painted,
                &crossed.components,
                &crossed.profile
            ),
            (
                &*mark.path,
                mark.transform,
                mark.stroke,
                mark.painted,
                &mark.components,
                &mark.profile
            )
        );
    }
    assert!(
        std::sync::Arc::ptr_eq(&colours[0].profile, &colours[1].profile),
        "one profile, one part"
    );
}

/// A page of one image per layout in `images`, each a mark at the identity.
fn a_page_of_images(images: Vec<pdf_render::Image>) -> pdf_render::DisplayList {
    use pdf_render::{BlendMode, Command as Mark, DisplayList, ImageSource, Transform};

    let mut list = DisplayList::new(Size::new(10.0, 20.0));
    for image in images {
        list.push(Mark::Image {
            image: ImageSource::Decoded(image),
            transform: Transform::IDENTITY,
            alpha: 1.0,
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
    }
    list
}

/// An image crosses in the layout it was held in, one byte a sample where that is one, and the
/// layout is what tells four grey samples from one RGBA sample of the same four bytes: the three
/// images below share one entry of the samples table and decode as three images (ADR 6453).
#[test]
fn an_images_layout_crosses_with_its_samples() {
    use pdf_render::{Image, SampleAlpha, SampleLayout};

    let bytes = std::sync::Arc::new(vec![0x40_u8, 0x80, 0xC0, 0xFF]);
    let image = |side: u32, layout: SampleLayout| Image {
        width: side,
        height: side,
        data: std::sync::Arc::clone(&bytes),
        layout,
        interpolate: false,
        sample_alpha: SampleAlpha::Shape,
    };
    let sent = a_page_of_images(vec![
        image(2, SampleLayout::Grey),
        image(
            2,
            SampleLayout::Coverage {
                paint: [1, 2, 3, 255],
            },
        ),
        image(1, SampleLayout::Rgba),
    ]);
    let reply = decode_answer_reusing(
        &a_frame_carrying(0, 100, 200, &sent),
        &mut HeldLists::default(),
    )
    .expect("a frame of one-byte images decodes");
    let received = the_list_of(&reply);
    assert_eq!(received.commands(), sent.commands());
    let samples: Vec<_> = received
        .commands()
        .iter()
        .filter_map(|mark| match mark {
            pdf_render::Command::Image {
                image: pdf_render::ImageSource::Decoded(image),
                ..
            } => Some(std::sync::Arc::clone(&image.data)),
            _ => None,
        })
        .collect();
    assert_eq!(samples.len(), 3);
    assert!(
        samples
            .windows(2)
            .all(|pair| std::sync::Arc::ptr_eq(&pair[0], &pair[1])),
        "one run of samples crossed once and is held once"
    );

    // A grey image stated over four bytes a sample is refused: its samples are held to its layout.
    let inconsistent = a_page_of_images(vec![Image {
        width: 1,
        height: 1,
        ..image(2, SampleLayout::Grey)
    }]);
    assert!(matches!(
        decode_answer_reusing(
            &a_frame_carrying(0, 100, 200, &inconsistent),
            &mut HeldLists::default(),
        ),
        Err(ProtocolError::Unbuildable {
            what: "an image",
            ..
        })
    ));
}

/// A real press profile of four components, carried for the archive's press conversions
/// (`data/icc/PROVENANCE.md`).
fn a_press() -> pdf_model::output_intent::PrintPress {
    let bytes: std::sync::Arc<[u8]> = std::sync::Arc::from(
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../data/icc/GRACoL2006_Coated1v2.icc"
        ))
        .as_slice(),
    );
    pdf_model::output_intent::PrintPress {
        profile: std::sync::Arc::new(
            pdf_model::icc::Profile::parse(&bytes).expect("the press profile parses"),
        ),
        bytes,
        intent: pdf_model::output_intent::OutputIntent {
            subtype: Some("GTS_PDFX".to_owned()),
            condition: Some("GRACoL 2006 Coated".to_owned()),
        },
        drawn_in: true,
    }
}

/// Page one of the filled form, asked under a running print job, handed to `with`.
fn with_a_print_page<T>(with: impl FnOnce(Answer<'_>) -> T) -> T {
    let mut viewer = viewer_core::Viewer::new(400, 400, 1.0);
    let _: Vec<Event> = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: a_filled_form().into(),
            password: None,
            fragment: None,
        })
        .collect();
    let _: Vec<Event> = viewer
        .handle(Command::Print(viewer_core::Printing::Start(
            viewer_core::Sheet {
                media: Some([0.0, 0.0, 595.0, 842.0]),
                scale: 300.0 / 72.0,
                page_scale: 1.0,
            },
        )))
        .collect();
    with(viewer.query(Query::PrintPage(0)))
}

/// ADR 9054: the press a print page's output intent names crosses with the page — its profile's
/// bytes and the two strings a person recognises it by — and is parsed on the side that holds the
/// printer, which spools the page in that press's colourants.
#[test]
fn a_print_page_carries_its_press_across_parsed_on_the_printers_side() {
    let encoded = with_a_print_page(|mut answer| {
        let Answer::PrintPage(page) = &mut answer else {
            panic!("a job is running, so page one prints: {answer:?}");
        };
        page.press = Some(a_press());
        encode_answer(&answer, &Marks::default()).expect("a print page crosses")
    });
    let Reply::PrintPage { press, .. } = decode_answer(&encoded).expect("it reads back") else {
        panic!("a print page answer decodes as one");
    };
    let crate::CrossedPress(press) = *press.expect("the press crossed");
    assert_eq!(press.bytes, a_press().bytes);
    assert_eq!(press.intent, a_press().intent);
    assert!(
        press.drawn_in,
        "whether the page is drawn in its press crosses"
    );
    assert_eq!(press.profile.channels(), 4, "parsed on this side");

    // The filled form states no output intent, so its page names no press.
    let encoded = with_a_print_page(|answer| {
        encode_answer(&answer, &Marks::default()).expect("a print page crosses")
    });
    let Reply::PrintPage { press, .. } = decode_answer(&encoded).expect("it reads back") else {
        panic!("a print page answer decodes as one");
    };
    assert!(press.is_none(), "a page drawn through no intent names none");

    // A page that names a press and is not drawn in it says so.
    let encoded = with_a_print_page(|mut answer| {
        let Answer::PrintPage(page) = &mut answer else {
            panic!("a job is running, so page one prints: {answer:?}");
        };
        page.press = Some(pdf_model::output_intent::PrintPress {
            drawn_in: false,
            ..a_press()
        });
        encode_answer(&answer, &Marks::default()).expect("a print page crosses")
    });
    let Reply::PrintPage { press, .. } = decode_answer(&encoded).expect("it reads back") else {
        panic!("a print page answer decodes as one");
    };
    let crate::CrossedPress(press) = *press.expect("the press crossed");
    assert!(!press.drawn_in, "and so does its not being drawn there");
}

/// The worker's profile is a claim: bytes that are no ICC profile, and those of a real one of three
/// components, refuse the answer, rather than leave a spool converted through a profile nobody
/// chose.
#[test]
fn a_print_page_whose_press_is_no_four_component_profile_is_refused() {
    let of_three = include_bytes!("../../../../../data/icc/sRGB2014.icc").as_slice();
    assert_eq!(
        pdf_model::icc::Profile::parse(of_three).map(|profile| profile.channels()),
        Some(3),
        "the second claim is a profile, and of three components"
    );
    for claimed in [b"not a profile".as_slice(), of_three] {
        let encoded = with_a_print_page(|mut answer| {
            let Answer::PrintPage(page) = &mut answer else {
                panic!("a job is running, so page one prints: {answer:?}");
            };
            let mut press = a_press();
            press.bytes = std::sync::Arc::from(claimed);
            page.press = Some(press);
            encode_answer(&answer, &Marks::default()).expect("a print page crosses")
        });
        assert!(
            matches!(
                decode_answer(&encoded),
                Err(ProtocolError::Unbuildable {
                    what: "a press's profile",
                    ..
                })
            ),
            "the claim of {} bytes is refused",
            claimed.len()
        );
    }
}

/// A frame answer naming page `page` as the one last sent, in the form `kind` names.
fn named_again(page: usize, kind: u8) -> Vec<u8> {
    let mut writer = Writer::new();
    writer.u8(answer_kind::FRAME).u64(2).usize(1);
    writer.usize(page).u8(kind);
    if kind == PAYLOAD_LIST_AGAIN {
        writer.u32(50).u32(100);
        display_list::write_transform(&mut writer, pdf_render::Transform::IDENTITY);
    }
    writer.point((7.0, 8.0)).bool(false).u64(0);
    writer.finish()
}

/// One frame carrying a 2 by 2 raster of page 0, every sample `level`.
fn a_raster_frame(level: u8) -> Vec<u8> {
    let mut writer = Writer::new();
    writer.u8(answer_kind::FRAME).u64(1).usize(1);
    writer.usize(0).u8(PAYLOAD_RASTER).u32(2).u32(2).u8(0);
    writer.bytes(&[level; 16]);
    writer.point((0.0, 0.0)).bool(false).u64(0);
    writer.finish()
}

/// A page named as the one last sent is the page the host holds, whole, where it is placed now; the
/// marks take the target that came with the name (ADR 10210).
#[test]
fn a_page_named_as_the_one_last_sent_is_the_one_held() {
    let mut held = HeldLists::default();
    let first = decode_answer_reusing(&a_raster_frame(9), &mut held).expect("a frame");
    let again = decode_answer_reusing(&named_again(0, PAYLOAD_PIXELS_AGAIN), &mut held)
        .expect("the page is held");
    let (Reply::Frame(first), Reply::Frame(again)) = (first, again) else {
        panic!("a frame answer decodes as one");
    };
    assert_eq!(first[0].payload, again[0].payload);
    assert!(again[0].again && !first[0].again);
    assert_eq!((again[0].origin, again[0].bytes), ((7.0, 8.0), 1));

    let first = decode_answer_reusing(&a_list_frame(100, 200), &mut held).expect("a frame");
    let again = decode_answer_reusing(&named_again(0, PAYLOAD_LIST_AGAIN), &mut held)
        .expect("the marks are held");
    assert!(std::sync::Arc::ptr_eq(
        &the_list_of(&first),
        &the_list_of(&again)
    ));
    let Reply::Frame(again) = again else {
        panic!("a frame answer decodes as one");
    };
    assert!(matches!(
        again[0].payload,
        crate::Payload::List { target, .. } if (target.width, target.height) == (50, 100)
    ));
}

/// **A claim the host does not hold is a refusal and never a picture** (ADR 10210): a page never
/// sent, a page of an answer before the last, a page held in the other form, and any page at all once
/// an answer was lost.
#[test]
fn a_page_wrongly_named_as_the_one_last_sent_is_refused() {
    let refused = |held: &mut HeldLists, page: usize, kind: u8| {
        assert!(
            matches!(
                decode_answer_reusing(&named_again(page, kind), held),
                Err(ProtocolError::Unbuildable { .. })
            ),
            "page {page} named in form {kind}"
        );
    };
    for kind in [PAYLOAD_PIXELS_AGAIN, PAYLOAD_LIST_AGAIN] {
        refused(&mut HeldLists::default(), 0, kind);
    }
    let mut held = HeldLists::default();
    decode_answer_reusing(&a_raster_frame(9), &mut held).expect("a frame");
    refused(&mut held, 0, PAYLOAD_LIST_AGAIN);
    refused(&mut held, 1, PAYLOAD_PIXELS_AGAIN);
    decode_answer_reusing(&a_list_frame_of(0, 100, 200), &mut held).expect("a frame");
    refused(&mut held, 0, PAYLOAD_PIXELS_AGAIN);
    refused(&mut held, 1, PAYLOAD_LIST_AGAIN);
    held.lost_the_answer();
    refused(&mut held, 0, PAYLOAD_LIST_AGAIN);
    assert_eq!(
        held.held(),
        FrameHeld::default(),
        "the next question asks for every page whole"
    );
}

/// **A page the reader turned back onto is held as every other page of the answer is**, so the worker
/// may name it in the next one: a turn forward, a turn back and a move of the pointer.
#[test]
fn a_page_turned_back_onto_may_be_named_as_the_one_last_sent() {
    let mut held = HeldLists::default();
    let frame = |page: usize| a_list_frame_of(page, 100, 200);
    let one = decode_answer_reusing(&frame(0), &mut held).expect("a frame");
    decode_answer_reusing(&frame(1), &mut held).expect("a frame");
    decode_answer_reusing(&frame(0), &mut held).expect("a frame");
    let again = decode_answer_reusing(&named_again(0, PAYLOAD_LIST_AGAIN), &mut held)
        .expect("the page turned back onto is held");
    assert!(std::sync::Arc::ptr_eq(
        &the_list_of(&one),
        &the_list_of(&again)
    ));
}

/// **A turn back is answered with the name of the page and not the page** (ADR 11198): the question
/// says the page left is held, and what the worker names is the same marks. A page left before that one
/// is on neither side's list, and a host that keeps none, or lost an answer since, is named none.
#[test]
fn a_page_turned_away_from_is_named_on_the_way_back() {
    let mut held = HeldLists::default();
    let numbered = |page: usize, answer: u64| {
        let mut bytes = a_list_frame_of(page, 100, 200);
        bytes[1..9].copy_from_slice(&answer.to_be_bytes());
        bytes
    };
    let one = decode_answer_reusing(&numbered(0, 1), &mut held).expect("a frame");
    decode_answer_reusing(&numbered(1, 2), &mut held).expect("a frame");
    assert_eq!(
        held.held(),
        FrameHeld {
            answer: 2,
            left: true,
        }
    );
    let back = decode_answer_reusing(&named_again(0, PAYLOAD_LIST_AGAIN), &mut held)
        .expect("the page left is held");
    assert!(std::sync::Arc::ptr_eq(
        &the_list_of(&one),
        &the_list_of(&back)
    ));
    decode_answer_reusing(&numbered(2, 4), &mut held).expect("a frame");
    assert!(held.held().left, "page 0 is");
    assert!(
        decode_answer_reusing(&named_again(1, PAYLOAD_LIST_AGAIN), &mut held).is_err(),
        "page 1 was left before it"
    );

    held.told(&Command::MemoBudget(0));
    decode_answer_reusing(&numbered(3, 5), &mut held).expect("a frame");
    assert!(!held.held().left, "nothing is kept where no memo is");
    held.told(&Command::MemoBudget(usize::MAX));
    decode_answer_reusing(&numbered(4, 6), &mut held).expect("a frame");
    assert!(held.held().left);
    held.lost_the_answer();
    assert!(!held.held().left, "the worker forgets them with the answer");
}

/// The worker's half: a page is named from before the last answer only where it is the same marks and
/// the host says it holds them; the two sides keep the same pages by one rule.
#[test]
fn a_page_left_is_named_only_to_a_host_that_holds_it() {
    let list = |level: f32| {
        std::sync::Arc::new(pdf_render::DisplayList::new(Size {
            width: level,
            height: 1.0,
        }))
    };
    let (one, other) = (list(1.0), list(2.0));
    let mut sent = Sent::default();
    let mut turned_to = |page: usize, marks: &std::sync::Arc<pdf_render::DisplayList>, answer| {
        sent.next(FrameHeld {
            answer,
            ..FrameHeld::default()
        });
        sent.is([(page, SentPage::marks(marks))].into());
    };
    turned_to(0, &one, 0);
    turned_to(1, &other, 1);
    let held = |left| FrameHeld { answer: 2, left };
    let carried = |sent: &Sent, marks, left| sent.carried(0, &SentPage::marks(marks), held(left));
    assert!(carried(&sent, &one, true));
    assert!(!carried(&sent, &other, true), "an edit made other marks");
    assert!(!carried(&sent, &one, false), "the host let it go");
    // A page of pixels that leaves is not kept by the host, and leaves what it does keep standing.
    sent.next(held(true));
    sent.is([(2, SentPage::Pixels(a_serial()))].into());
    sent.next(FrameHeld {
        answer: 3,
        left: true,
    });
    sent.is([(3, SentPage::marks(&other))].into());
    assert!(!carried(&sent, &one, true), "page 1 is what was left last");
    assert!(sent.carried(1, &SentPage::marks(&other), held(true)));
    sent.next(held(true));
    assert!(
        !sent.carried(1, &SentPage::marks(&other), held(true)),
        "a host that lost the last answer is named nothing from before it"
    );
}

/// The serial of pixels of their own.
fn a_serial() -> viewer_core::PixelSerial {
    viewer_core::PagePixels::new(Raster {
        width: 0,
        height: 0,
        format: RasterFormat::Rgba8,
        data: Vec::new(),
    })
    .serial()
}

/// **A letter crosses as the letter** (ADR 11199): what the worker writes of two rasters, read over the
/// first by the host, is the second, for a change in one place, in two far apart, at the edges, and none.
#[test]
fn only_the_pixels_that_changed_cross() {
    let page = |marked: &[(usize, usize)]| {
        let (width, height) = (40_usize, 50_usize);
        let mut data = vec![255_u8; width * height * 4];
        for (x, y) in marked {
            data[(y * width + x) * 4] = 0;
        }
        viewer_core::PagePixels::new(Raster {
            width: 40,
            height: 50,
            format: RasterFormat::Rgba8,
            data,
        })
    };
    let mut held = HeldLists::default();
    let mut sent = Sent::default();
    let mut lengths = Vec::new();
    for (answer, marked) in [
        &[][..],
        &[(5, 6), (7, 7)],
        &[(5, 6), (39, 49), (0, 0)],
        &[(5, 6), (39, 49), (0, 0)],
    ]
    .into_iter()
    .enumerate()
    {
        let pixels = page(marked);
        let frames = vec![viewer_core::FrameView {
            page: 0,
            raster: &pixels,
            origin: (0.0, 0.0),
        }];
        let mut asked = held.held();
        assert_eq!(asked.answer, answer as u64);
        asked.left = false;
        let bytes =
            encode_answer_after(&Answer::Frame(frames), &Marks::default(), &mut sent, asked)
                .expect("a frame crosses");
        lengths.push(bytes.len());
        let Ok(Reply::Frame(shown)) = decode_answer_reusing(&bytes, &mut held) else {
            panic!("a frame answer decodes as one");
        };
        assert_eq!(
            shown[0].payload,
            crate::Payload::Raster(std::sync::Arc::new(pixels))
        );
        assert_eq!(shown[0].again, answer == 3, "the same picture is named");
    }
    assert!(
        lengths[0] > 8000 && lengths[1..].iter().all(|length| *length < 1000),
        "{lengths:?}"
    );
}

/// Pixels of another extent, and a page that is half another, cross whole.
#[test]
fn a_page_that_is_mostly_other_pixels_crosses_whole() {
    let raster = |width: u32, height: u32, level: u8| Raster {
        width,
        height,
        format: RasterFormat::Rgba8,
        data: vec![level; (width * height * 4) as usize],
    };
    assert!(changes::changed(&raster(8, 8, 0), &raster(8, 8, 1)).is_none());
    assert!(changes::changed(&raster(8, 8, 0), &raster(4, 16, 0)).is_none());
    assert_eq!(
        changes::changed(&raster(8, 8, 0), &raster(8, 8, 0)),
        Some(Vec::new())
    );
}

/// **A box the worker claims is held to the pixels it is a part of** (ADR 11199): one that leaves the
/// page, one of nothing, one whose bytes are not its extent's, more of them than bands, and one of a
/// page whose pixels this side does not hold are each a refusal.
#[test]
fn a_box_that_is_not_a_part_of_the_page_is_refused() {
    let read = |page: usize, boxes: &[([usize; 4], usize)]| {
        let mut held = HeldLists::default();
        decode_answer_reusing(&a_raster_frame(9), &mut held).expect("a frame");
        let mut writer = Writer::new();
        writer.u8(answer_kind::FRAME).u64(2).usize(1);
        writer.usize(page).u8(PAYLOAD_PIXELS_CHANGED);
        writer.usize(boxes.len());
        for (place, bytes) in boxes {
            for side in place {
                writer.usize(*side);
            }
            writer.bytes(&vec![1; *bytes]);
        }
        writer.point((0.0, 0.0)).bool(false).u64(0);
        decode_answer_reusing(&writer.finish(), &mut held)
    };
    assert!(read(0, &[([1, 1, 1, 1], 4)]).is_ok(), "control");
    for (page, boxes) in [
        (0, &[([1, 1, 2, 1], 8)][..]),
        (0, &[([1, 1, 1, 2], 8)]),
        (0, &[([usize::MAX, 0, 2, 1], 8)]),
        (0, &[([0, 0, 0, 1], 0)]),
        (0, &[([0, 0, 1, 0], 0)]),
        (0, &[([0, 0, 1, 1], 3)]),
        (0, &[([0, 0, 1, 1], 4), ([0, 0, 1, 1], 4)]),
        (1, &[([0, 0, 1, 1], 4)]),
    ] {
        assert!(read(page, boxes).is_err(), "{page} {boxes:?}");
    }
}

/// The worker names nothing to a host that did not take its last answer, and says a page is another
/// once its pixels are, though they sit in the same place with the same extent (ADR 10210).
#[test]
fn a_page_is_named_only_to_a_host_that_took_the_last_answer() {
    let raster = |level: u8| {
        viewer_core::PagePixels::new(Raster {
            width: 2,
            height: 2,
            format: RasterFormat::Rgba8,
            data: vec![level; 16],
        })
    };
    let (one, other) = (raster(9), raster(8));
    let mut sent = Sent::default();
    let mut ask = |pixels: &viewer_core::PagePixels, held: u64| {
        let frames = vec![viewer_core::FrameView {
            page: 0,
            raster: pixels,
            origin: (0.0, 0.0),
        }];
        let held = FrameHeld {
            answer: held,
            ..FrameHeld::default()
        };
        encode_answer_after(&Answer::Frame(frames), &Marks::default(), &mut sent, held)
            .expect("a frame crosses")
            .len()
    };
    let whole = ask(&one, 0);
    let named = ask(&one, 1);
    assert!(named + 16 < whole, "{named} against {whole} bytes");
    // The host took answer 1 and not answer 2.
    assert_eq!(ask(&one, 1), whole);
    assert_eq!(ask(&one, 3), named);
    assert_eq!(ask(&other, 4), whole);
}

/// The pages a host leaves out of the read ahead cross whole, and a list that is cut short, claims
/// more than it holds or is followed by something is refused (ADR 10406).
#[test]
fn the_pages_not_to_be_read_ahead_cross_whole() {
    for pages in [&[][..], &[1], &[7, 0, 70_000]] {
        assert_eq!(
            decode_not_ahead(&encode_not_ahead(pages)).ok().as_deref(),
            Some(pages)
        );
    }
    let crossed = encode_not_ahead(&[1, 2]);
    assert!(matches!(
        decode_not_ahead(&crossed[..12]),
        Err(ProtocolError::Truncated { .. })
    ));
    assert!(matches!(
        decode_not_ahead(&u64::MAX.to_be_bytes()),
        Err(ProtocolError::Overlong { .. })
    ));
    let mut longer = crossed;
    longer.push(0);
    assert!(matches!(
        decode_not_ahead(&longer),
        Err(ProtocolError::Trailing { .. })
    ));
}

/// One answer read twice is two pictures of the same pixels: a window that keeps a picture by its number
/// keeps neither for the other. The bytes are the fuzzer's, a page of no width and no height.
#[test]
fn an_answer_read_twice_is_two_pictures_alike() {
    let mut crossed = vec![14, 0, 255, 255, 255, 16, 0, 0, 2];
    crossed.extend(1_u64.to_be_bytes());
    crossed.extend([0xc2, 0x20]);
    crossed.resize(60, 0);
    let read = || match decode_answer(&crossed).expect("it reads") {
        Reply::Frame(pages) => match pages.into_iter().next().map(|page| page.payload) {
            Some(crate::Payload::Raster(pixels)) => pixels,
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    };
    let (first, second) = (read(), read());
    assert_eq!(first.data, second.data);
    assert_ne!(first.serial(), second.serial());
}
