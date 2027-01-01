//! `optimize --draw-heavy` and `optimize --what` (ADR 11056, ADR 11141).
//!
//! Each file here is one page of two inches with a drawing of many thousand short lines, which
//! takes far more than its dots do. What a drawn page must keep is asked of the file that comes
//! out: its look, drawn by the oracle backend; its letters, by what the page reads back; its
//! structure, by the objects themselves.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::fmt::Write as _;

use pdf_model::Pages;
use pdf_syntax::object::Object;
use pdf_syntax::serialize::{ObjectStreams, Streams};
use pdf_syntax::{Document, Limits};
use pdf_transform::optimize::{OptimizePlan, SmallerPlan};
use pdf_transform::smaller::{Drawn, HeavyPage, MOST_DIFFERENCE, PictureLoss};
use pdf_transform::weigh::{Share, WeighPlan, Weighing};
use pdf_transform::{Budget, Listed, MemorySinks, Origin, Plan, Policy, Source, apply};

/// The dots an inch the pages here are drawn at: coarse, so that a test takes no time.
const DOTS: u16 = 72;

/// `count` lines of three numbers' worth of disorder each, between 20 and 120 units, so that they
/// do not pack: a linear congruential generator, the same on every run.
fn lines(count: u32, seed: u32) -> String {
    let mut state = seed;
    let mut next = || {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        f64::from((state >> 8) % 100_000) / 1000.0 + 20.0
    };
    let mut out = String::new();
    for _ in 0..count {
        let (x, y) = (next(), next());
        let (dx, dy) = (next() / 100.0, next() / 100.0);
        writeln!(out, "{x:.3} {y:.3} m {:.3} {:.3} l S", x + dx, y + dy).expect("a string");
    }
    out
}

/// A one-page file of 144 units a side with this content, these entries in its resources beside a
/// font `/F`, these entries in its page and these objects from number 6 on.
fn file(content: &str, resources: &str, page: &str, objects: &[&str]) -> Vec<u8> {
    let mut bodies = vec![
        "<</Type/Catalog/Pages 2 0 R/StructTreeRoot<</Type/StructTreeRoot>>>>".to_owned(),
        "<</Type/Pages/Count 1/Kids[3 0 R]>>".to_owned(),
        format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 144 144]/Contents 4 0 R{page}\
             /Resources<</Font<</F 5 0 R>>{resources}>>>>"
        ),
        format!(
            "<</Length {}>>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>".to_owned(),
    ];
    bodies.extend(objects.iter().map(|body| (*body).to_owned()));
    let mut out = "%PDF-1.7\n".to_owned();
    let mut offsets = Vec::new();
    for (body, number) in bodies.iter().zip(1..) {
        offsets.push(out.len());
        writeln!(out, "{number} 0 obj\n{body}\nendobj").expect("a string");
    }
    let table = out.len();
    let size = bodies.len().saturating_add(1);
    writeln!(out, "xref\n0 {size}\n0000000000 65535 f ").expect("a string");
    for offset in offsets {
        writeln!(out, "{offset:010} 00000 n ").expect("a string");
    }
    writeln!(
        out,
        "trailer\n<</Size {size}/Root 1 0 R>>\nstartxref\n{table}\n%%EOF"
    )
    .expect("a string");
    out.into_bytes()
}

/// The lossless rewrite with nothing chosen.
fn rewrite() -> OptimizePlan {
    OptimizePlan {
        source: 0,
        names: "out.pdf".parse().expect("a pattern"),
        prune: true,
        object_streams: ObjectStreams::DEFAULT,
        streams: Streams::DEFAULT,
        linearize: false,
        images: None,
    }
}

/// Runs a plan that writes one file, and answers what it says of the heavy pages with the file.
fn run(bytes: &[u8], plan: &Plan) -> (Vec<HeavyPage>, Vec<u8>) {
    let sinks = MemorySinks::new();
    let report = apply(
        plan,
        &[Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the rewrite applies");
    let output = report.outputs.first().expect("one output");
    let Origin::Optimized { heavy, .. } = &output.origin else {
        unreachable!("a rewrite says it is one");
    };
    let heavy = heavy.clone();
    (heavy, sinks.into_outputs().remove(0).1)
}

/// The heavy pages of a file drawn.
fn drawn(bytes: &[u8]) -> (Vec<HeavyPage>, Vec<u8>) {
    run(
        bytes,
        &Plan::Smaller(Box::new(SmallerPlan {
            rewrite: rewrite(),
            draw_heavy: Some(DOTS),
            shorten_paths: false,
            pictures: PictureLoss::Nothing,
        })),
    )
}

/// The one heavy page of a file, and the file with it drawn.
fn one(bytes: &[u8]) -> (HeavyPage, Vec<u8>) {
    let (mut pages, out) = drawn(bytes);
    assert_eq!(pages.len(), 1, "one page, and it is heavy: {pages:?}");
    (pages.remove(0), out)
}

/// A file opened.
fn open(bytes: &[u8]) -> Document {
    Document::open_with_limits(bytes.to_vec(), Limits::default()).expect("a file that opens")
}

/// The first page's content, decoded.
fn content(document: &Document) -> String {
    let page = Pages::new(document).get(0).expect("a page");
    String::from_utf8_lossy(&page.content(document)).into_owned()
}

/// What the first page reads back.
fn words(document: &Document) -> String {
    let page = Pages::new(document).get(0).expect("a page");
    pdf_model::content::interpret(document, &page).text
}

/// The dots of the first page at the resolution the pictures have.
fn look(document: &Document) -> Vec<u8> {
    use pdf_render::Rasterizer as _;

    let page = Pages::new(document).get(0).expect("a page");
    let read = pdf_model::content::interpret(document, &page);
    let target =
        pdf_render::TargetSpec::for_page(&read.display_list, 1.0, 1 << 20).expect("a small target");
    render_cpu::CpuRasterizer::new()
        .rasterize(&read.display_list, target)
        .expect("a small raster")
        .data
}

/// Asserts that two files' first pages look the same, by the bound the verb states.
fn assert_same_look(before: &[u8], after: &[u8]) {
    let (before, after) = (look(&open(before)), look(&open(after)));
    assert_eq!(before.len(), after.len());
    let most = before
        .iter()
        .zip(&after)
        .map(|(before, after)| before.abs_diff(*after))
        .max();
    assert!(
        most <= Some(MOST_DIFFERENCE),
        "a dot moved by {most:?} of 255"
    );
}

/// The run of lines becomes a picture where it stood: the letters before and after it are the
/// producer's own instructions still, the second over it and the first beneath it, and the page
/// looks the same. Objects are painted in the order the content states them (§8.2), so the place
/// is what decides.
#[test]
fn a_heavy_run_is_drawn_in_its_place_and_the_letters_stay() {
    let source = file(
        &format!(
            "BT /F 30 Tf 30 60 Td (under) Tj ET 0.4 w 0 0 1 RG {} BT 1 0 0 rg /F 30 Tf 30 80 Td \
             (over) Tj ET",
            lines(30_000, 7)
        ),
        "",
        "",
        &[],
    );
    let (page, out) = one(&source);
    assert_eq!(page.outcome, Ok(Drawn::Paths { pictures: 1 }));
    assert!(page.after.expect("a weight") * 2 < page.before, "{page:?}");
    assert!(out.len() * 2 < source.len());
    let document = open(&out);
    let content = content(&document);
    let place = |what: &str| content.find(what).expect("it is in the content");
    assert!(place("(under) Tj") < place(" Do Q"));
    assert!(place(" Do Q") < place("(over) Tj"));
    assert!(!content.contains(" l S"), "no line is left: {content}");
    assert_eq!(words(&document), words(&open(&source)));
    assert_same_look(&source, &out);
}

/// §8.5.4's clip around the run stays the producer's and is still around the picture; so do the
/// transparency and the matrix in force, which the picture has already and takes no second time.
/// The clip's edges are between dots, where covering a line at a time and all of them at once are
/// the same.
#[test]
fn a_run_under_a_clip_a_matrix_and_a_transparency_looks_the_same() {
    let source = file(
        &format!(
            "0.8 1 0.8 rg 0 0 144 144 re f q 30 31 60 50 re W n BT /F 9 Tf 40 40 Td (a) Tj ET /T gs 0.7 0.7 -0.7 0.7 70 -10 cm \
             0.5 w {} Q",
            lines(30_000, 11)
        ),
        "/ExtGState<</T<</CA 0.5/ca 0.5>>>>",
        "",
        &[],
    );
    let (page, out) = one(&source);
    assert_eq!(page.outcome, Ok(Drawn::Paths { pictures: 1 }));
    let content = content(&open(&out));
    assert!(content.contains("re W n"), "{content}");
    assert_same_look(&source, &out);
}

/// Letters between many short runs, none of them worth a picture: the page's paths together are
/// one, beneath the letters, where that looks the same.
#[test]
fn paths_between_letters_become_one_picture_beneath_them() {
    let mut content = "0.4 w ".to_owned();
    for part in 0..200 {
        content.push_str(&lines(200, part));
        write!(content, "BT /F 5 Tf 2 {} Td (row) Tj ET ", part % 28 * 5).expect("a string");
    }
    let source = file(&content, "", "", &[]);
    let (page, out) = one(&source);
    assert_eq!(page.outcome, Ok(Drawn::Paths { pictures: 1 }));
    assert_eq!(words(&open(&out)), words(&open(&source)));
    assert_same_look(&source, &out);
}

/// Where letters lie beneath some paths and over others, only the whole page looks the same. Its
/// words lie over it unseen (§9.3.6's mode 3), less the one nobody could see: `secret` is painted
/// over, and is not brought to light.
#[test]
fn a_page_drawn_whole_keeps_its_words_and_not_the_hidden_ones() {
    let mut content =
        "1 0 0 RG 0.4 w BT /F 6 Tf 60 5 Td (secret) Tj ET 1 g 50 0 60 15 re f 0 g ".to_owned();
    for part in 0..200 {
        content.push_str(&lines(200, part));
        write!(
            content,
            "BT /F 9 Tf 30 {} Td (word) Tj ET ",
            25 + part % 9 * 10
        )
        .expect("a string");
    }
    let source = file(&content, "", "", &[]);
    let (page, out) = one(&source);
    assert!(
        matches!(page.outcome, Ok(Drawn::Whole { hidden }) if hidden >= 1),
        "{page:?}"
    );
    let document = open(&out);
    let read = words(&document);
    assert!(read.contains("word"), "{read}");
    assert!(!read.contains("secret"), "{read}");
    assert!(words(&open(&source)).contains("secret"));
    assert_same_look(&source, &out);
}

/// What a picture cannot hold stays: a spot colour (§8.6.6.4), overprint (§8.6.7) and a layer
/// (§8.11). The page is named with the reason, and its instructions are the producer's.
#[test]
fn a_spot_colour_an_overprint_and_a_layer_are_not_drawn() {
    let spot = "/ColorSpace<</S[/Separation/Gold/DeviceRGB<</FunctionType 2/Domain[0 1]/N 1\
                /C0[1 1 1]/C1[.8 .6 0]>>]>>";
    let over = "/ExtGState<</O<</OP true/OPM 1>>>>";
    let layer = "/Properties<</L<</Type/OCG/Name(L)>>>>";
    let run = lines(30_000, 3);
    for (content, resources, why) in [
        (format!("/S CS 1 SCN {run}"), spot, "spot colours"),
        (format!("/O gs 0 0 0 1 K {run}"), over, "overprint"),
        // The layer's edge between any two lines leaves no run of its own that is heavy.
        (run.replace("S\n", "S /OC /L BDC EMC\n"), layer, "layers"),
    ] {
        let source = file(&content, resources, "", &[]);
        let (page, out) = one(&source);
        let said = page.outcome.expect_err("it stays");
        assert!(said.contains(why), "{said}");
        assert_eq!(self::content(&open(&out)), self::content(&open(&source)));
    }
}

/// A heavy run inside a layer is drawn there, between the layer's own marks (§8.11.3.2).
#[test]
fn a_heavy_run_within_a_layer_stays_in_it() {
    let source = file(
        &format!("0.4 w /OC /L BDC {} EMC", lines(30_000, 5)),
        "/Properties<</L<</Type/OCG/Name(L)>>>>",
        "",
        &[],
    );
    let (page, out) = one(&source);
    assert_eq!(page.outcome, Ok(Drawn::Paths { pictures: 1 }));
    let content = content(&open(&out));
    let place = |what: &str| content.find(what).expect("it is in the content");
    assert!(place("/OC /L BDC") < place(" Do Q") && place(" Do Q") < place("EMC"));
    assert_same_look(&source, &out);
}

/// Not painting, and so not touched: the page's links, and the marked-content sequence a tag names
/// (§14.7.5.1), which the picture stands in.
#[test]
fn links_and_tags_stay() {
    let source = file(
        &format!("0.4 w /Figure <</MCID 0>> BDC {} EMC", lines(30_000, 9)),
        "",
        "/Annots[<</Type/Annot/Subtype/Link/Rect[1 1 9 9]/Border[0 0 0]/A<</S/URI/URI(x:y)>>>>]\
         /StructParents 0",
        &[],
    );
    let (page, out) = one(&source);
    assert!(page.outcome.is_ok(), "{page:?}");
    let document = open(&out);
    let kept = Pages::new(&document).get(0).expect("a page").dict;
    let annotations = document.get_key(&kept, "Annots");
    assert_eq!(annotations.as_array().map(<[Object]>::len), Some(1));
    assert_eq!(document.integer_key(&kept, "StructParents"), Some(0));
    let content = content(&document);
    let place = |what: &str| content.find(what).expect("it is in the content");
    assert!(place("/MCID 0") < place(" Do Q") && place(" Do Q") < place("EMC"));
    assert!(!content.contains("/Artifact"), "the picture is the figure");
}

/// A form that holds nothing but the drawing goes with it, out of the file as well as off the page
/// (§8.10).
#[test]
fn a_form_of_paths_is_drawn_and_leaves_the_file() {
    let run = lines(30_000, 13);
    let form = format!(
        "<</Type/XObject/Subtype/Form/BBox[0 0 144 144]/Matrix[.5 0 0 .5 3 4]/Resources<<>>\
         /Length {}>>\nstream\n{run}\nendstream",
        run.len()
    );
    let source = file(
        "q 1 0 0 1 9 9 cm /Fm Do Q",
        "/XObject<</Fm 6 0 R>>",
        "",
        &[&form],
    );
    let (page, out) = one(&source);
    assert_eq!(page.outcome, Ok(Drawn::Paths { pictures: 1 }));
    assert!(out.len() * 2 < source.len(), "{} bytes", out.len());
    assert_same_look(&source, &out);
}

/// Nothing is drawn unless it is asked for, and a page that is not heavy is not named.
#[test]
fn nothing_is_drawn_unasked_and_a_light_page_never() {
    let heavy = file(&lines(30_000, 21), "", "", &[]);
    let (pages, out) = run(&heavy, &Plan::Optimize(rewrite()));
    assert_eq!(pages, []);
    assert_eq!(content(&open(&out)), content(&open(&heavy)));
    let light = file(&lines(1000, 21), "", "", &[]);
    let (pages, out) = drawn(&light);
    assert_eq!(pages, []);
    assert_eq!(content(&open(&out)), content(&open(&light)));
}

/// A page this reader reports something missing on is not drawn: the picture would be without it.
#[test]
fn a_page_not_drawn_whole_stays() {
    let image = "<</Type/XObject/Subtype/Image/Width 9/Height 9/BitsPerComponent 8\
                 /ColorSpace/DeviceRGB/Filter/NoSuchDecode/Length 3>>\nstream\nabc\nendstream";
    let source = file(
        &format!("q 9 0 0 9 0 0 cm /Im Do Q {}", lines(30_000, 17)),
        "/XObject<</Im 6 0 R>>",
        "",
        &[image],
    );
    let (page, _) = one(&source);
    let said = page.outcome.expect_err("it stays");
    assert!(said.contains("does not draw all of it"), "{said}");
}

/// What a weighing says of a file.
fn weighed(bytes: &[u8]) -> Weighing {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Weigh(WeighPlan {
            source: 0,
            dots: DOTS,
            pictures: None,
            shares_only: false,
        }),
        &[Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the file is weighed");
    assert!(sinks.into_outputs().is_empty(), "nothing is written");
    let Some(Listed::Weighing(weighing)) = report.listed.first() else {
        unreachable!("a weighing is listed");
    };
    weighing.clone()
}

/// The shares and the rest are the file, each stream is in the share its use puts it in, and the
/// largest are named with their page.
#[test]
fn the_shares_are_the_whole_file() {
    let run = lines(30_000, 2);
    let stream = |entries: &str, length: usize| {
        format!(
            "<<{entries}/Length {length}>>\nstream\n{}\nendstream",
            "x".repeat(length)
        )
    };
    let objects = [
        stream(
            "/Subtype/Image/Width 30/Height 20/BitsPerComponent 8/ColorSpace/DeviceGray",
            600,
        ),
        stream("", 5000),
        stream("/Type/EmbeddedFile", 700),
        "<</Type/FontDescriptor/FontName/ABCDEF+Some/FontFile2 7 0 R>>".to_owned(),
        "<</Type/Filespec/F(old.txt)/UF(new.txt)/EF<</F 8 0 R>>>>".to_owned(),
    ];
    let source = file(
        &run,
        "/XObject<</Im 6 0 R>>",
        "/D 9 0 R/FS 10 0 R",
        &objects.each_ref().map(String::as_str),
    );
    let weighing = weighed(&source);
    assert_eq!(weighing.total, source.len());
    let of = |share: Share| {
        weighing
            .parts
            .iter()
            .find(|part| part.share == share)
            .expect("every share is said")
    };
    for (share, bytes, what) in [
        (Share::Pictures, 600, "30 x 20 dots"),
        (Share::Fonts, 5000, "ABCDEF+Some"),
        (Share::Attached, 700, "new.txt"),
        (Share::Painting, run.len(), "the page's own instructions"),
    ] {
        let part = of(share);
        assert_eq!((part.bytes, part.count), (bytes, 1), "{share:?}");
        let largest = part.largest.first().expect("one of them");
        assert_eq!((largest.page, largest.what.as_str()), (Some(1), what));
    }
    let streams: usize = weighing.parts.iter().map(|part| part.bytes).sum();
    assert_eq!(streams + weighing.rest, source.len());
    assert_eq!(weighing.heavy.len(), 1);
    assert!(
        weighing
            .lines()
            .iter()
            .any(|line| line.contains("page 1 ("))
    );
}
