//! Fuzzes the decoders of `viewer-confined`'s transport — the boundary's untrusted side.
//!
//! **Why this target exists.** `pdf-view-worker` interprets hostile documents behind seccomp-BPF
//! and Landlock, and then writes its answers down a pipe to a host that is *not* confined. So the
//! host's decoder is a parser over bytes a subverted worker chose, in exactly the sense a content
//! stream is a parser over bytes a producer chose — and this project's rule is that a parser is
//! fuzzed. The worker's own decoder is here for the mirror-image reason: `pdf-view-worker` is a
//! program, and what is piped into it is whatever a person piped into it.
//!
//! Until the three-hundred-and-eighty-sixth session the transport was guarded by a deterministic
//! truncation-and-byte-flip test standing in for this, which was proportionate to twenty-eight
//! encodings of scalars. That session added the eleven answers a panel is made of — four of them
//! *trees*, one of them a decoded raster, one of them a whole page's structure with parent links
//! that index the answer — and a stand-in stopped being proportionate.
//!
//! Four properties are under test.
//!
//! **Nothing panics**, over any byte sequence, in any of them. A panic here is the confined
//! process reaching into the host: the one thing the boundary exists to prevent.
//!
//! **Nothing allocates from a claim.** The fuzz profile keeps overflow checks on, and a decoder
//! that sized a buffer from a length field rather than from the bytes that arrived would be found
//! by an out-of-memory rather than by an assertion — which is why `Reader::list` reserves a bounded
//! prefix and grows, and why running this target under a memory limit is worth doing.
//!
//! **Decoding is a function of the bytes.** The same message read twice must give the same answer:
//! these readers carry a cursor and, in the structure tree's case, a running index, and a decoder
//! that leaked state between elements is exactly the defect one pass cannot see.
//!
//! **The three checked invariants hold on anything that decodes at all**: a raster and a thumbnail
//! carry exactly `width × height × 4` bytes; a frame crossing as ADR 0607's display list names a
//! target the host can afford to draw into; and every parent link in §14.7's answer points at a
//! node already read. All three are refusals in the decoder rather than assumptions in the host,
//! and a target that did not assert them would not notice if one were deleted.
//!
//! The middle one is the newest and it is the one with no bytes behind it. Every other length on
//! this boundary costs the sender what it costs the reader — a raster's samples are in the message
//! — but a render target is two `u32`s that become however many pixels the **host** asks its
//! allocator for, out of a frame that can be nine bytes long. That is the shape the
//! seven-hundred-and-nineteenth session found unguarded on the raster arm, in a new place.

#![no_main]
#![expect(
    clippy::expect_used,
    reason = "a fuzz target states its properties by failing: `expect` and `panic!` are how a violated one reaches libFuzzer, and each message here names the property rather than the call"
)]

use std::sync::Arc;

use libfuzzer_sys::fuzz_target;
use viewer_confined::{Method, Payload, Reply, wire};
use viewer_core::{DocumentId, Holding, Matching, PictureOf, PlaceInTheFile};

/// The invariants a decoded answer must satisfy, whatever the bytes said.
#[expect(
    clippy::panic,
    reason = "a decoded window without the negotiated capability must fail the fuzz property"
)]
fn check(reply: &Reply) {
    match reply {
        // One `Framed` per page the arrangement shows, since the six-hundred-and-sixth session
        // gave Table 29's layouts to every host: the invariant is each page's own, because a
        // short raster in the second of three is exactly as wrong as one in the first.
        Reply::Frame(frames) => {
            for framed in frames {
                match &framed.payload {
                    Payload::Raster(raster) => {
                        let expected = (raster.width as usize)
                            .saturating_mul(raster.height as usize)
                            .saturating_mul(4);
                        assert_eq!(
                            raster.data.len(),
                            expected,
                            "page {}'s raster crossed with dimensions its samples do not fill",
                            framed.page
                        );
                    }
                    // The target is the host's own allocation and the message says nothing that
                    // bounds it, so the decoder is what bounds it: `MAX_PIXELS` is what a render
                    // request is held to and `MAX_EXTENT` is what an `f32` resolves.
                    Payload::List { target, .. } => {
                        assert!(
                            target.width > 0
                                && target.height > 0
                                && target.width <= pdf_render::MAX_EXTENT
                                && target.height <= pdf_render::MAX_EXTENT,
                            "page {}'s list named a target of {}x{}",
                            framed.page,
                            target.width,
                            target.height
                        );
                        assert!(
                            u64::from(target.width).saturating_mul(u64::from(target.height))
                                <= viewer_core::MAX_PIXELS,
                            "page {}'s list named a target of {} pixels",
                            framed.page,
                            u64::from(target.width).saturating_mul(u64::from(target.height))
                        );
                    }
                    // A window is admitted only past the bound and only for a host that said it
                    // draws such a page, which no decoder here was told (ADR 1986).
                    Payload::Window { .. } => {
                        panic!(
                            "page {}'s window crossed a decoder no host told it draws a page past \
                             the bound",
                            framed.page
                        );
                    }
                }
            }
        }
        Reply::Thumbnail(thumbnail) => {
            let expected = (thumbnail.image.width as usize)
                .saturating_mul(thumbnail.image.height as usize)
                .saturating_mul(4);
            assert_eq!(
                thumbnail.image.data.len(),
                expected,
                "a thumbnail crossed with dimensions its samples do not fill"
            );
        }
        // One `Structured` per page since the six-hundred-and-tenth session, and the parent
        // index is **within its own page's nodes** — §14.7.5.2's identifier is unique inside a
        // content stream and Errata Collection 3 issue #308 says the same one may reappear
        // across pages, so a parent index compared against a flattened list would be comparing
        // two pages' numbering. Checked per page for that reason, not for tidiness.
        Reply::Accessibility(pages) => {
            for structured in pages {
                for (at, node) in structured.nodes.iter().enumerate() {
                    if let Some(parent) = node.parent {
                        assert!(
                            parent < at,
                            "page {}'s node {at} names {parent} as its parent, \
                             which is not behind it",
                            structured.page
                        );
                    }
                }
            }
        }
        _ => {}
    }
}

/// A frame answer that carries page 0 as white pixels, 24 by 40: what a second answer's changed pixels
/// are written over and its names name.
fn a_page_of_pixels() -> Vec<u8> {
    let (width, height) = (24_u32, 40_u32);
    let samples = vec![255; width as usize * height as usize * 4];
    // `answer_kind::FRAME`, one page, page 0, as `PAYLOAD_RASTER`. The first run fails where the format
    // has moved from under this.
    let mut bytes = vec![14];
    bytes.extend(1_u64.to_be_bytes());
    bytes.extend(1_u64.to_be_bytes());
    bytes.extend(0_u64.to_be_bytes());
    bytes.push(0);
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.push(0);
    bytes.extend((samples.len() as u64).to_be_bytes());
    bytes.extend(samples);
    bytes.extend([0; 9]);
    bytes
}

/// One question of each kind whose answer shares a frame with the others': what is asked says how the
/// answer is read.
fn what_a_window_asks() -> [Method; 14] {
    let document = DocumentId(1);
    [
        Method::Standing(document),
        Method::About(document),
        Method::Past(document),
        Method::EarlierStates(document),
        Method::ShownAt(PlaceInTheFile::Page(0)),
        Method::SignatureMarks,
        Method::Refuses(pdf_model::restriction::Operation::Extract, None),
        Method::Under(Holding::At((0.0, 0.0))),
        Method::NoteSays(pdf_syntax::ObjectId::new(1, 0)),
        Method::MatchAs(Matching::default()),
        Method::Words(0),
        Method::Places {
            page: 0,
            needle: Arc::from("a"),
            matching: Matching::default(),
        },
        Method::Comments(0),
        Method::Picture(PictureOf::FirstPage(document)),
    ]
}

/// The questions a viewer answers by a method, and the answers to them.
fn by_method(data: &[u8]) {
    if let Ok(method) = wire::method(data) {
        let again = wire::method(data).expect("bytes that decoded once decode again");
        assert_eq!(
            printed(&method),
            printed(&again),
            "the same question decoded twice gave two different questions"
        );
    }
    for method in what_a_window_asks() {
        if let Ok(answer) = wire::answered(&method, data) {
            let again = wire::answered(&method, data).expect("bytes that decoded once");
            assert_eq!(
                printed(&answer),
                printed(&again),
                "the same answer decoded twice gave two different answers"
            );
        }
    }
}

/// `value` as it prints, without the number each picture is given as it is made: two readings of one answer
/// are two pictures.
fn printed(value: &impl std::fmt::Debug) -> String {
    const NUMBER: &str = "PixelSerial(";
    let whole = format!("{value:?}");
    let mut parts = whole.split(NUMBER);
    let mut printed = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        printed.push_str(NUMBER);
        printed.push_str(part.trim_start_matches(|digit: char| digit.is_ascii_digit()));
    }
    printed
}

fuzz_target!(|data: &[u8]| {
    by_method(data);

    // Over the page before it as well as by itself: what a frame leaves out is read there alone.
    static BEFORE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let before = BEFORE.get_or_init(|| {
        let before = a_page_of_pixels();
        assert!(matches!(wire::answer(&before), Ok(Reply::Frame(pages)) if pages.len() == 1));
        before
    });
    if let Ok(reply) = wire::answer_behind(before, data) {
        check(&reply);
    }

    // Every decoder over the same bytes: a message is a payload without its frame header, and
    // which of them a payload is for is the header's business rather than the payload's.
    let answer = wire::answer(data);
    let events = wire::events(data);
    let command = wire::command(data);
    let query = wire::query(data);
    assert_eq!(
        wire::read_on(data).ok(),
        match data {
            [0] => Some(false),
            [1] => Some(true),
            _ => None,
        },
        "how long a page is read on is one of two bytes and nothing else"
    );

    if let Ok(reply) = &answer {
        check(reply);
        let again = wire::answer(data).expect("bytes that decoded once decode again");
        check(&again);
        // Compared as they print rather than with `==`, and the fuzzer is why: this format
        // carries geometry as `f32` *bits*, deliberately, so a message can state a coordinate
        // that is `NaN` — and `NaN != NaN`, which made a decoder that is perfectly deterministic
        // fail an equality test on this target's first run, inside a minute, on a `PageGeometry`
        // whose page height was all ones. `Debug` is total where `PartialEq` is not, and what is
        // under test is that the bytes decide the answer.
        assert_eq!(
            printed(reply),
            printed(&again),
            "the same answer decoded twice gave two different answers"
        );
    }

    if let Ok(events) = &events {
        let again = wire::events(data).expect("bytes that decoded once decode again");
        assert_eq!(
            printed(events),
            printed(&again),
            "the same events decoded twice gave two different runs"
        );
    }

    if let Ok(command) = &command {
        let again = wire::command(data).expect("bytes that decoded once decode again");
        assert_eq!(
            printed(command),
            printed(&again),
            "the same command decoded twice gave two different commands"
        );
    }

    if let Ok(query) = &query {
        let again = wire::query(data).expect("bytes that decoded once decode again");
        assert_eq!(
            printed(query),
            printed(&again),
            "the same question decoded twice gave two different questions"
        );
    }
});
