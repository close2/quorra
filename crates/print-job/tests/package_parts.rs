//! The package's parts where ECMA-388 recommends what a producer writes beside the pages: the
//! empty `PrintTicket` (section 17.1, ADR 4806), the page's `ContentBox` (section 10.3.2, ADR
//! 4807) and where a resource part is named (section 9.1.11, ADR 4811); and a sheet holding
//! pages placed on it, with the paper it asks for in its own ticket (ADRs 4869 and 4870).
#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test fixtures of a known shape, and offsets inside the package this test wrote"
)]

use std::io::Read as _;
use std::sync::Arc;

use pdf_render::paint::{BlendMode, Color, Paint};
use pdf_render::{
    Command, DisplayList, FillRule, Image, ImageSource, Path, PathCommand, Point, Rect,
    SampleAlpha, Size, TargetSpec, Transform,
};
use print_job::ticket::{SheetMedia, Ticket};
use print_job::xps::{self, Limits, PageToWrite, PlacedPage, SheetToWrite, Written};

/// A 200 × 100 point page clipped to `clip`, holding one filled square.
fn page(clip: Rect) -> DisplayList {
    let mut list = DisplayList::new(Size::new(200.0, 100.0));
    list.set_content_clip(clip);
    let mut square = Path::new();
    square.push(PathCommand::MoveTo(Point::new(40.0, 30.0)));
    square.push(PathCommand::LineTo(Point::new(80.0, 30.0)));
    square.push(PathCommand::LineTo(Point::new(80.0, 70.0)));
    square.push(PathCommand::LineTo(Point::new(40.0, 70.0)));
    square.push(PathCommand::Close);
    list.push(Command::Fill {
        path: Arc::new(square),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Solid(Color {
            r: 0.1,
            g: 0.2,
            b: 0.6,
            a: 1.0,
        }),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    list
}

fn whole() -> Rect {
    Rect::from_corners(Point::new(0.0, 0.0), Point::new(200.0, 100.0))
}

fn write(lists: &[&DisplayList]) -> Written {
    let pages: Vec<PageToWrite<'_>> = lists
        .iter()
        .map(|list| PageToWrite {
            list,
            target: TargetSpec::for_page(list, 150.0 / 72.0, 1 << 26)
                .expect("a small page has a target"),
            glyphs: &[],
            tiled_fills: &[],
            images: &[],
            colours: &[],
        })
        .collect();
    let written =
        xps::write(&pages, &Ticket::default(), &xps::Options::default()).expect("the job writes");
    xps::read(&written.package, &Limits::default()).expect("the package reads");
    written
}

/// Every item of the package, in the order written, with its data as text, inflated where the
/// writer deflated it: APPNOTE section 4.3.7's local headers in order.
fn items(written: &Written) -> Vec<(String, String)> {
    let bytes = &written.package;
    let word = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
    let long = |at: usize| {
        u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize
    };
    let mut items = Vec::new();
    let mut at = 0;
    while long(at) == 0x0403_4b50 {
        let (method, compressed, name) = (word(at + 8), long(at + 18), usize::from(word(at + 26)));
        let start = at + 30 + name + usize::from(word(at + 28));
        let body = &bytes[start..start + compressed];
        let text = if method == 8 {
            let mut inflated = Vec::new();
            flate2::read::DeflateDecoder::new(body)
                .read_to_end(&mut inflated)
                .expect("the writer's deflate inflates");
            String::from_utf8_lossy(&inflated).into_owned()
        } else {
            String::from_utf8_lossy(body).into_owned()
        };
        items.push((
            String::from_utf8_lossy(&bytes[at + 30..at + 30 + name]).into_owned(),
            text,
        ));
        at = start + compressed;
    }
    items
}

fn item<'a>(items: &'a [(String, String)], name: &str) -> (usize, &'a str) {
    let found = items.iter().position(|(item, _)| item == name);
    let names: Vec<&String> = items.iter().map(|(item, _)| item).collect();
    assert!(found.is_some(), "{name} in {names:?}");
    let at = found.expect("asserted just above");
    (at, items[at].1.as_str())
}

/// The value of attribute `name` in `text`'s first element that has one.
fn attribute<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let opening = format!(" {name}=\"");
    let from = text.find(&opening)? + opening.len();
    text[from..].split('"').next()
}

const EMPTY: &str = "Documents/1/Metadata/Empty_PT.xml";

/// Section 17.1: "If no `PrintTicket` settings are specified for a `FixedDocumentSequence`,
/// `FixedDocument`, or `FixedPage` part, an empty `PrintTicket` part SHOULD be attached to the
/// part", its relationship before the part or close to it \[S10.4], and section 17.1.1: "one empty
/// `PrintTicket` be shared for all parts that attach an empty `PrintTicket`" \[S10.6].
#[test]
fn the_document_and_each_page_without_settings_relate_one_shared_empty_ticket() {
    let (first, second) = (page(whole()), page(whole()));
    let written = write(&[&first, &second]);
    let items = items(&written);
    let (ticket_at, ticket) = item(&items, EMPTY);
    assert!(
        ticket.contains("<psf:PrintTicket ") && !ticket.contains("<psf:Feature"),
        "a ticket stating no setting: {ticket}"
    );
    assert!(!ticket.contains("ParameterInit"), "{ticket}");
    let relates = |text: &str, target: &str| {
        text.contains(&format!(
            "Type=\"http://schemas.openxps.org/oxps/v1.0/printticket\" Target=\"{target}\""
        ))
    };
    let (relationships_at, relationships) =
        item(&items, "Documents/1/_rels/FixedDocument.fdoc.rels");
    assert!(
        relates(relationships, &format!("/{EMPTY}")),
        "{relationships}"
    );
    let (document_at, _) = item(&items, "Documents/1/FixedDocument.fdoc");
    assert!(
        ticket_at < document_at && relationships_at < document_at,
        "written before the document it is attached to"
    );
    for number in [1, 2] {
        let (_, relationships) = item(
            &items,
            &format!("Documents/1/Pages/_rels/{number}.fpage.rels"),
        );
        assert!(
            relates(relationships, &format!("/{EMPTY}")),
            "{relationships}"
        );
    }
    assert_eq!(
        items
            .iter()
            .filter(|(name, _)| name.ends_with("_PT.xml"))
            .count(),
        2,
        "the job's ticket and the one empty ticket"
    );
    let (_, types) = item(&items, "[Content_Types].xml");
    assert!(
        types.contains(&format!(
            "<Override PartName=\"/{EMPTY}\" \
             ContentType=\"application/vnd.ms-printing.printticket+xml\"/>"
        )),
        "{types}"
    );
}

/// Section 10.3.2: "Specifying this attribute is RECOMMENDED" \[S3.1], within the page \[M3.11] to
/// \[M3.14]. A page its boundary covers states the default, `0,0,Width,Height`, in the page's own
/// numbers; a page whose boundary (§14.11.2.1) is inside it states the boundary, in 1/96 inch from
/// the top left.
#[test]
fn a_page_states_its_content_box_as_its_boundary_within_the_page() {
    let covered = page(whole());
    let inside = page(Rect::from_corners(
        Point::new(10.0, 20.0),
        Point::new(150.0, 90.0),
    ));
    let past = page(Rect::from_corners(
        Point::new(-30.0, -5.0),
        Point::new(120.0, 300.0),
    ));
    let written = write(&[&covered, &inside, &past]);
    let items = items(&written);
    let content_box = |number: usize| -> ([f64; 4], (f64, f64), String) {
        let (_, markup) = item(&items, &format!("Documents/1/Pages/{number}.fpage"));
        let stated = attribute(markup, "ContentBox").expect("a ContentBox");
        let numbers: Vec<f64> = stated
            .split(',')
            .map(|n| n.parse().expect("a number"))
            .collect();
        let size = |name| -> f64 {
            attribute(markup, name)
                .expect("the page's size")
                .parse()
                .expect("a number")
        };
        (
            numbers.try_into().expect("four numbers"),
            (size("Width"), size("Height")),
            stated.to_owned(),
        )
    };
    let (_, _, stated) = content_box(1);
    let (_, markup) = item(&items, "Documents/1/Pages/1.fpage");
    assert_eq!(
        stated,
        format!(
            "0,0,{},{}",
            attribute(markup, "Width").expect("a width"),
            attribute(markup, "Height").expect("a height")
        )
    );
    let unit = 96.0 / 72.0;
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    for (number, want) in [
        (2, [10.0, 10.0, 140.0, 70.0]),
        (3, [0.0, 0.0, 120.0, 100.0]),
    ] {
        let ([x, y, width, height], (page_width, page_height), stated) = content_box(number);
        assert!(
            [x, y, width, height]
                .iter()
                .zip(want)
                .all(|(got, want)| near(*got, want * unit)),
            "page {number}: {stated}"
        );
        assert!((0.0..page_width).contains(&x), "[M3.11] {stated}");
        assert!((0.0..page_height).contains(&y), "[M3.12] {stated}");
        assert!(width <= page_width - x, "[M3.13] {stated}");
        assert!(height <= page_height - y, "[M3.14] {stated}");
    }
}

/// Section 9.1.11: "A resource that is specific to a particular document SHOULD have a part name
/// that begins with the three segments `/Documents/n/Resources/`" \[S2.27]; a job is one document,
/// so every image is its.
#[test]
fn an_image_is_named_under_its_documents_resources() {
    let mut list = page(whole());
    let (width, height) = (8_u32, 6_u32);
    let data: Vec<u8> = (0..width * height)
        .flat_map(|at| [u8::try_from(at * 5).unwrap_or(255), 40, 200, 255])
        .collect();
    list.push(Command::Image {
        image: ImageSource::Decoded(Image {
            width,
            height,
            data: data.into(),
            interpolate: true,
            sample_alpha: SampleAlpha::Opacity,
            layout: pdf_render::SampleLayout::Rgba,
        }),
        transform: Transform::new(60.0, 0.0, 0.0, 45.0, 100.0, 20.0),
        alpha: 1.0,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    let written = write(&[&list]);
    let images: Vec<String> = items(&written)
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| name.contains("Images/"))
        .collect();
    assert!(!images.is_empty(), "the image is a part");
    assert!(
        images
            .iter()
            .all(|name| name.starts_with("Documents/1/Resources/Images/")),
        "{images:?}"
    );
}

fn to_write<'a>(lists: &[&'a DisplayList]) -> Vec<PageToWrite<'a>> {
    lists
        .iter()
        .map(|list| PageToWrite {
            list,
            target: TargetSpec::for_page(list, 150.0 / 72.0, 1 << 26)
                .expect("a small page has a target"),
            glyphs: &[],
            tiled_fills: &[],
            images: &[],
            colours: &[],
        })
        .collect()
}

/// The numbers of a comma-separated attribute.
fn numbers(text: &str) -> Vec<f64> {
    text.split(',')
        .map(|number| number.parse().expect("a number"))
        .collect()
}

fn near(got: &[f64], want: &[f64]) -> bool {
    got.len() == want.len()
        && got
            .iter()
            .zip(want)
            .all(|(got, want)| (got - want).abs() < 1e-3)
}

/// Two 200 by 100 point pages at half size on one 200 by 100 point sheet, side by side and
/// centred in height: each page's lower-left corner is at (0, 25) and (100, 25) points.
///
/// The numbers are ECMA-388's: section 10.3's page units are 1/96 inch, so a point is 4/3 of one
/// and the sheet is 266.667 by 133.333; and each root canvas's `RenderTransform` takes the page's
/// y-up points to the sheet's y-down units — x' = (2/3)·x + left and y' = −(2/3)·y + top, where
/// 2/3 is the half scale times 4/3, left is the corner's 0 or 100 points in units (0 or 133.333),
/// and top is the sheet's height less the corner's 25 points, 75 points or 100 units.
#[test]
fn pages_placed_on_one_sheet_are_one_fixed_page_each_page_its_own_flip_into_its_place() {
    let (left, right) = (page(whole()), page(whole()));
    let sheet = SheetToWrite {
        size: (200.0, 100.0),
        cells: vec![
            PlacedPage {
                page: 0,
                origin: (0.0, 25.0),
                scale: 0.5,
            },
            PlacedPage {
                page: 1,
                origin: (100.0, 25.0),
                scale: 0.5,
            },
        ],
        media: None,
    };
    let written = xps::write_sheets(
        &to_write(&[&left, &right]),
        &[sheet],
        &Ticket::default(),
        &xps::Options::default(),
    )
    .expect("the job writes");
    let items = items(&written);
    assert!(
        !items
            .iter()
            .any(|(name, _)| name == "Documents/1/Pages/2.fpage"),
        "one sheet is one FixedPage"
    );
    let (_, markup) = item(&items, "Documents/1/Pages/1.fpage");
    let width = numbers(attribute(markup, "Width").expect("a width"));
    let height = numbers(attribute(markup, "Height").expect("a height"));
    assert!(
        near(&width, &[266.666_667]) && near(&height, &[133.333_333]),
        "{markup}"
    );
    let roots: Vec<Vec<f64>> = markup
        .match_indices("<Canvas RenderTransform=\"")
        .map(|(at, _)| numbers(attribute(&markup[at..], "RenderTransform").expect("stated")))
        .filter(|matrix| matrix.len() == 6 && matrix[1] == 0.0 && matrix[2] == 0.0)
        .collect();
    assert_eq!(roots.len(), 2, "{markup}");
    let third = 2.0 / 3.0;
    assert!(
        near(&roots[0], &[third, 0.0, 0.0, -third, 0.0, 100.0]),
        "{:?}",
        roots[0]
    );
    assert!(
        near(&roots[1], &[third, 0.0, 0.0, -third, 133.333_333, 100.0]),
        "{:?}",
        roots[1]
    );
    // Section 10.3.2's box: the two pages cover x 0 to 266.667 and y 33.333 to 100 units.
    let content = numbers(attribute(markup, "ContentBox").expect("a content box"));
    assert!(
        near(&content, &[0.0, 33.333_333, 266.666_667, 66.666_667]),
        "{content:?}"
    );
    // Each page reads back in its own space, both on the one sheet.
    let read = xps::read_pages(&written.package, &Limits::default()).expect("the package reads");
    assert_eq!(
        read.iter().map(|page| page.sheet).collect::<Vec<_>>(),
        [0, 0]
    );
}

/// A page on no sheet, or on two, is not written.
#[test]
fn every_page_is_on_exactly_one_sheet() {
    let one = page(whole());
    let pages = to_write(&[&one]);
    let twice = SheetToWrite {
        size: (200.0, 100.0),
        cells: vec![
            PlacedPage {
                page: 0,
                origin: (0.0, 0.0),
                scale: 0.5,
            };
            2
        ],
        media: None,
    };
    let refused = xps::write_sheets(
        &pages,
        &[twice],
        &Ticket::default(),
        &xps::Options::default(),
    );
    assert!(matches!(refused, Err(xps::WriteError::Placement(0))));
}

/// A sheet that takes its paper from its page asks for it in its own `PrintTicket` (ADR 4870): the
/// Print Schema's `PageMediaSize`, the paper's portrait size, with `PageOrientation` turning it
/// (ADR 9670): a page 11 by 8.5 inches is Letter in landscape, and 10 by 5 a custom paper 127 000 by
/// 254 000 microns, at 25 400 to the inch, in landscape.
#[test]
fn a_sheet_by_its_pages_size_asks_for_that_paper_in_its_own_ticket() {
    let wide = DisplayList::new(Size::new(792.0, 612.0));
    let letter = DisplayList::new(Size::new(612.0, 792.0));
    let strip = DisplayList::new(Size::new(720.0, 360.0));
    let mut sheets = vec![
        SheetToWrite::own(0, &wide),
        SheetToWrite::own(1, &letter),
        SheetToWrite::own(2, &strip),
    ];
    for sheet in &mut sheets {
        sheet.media = Some(SheetMedia::of_sheet(sheet.size.0, sheet.size.1));
    }
    let written = xps::write_sheets(
        &to_write(&[&wide, &letter, &strip]),
        &sheets,
        &Ticket::default(),
        &xps::Options::default(),
    )
    .expect("the job writes");
    let items = items(&written);
    let (_, wide_ticket) = item(&items, "Documents/1/Metadata/Page1_PT.xml");
    assert!(
        wide_ticket.contains("psk:NorthAmericaLetter") && wide_ticket.contains("psk:Landscape"),
        "{wide_ticket}"
    );
    let (_, letter_ticket) = item(&items, "Documents/1/Metadata/Page2_PT.xml");
    assert!(
        letter_ticket.contains("psk:NorthAmericaLetter") && letter_ticket.contains("psk:Portrait"),
        "{letter_ticket}"
    );
    let (_, strip_ticket) = item(&items, "Documents/1/Metadata/Page3_PT.xml");
    let width = strip_ticket.find(">127000</psf:Value>");
    assert!(
        strip_ticket.contains("psk:CustomMediaSize")
            && width.is_some()
            && width < strip_ticket.find(">254000</psf:Value>")
            && strip_ticket.contains("psk:Landscape"),
        "{strip_ticket}"
    );
    // The package's own reader takes the turned paper beside everything else it reads.
    assert!(xps::read(&written.package, &Limits::default()).is_ok());
}
