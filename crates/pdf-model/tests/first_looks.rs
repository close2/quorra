//! A slow JPEG 2000 picture's first look: which pictures get one, who is handed it, and that nothing
//! else changes (`doc/questions/A2842`, ADR 10664).
//!
//! ISO 32000-2 §7.4.9 NOTE 3: "an application can select and decode only the data making up a
//! lower-resolution version". The owner's answer is the rest: on the screen only, the picture itself in
//! its place afterwards bit for bit as before, and a quick picture not shown twice. The grids expected
//! below are ISO/IEC 15444-1 B.5's: one level coarser halves each side.

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "test code: a malformed fixture should fail loudly"
)]
#![expect(
    clippy::manual_assert_eq,
    reason = "two display lists that differ would print every sample of their pictures"
)]

use pdf_model::content::first_look::{FirstLook, read};
use pdf_model::reference::Supply;
use pdf_model::view::ViewState;
use pdf_model::{FontCache, Interpretation};
use pdf_render::{Command, ImageSource};
use pdf_syntax::Document;

use crate::levelled_pictures::{
    COARSE_SIDE, GREY, RGB, RGBA, SIDE, damaged_past_its_coarser_level, image, page, slow, stream,
};

/// The picture drawn over the page's middle.
const DRAWN: &str = "q 100 0 0 100 50 50 cm /Im Do Q";

/// Every image command of `commands`, groups entered.
fn images(commands: &[Command]) -> Vec<(u32, u32)> {
    commands
        .iter()
        .flat_map(|command| match command {
            Command::Image {
                image: ImageSource::Decoded(image),
                ..
            } => vec![(image.width, image.height)],
            Command::Group { commands, .. } => images(commands),
            _ => Vec::new(),
        })
        .collect()
}

/// What one page's readings came to.
struct Read {
    whole: Interpretation,
    /// The first look, where it was coarse.
    coarse: Option<Interpretation>,
}

/// Page one of `file` read whole, and read for its first look with caches of its own.
fn both(file: Vec<u8>) -> Read {
    if let Err(error) = pdf_sandbox::Sandbox::shared().confinement() {
        panic!("the sandboxed image decoder is not available: {error}");
    }
    let document = Document::open(file).expect("the fixture opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let state = ViewState::of(&document);
    let whole = pdf_model::interpret(&document, &page);
    let first = read(&document, &page, &state, &FontCache::new(), &Supply::NONE);
    let coarse = match first {
        FirstLook::Coarse(coarse) => Some(coarse.until_the_page_is_read()),
        FirstLook::Whole(read) => {
            let first = read.0;
            assert!(
                first.display_list == whole.display_list,
                "a first look with nothing coarse in it is the page itself"
            );
            assert_eq!(first.unsupported, whole.unsupported);
            None
        }
    };
    // And nothing of the first look is left behind for a reading that asks for none.
    let after =
        pdf_model::content::interpret_with_fonts(&document, &page, &state, &FontCache::new());
    assert!(after.display_list == whole.display_list);
    Read { whole, coarse }
}

/// The grids of one reading's pictures, in the order they are drawn.
type Grids = Vec<(u32, u32)>;

/// The grids `read` drew: whole, and for a first look.
fn grids(read: &Read) -> (Grids, Option<Grids>) {
    let of = |one: &Interpretation| images(one.display_list.commands());
    (of(&read.whole), read.coarse.as_ref().map(of))
}

#[test]
fn a_slow_picture_is_first_shown_one_level_coarser() {
    for (space, picture) in [("/DeviceRGB", RGB), ("/DeviceGray", GREY)] {
        let entries = format!("/ColorSpace {space} /BitsPerComponent 8");
        let read = both(page(DRAWN, "", image(&entries, &slow(picture)), vec![]));
        assert_eq!(
            grids(&read),
            (vec![(SIDE, SIDE)], Some(vec![(COARSE_SIDE, COARSE_SIDE)])),
            "{space}"
        );
        assert_eq!(read.whole.unsupported, []);
    }
}

#[test]
fn a_quick_picture_is_shown_once() {
    let read = both(page(
        DRAWN,
        "",
        image("/ColorSpace /DeviceRGB", RGB),
        vec![],
    ));
    assert_eq!(grids(&read), (vec![(SIDE, SIDE)], None));
}

/// A stencil's samples are a shape, a colour key's are compared, an `Indexed` space's are places in a
/// table: a coarser level's mean of them is none of these, so they are read once.
#[test]
fn a_picture_whose_samples_are_not_amounts_is_read_whole() {
    for entries in [
        "/ColorSpace /DeviceGray /Mask [0 10]",
        "/ColorSpace [/Indexed /DeviceGray 1 <00FF>] /BitsPerComponent 8",
        "/ImageMask true",
    ] {
        let read = both(page(DRAWN, "", image(entries, &slow(GREY)), vec![]));
        assert!(read.coarse.is_none(), "{entries}");
    }
}

/// What it is, the page's content and resources, the picture's entries and data, further objects.
type Case<'a> = (&'a str, &'a str, &'a str, &'a str, &'a [u8], Vec<Vec<u8>>);

/// Each of these is coarse first and the page itself afterwards, with every other command of the page
/// the same.
#[test]
fn what_a_picture_is_drawn_through_does_not_change_which_it_is() {
    let mask = image("/ColorSpace /DeviceGray", GREY);
    let form = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200] /Group << /S /Transparency /I true >> \
         /Resources << /XObject << /Im 5 0 R >> >>",
        DRAWN.as_bytes(),
    );
    let pattern = stream(
        "/PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 60 60] /XStep 60 /YStep 60 \
         /Resources << /XObject << /Im 5 0 R >> >>",
        b"q 50 0 0 50 5 5 cm /Im Do Q",
    );
    let separation = "/ColorSpace [/Separation /Spot /DeviceGray \
                      << /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >>]";
    let cases: [Case<'_>; 5] = [
        (
            "a soft mask",
            DRAWN,
            "",
            "/ColorSpace /DeviceRGB /SMask 6 0 R",
            RGB,
            vec![mask],
        ),
        (
            "an opacity channel",
            DRAWN,
            "",
            "/SMaskInData 1",
            RGBA,
            vec![],
        ),
        ("a Separation space", DRAWN, "", separation, GREY, vec![]),
        (
            "a transparency group",
            "/Fm Do",
            "",
            "/ColorSpace /DeviceRGB",
            RGB,
            vec![form],
        ),
        (
            "a pattern",
            "/Pattern cs /P scn 0 0 200 200 re f",
            "/Pattern << /P 6 0 R >>",
            "/ColorSpace /DeviceRGB",
            RGB,
            vec![pattern],
        ),
    ];
    for (what, content, resources, entries, picture, more) in cases {
        let read = both(page(
            content,
            resources,
            image(entries, &slow(picture)),
            more,
        ));
        assert_eq!(read.whole.unsupported, [], "{what}");
        let coarse = read
            .coarse
            .as_ref()
            .unwrap_or_else(|| panic!("{what}: read whole"));
        assert_eq!(coarse.unsupported, [], "{what}");
        assert_eq!(
            coarse.display_list.commands().len(),
            read.whole.display_list.commands().len(),
            "{what}"
        );
        assert!(coarse.display_list != read.whole.display_list, "{what}");
    }
}

/// Drawn twice, the picture is the same coarse one at both places: one decode stands for both.
#[test]
fn a_picture_used_twice_is_coarse_twice() {
    let twice = format!("{DRAWN} q 40 0 0 40 0 0 cm /Im Do Q");
    let read = both(page(
        &twice,
        "",
        image("/ColorSpace /DeviceRGB", &slow(RGB)),
        vec![],
    ));
    assert_eq!(
        grids(&read),
        (
            vec![(SIDE, SIDE); 2],
            Some(vec![(COARSE_SIDE, COARSE_SIDE); 2])
        )
    );
}

/// Where the damage is past the coarser level, the first look is the sound picture's and the page itself
/// stands as damaged as it does without one.
#[test]
fn a_picture_damaged_past_its_coarser_level_ends_as_damaged_as_it_is() {
    let of = |picture: &[u8]| {
        let entries = "/ColorSpace /DeviceGray";
        both(page(DRAWN, "", image(entries, &slow(picture)), vec![]))
    };
    let (sound, damaged) = (of(GREY), of(&damaged_past_its_coarser_level()));
    let first = |read: &Read| {
        let coarse = read.coarse.as_ref().expect("the coarser level decodes");
        coarse.display_list.clone()
    };
    assert!(first(&damaged) == first(&sound));
    assert!(damaged.whole.display_list != sound.whole.display_list);
}

/// A codestream damaged in what every level needs has no first look, and is refused once.
#[test]
fn a_picture_that_does_not_decode_at_all_has_no_first_look() {
    let mut damaged = slow(GREY);
    damaged[0] = 0;
    let read = both(page(
        DRAWN,
        "",
        image("/ColorSpace /DeviceGray", &damaged),
        vec![],
    ));
    assert!(read.coarse.is_none());
    assert_eq!(
        read.whole.unsupported.len(),
        1,
        "{:?}",
        read.whole.unsupported
    );
}

/// A picture without a coarser level is refused one, whatever it costs, and decodes whole.
#[test]
fn a_picture_of_one_level_is_read_whole() {
    let samples: Vec<u64> = (0..256).collect();
    let flat = pdf_jpx_write::codestream(
        SIDE,
        SIDE,
        &[pdf_jpx_write::Plane {
            samples: &samples,
            depth: 8,
        }],
    )
    .expect("the picture is coded");
    let read = both(page(
        DRAWN,
        "",
        image("/ColorSpace /DeviceGray", &slow(&flat)),
        vec![],
    ));
    assert_eq!(grids(&read), (vec![(SIDE, SIDE)], None));
}

/// Once a document holds the picture itself, a first look draws that: a page turned back to, or a logo
/// every page draws, is not made coarse again. And a first look leaves no coarse picture behind it.
#[test]
fn a_picture_already_decoded_is_drawn_whole() {
    let bytes = page(
        DRAWN,
        "",
        image("/ColorSpace /DeviceRGB", &slow(RGB)),
        vec![],
    );
    let document = Document::open(bytes).expect("the fixture opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let state = ViewState::of(&document);
    let fonts = FontCache::new();
    let first = || read(&document, &page, &state, &fonts, &Supply::NONE);
    assert!(matches!(first(), FirstLook::Coarse(_)));
    let whole = pdf_model::content::interpret_with_fonts(&document, &page, &state, &fonts);
    assert_eq!(images(whole.display_list.commands()), [(SIDE, SIDE)]);
    let FirstLook::Whole(again) = first() else {
        panic!("the picture was already decoded");
    };
    assert!(again.0.display_list == whole.display_list);
}
