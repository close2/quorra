//! `optimize --paths shorten` (ADR 11056 point 7, ADR 11561 to 11563).
//!
//! What a number of a path may lose is a sum over matrices, and is tested beside the code that does
//! it. Here are whole files: which matrices count for a path, which streams are touched at all, and
//! what is said. The bound is always worked out in the test from the numbers of both files.

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::fmt::Write as _;

use pdf_model::Pages;
use pdf_syntax::object::ObjectId;
use pdf_syntax::serialize::{ObjectStreams, Streams};
use pdf_syntax::{Document, Limits};
use pdf_transform::optimize::{OptimizePlan, SmallerPlan};
use pdf_transform::smaller::PictureLoss;
use pdf_transform::smaller::at_most::Tried;
use pdf_transform::smaller::shorten::{MOST_MOVE, Shortened};
use pdf_transform::weigh::WeighPlan;
use pdf_transform::{
    Budget, Listed, MemorySinks, Origin, Plan, Policy, Refusal, Report, Source, apply,
};

/// `count` lines of disorder between 20 and 120, each number with six places.
fn lines(count: u32, seed: u32) -> String {
    let mut state = seed;
    let mut next = || {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        f64::from((state >> 4) % 100_000_000) / 1_000_000.0 + 20.0
    };
    let mut out = String::new();
    for _ in 0..count {
        writeln!(
            out,
            "{:.6} {:.6} m {:.6} {:.6} l S",
            next(),
            next(),
            next(),
            next()
        )
        .expect("a string");
    }
    out
}

/// A stream with these entries.
fn stream(entries: &str, content: &str) -> String {
    format!(
        "<<{entries}/Length {}>>\nstream\n{content}\nendstream",
        content.len()
    )
}

/// A page of 144 units a side with these entries, over object 2.
fn page(entries: &str) -> String {
    format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 144 144]{entries}>>")
}

/// A file whose first `pages` objects from number 3 on are its pages, and `objects` all from there.
fn file(pages: usize, objects: &[String]) -> Vec<u8> {
    let kids: String = (0..pages).fold(String::new(), |mut kids, at| {
        write!(kids, "{} 0 R ", at.saturating_add(3)).expect("a string");
        kids
    });
    let mut bodies = vec![
        "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
        format!("<</Type/Pages/Count {pages}/Kids[{kids}]>>"),
    ];
    bodies.extend_from_slice(objects);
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

/// A file of one page with this content and these entries.
fn one(content: &str, entries: &str) -> Vec<u8> {
    file(
        1,
        &[
            page(&format!("/Contents 4 0 R{entries}")),
            stream("", content),
        ],
    )
}

/// The rewrite with the paths shortened, and nothing else lost.
fn plan(shorten_paths: bool, draw_heavy: Option<u16>, pictures: PictureLoss) -> Plan {
    Plan::Smaller(Box::new(SmallerPlan {
        rewrite: OptimizePlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            prune: true,
            object_streams: ObjectStreams::DEFAULT,
            streams: Streams::DEFAULT,
            linearize: false,
            images: None,
        },
        draw_heavy,
        shorten_paths,
        pictures,
    }))
}

/// Runs a plan that writes one file.
fn run(bytes: &[u8], plan: &Plan) -> Result<(Report, Vec<u8>), Refusal> {
    let sinks = MemorySinks::new();
    let report = apply(
        plan,
        &[Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )?;
    Ok((report, sinks.into_outputs().remove(0).1))
}

/// A file with its paths shortened, and what is said of it.
fn shortened(bytes: &[u8]) -> (Shortened, Document) {
    let (report, out) = run(bytes, &plan(true, None, PictureLoss::Nothing)).expect("applies");
    let Origin::Optimized { paths, .. } = &report.outputs[0].origin else {
        unreachable!("a rewrite says it is one");
    };
    let paths = paths.as_deref().expect("it was asked for").clone();
    (paths, open(&out))
}

/// A file opened.
fn open(bytes: &[u8]) -> Document {
    Document::open_with_limits(bytes.to_vec(), Limits::default()).expect("a file that opens")
}

/// The content of a page, counted from 0.
fn content(document: &Document, page: usize) -> String {
    let page = Pages::new(document).get(page).expect("a page");
    String::from_utf8_lossy(&page.content(document)).into_owned()
}

/// The content of the form `name` of a page.
fn form(document: &Document, page: usize, name: &str) -> String {
    let page = Pages::new(document).get(page).expect("a page");
    let forms = document.get_key(&page.resources, "XObject");
    let form = document.get_key(forms.as_dict().expect("forms"), name);
    let data = document
        .decoded_stream_data(form.as_stream().expect("a form"))
        .expect("it decodes");
    String::from_utf8_lossy(&data).into_owned()
}

/// How far the furthest point of the lines of `was` is from its place in `is`, in the units of the
/// content.
fn furthest(was: &str, is: &str) -> f64 {
    let points = |content: &str| -> Vec<f64> {
        content
            .split_whitespace()
            .filter_map(|word| word.parse().ok())
            .collect()
    };
    let (was, is) = (points(was), points(is));
    assert_eq!(was.len(), is.len());
    was.as_chunks::<2>()
        .0
        .iter()
        .zip(is.as_chunks::<2>().0)
        .map(|(was, is)| (was[0] - is[0]).hypot(was[1] - is[1]))
        .fold(0.0, f64::max)
}

/// Asserts that the lines moved, that at an enlargement of `scale` none did by more than the bound,
/// and that the bound was used.
fn assert_within(was: &str, is: &str, scale: f64) {
    let moved = furthest(was, is) * scale;
    assert!(moved <= MOST_MOVE, "{moved} at {scale}");
    assert!(moved > MOST_MOVE * 0.7, "{moved} at {scale}");
}

/// The numbers of the paths have fewer digits and nothing else changed a letter: not the width, the
/// dash, the colours, the matrix, the clip or the text (ADR 11562). Without the word for it, nothing
/// changes at all.
#[test]
fn only_the_numbers_of_paths_change_and_only_when_asked() {
    let run_of = lines(300, 1);
    let around = "0.123456 w [1.234567 2.345678] 0.111111 d 0.123456 0.2 0.3 rg 1.000001 0 0 1 0 0 cm\n\
                  1.234567 1.234567 140.123456 140.123456 re W n\n\
                  BT /F 9.876543 Tf 12.345678 12.345678 Td (a 1.234567) Tj ET\n";
    let source = one(
        &format!("{around}{run_of}"),
        "/Resources<</Font<</F<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>>>>>",
    );
    let (said, out) = shortened(&source);
    let now = content(&out, 0);
    let paths = now
        .strip_prefix(around)
        .expect("what is around the paths stays");
    assert_within(&run_of, paths, 1.000_001);
    assert_eq!((said.numbers, said.of, said.streams), (1200, 1200, 1));
    assert!(said.after < said.before, "{said:?}");
    assert_eq!(said.kept, []);
    assert!(
        said.lines()[0].starts_with("1200 of 1200 numbers of lines and areas have fewer digits"),
        "{:?}",
        said.lines()
    );

    let (report, out) = run(&source, &plan(false, None, PictureLoss::Nothing)).expect("applies");
    assert_eq!(content(&open(&out), 0), content(&open(&source), 0));
    let Origin::Optimized { paths, .. } = &report.outputs[0].origin else {
        unreachable!("a rewrite says it is one");
    };
    assert_eq!(*paths, None);
}

/// §8.3.4: every `cm` before a path counts, and §7.7.3.3's `/UserUnit` with them; `Q` takes a matrix
/// back.
#[test]
fn the_matrices_before_a_path_and_the_unit_of_the_page_count() {
    let (small, large) = (lines(300, 2), lines(300, 3));
    let source = one(
        &format!("q 0.1 0 0 0.1 0 0 cm 4 0 0 4 0 0 cm 5 0 0 5 0 0 cm\n{large}Q\n{small}"),
        "/UserUnit 10",
    );
    let (_, out) = shortened(&source);
    let now = content(&out, 0);
    let (first, second) = now.split_once("Q\n").expect("both parts");
    let first = first.split_once("cm\n").expect("the matrices").1;
    assert_within(&large, first, 20.0);
    assert_within(&small, second, 10.0);
}

/// §8.10.1: a form stands where its `/Matrix` and the matrix at its `Do` put it, and one placed
/// twice counts at its largest, also when the larger is on another page or within another form.
#[test]
fn a_form_counts_where_it_stands_largest() {
    let (inner, outer) = (lines(300, 4), lines(300, 5));
    let source = file(
        2,
        &[
            page("/Contents 5 0 R/Resources<</XObject<</In 7 0 R>>>>"),
            page("/Contents 6 0 R/Resources<</XObject<</In 7 0 R/Out 8 0 R>>>>"),
            stream("", "q 0.5 0 0 0.5 0 0 cm /In Do Q /In Do"),
            stream("", "3 0 0 3 0 0 cm /Out Do"),
            stream(
                "/Type/XObject/Subtype/Form/BBox[0 0 144 144]/Matrix[2 0 0 2 0 0]",
                &inner,
            ),
            stream(
                "/Type/XObject/Subtype/Form/BBox[0 0 144 144]/Resources<</XObject<</In 7 0 R>>>>",
                &format!("{outer}0 7 -7 0 0 0 cm /In Do"),
            ),
        ],
    );
    let (said, out) = shortened(&source);
    assert_eq!(said.streams, 2);
    assert_within(&inner, &form(&out, 0, "In"), 42.0);
    let outer_now = form(&out, 1, "Out");
    let outer_now = outer_now
        .strip_suffix("0 7 -7 0 0 0 cm /In Do")
        .expect("the matrix stays");
    assert_within(&outer, outer_now, 3.0);
}

/// Table 31: a content may be cut between any two tokens. A path that goes over the cut stays letter
/// for letter; the others of both parts are shortened, and the parts stay two.
#[test]
fn a_path_cut_by_the_end_of_a_part_stays_and_the_parts_stay_apart() {
    let (first, second) = (lines(200, 6), lines(200, 7));
    let source = file(
        1,
        &[
            page("/Contents[4 0 R 5 0 R]"),
            stream("", &format!("{first}50.123456 50.234567 m 60.345678")),
            stream("", &format!("60.456789 l S\n{second}")),
        ],
    );
    let (said, out) = shortened(&source);
    assert_eq!((said.numbers, said.streams), (1600, 2));
    let now = content(&out, 0);
    let (one, rest) = now
        .split_once("50.123456 50.234567 m 60.345678")
        .expect("the path stays");
    assert_within(&first, one, 1.0);
    let rest = rest.trim_start();
    let other = rest.strip_prefix("60.456789 l S").expect("all of it");
    assert_within(&second, other, 1.0);
    let page = Pages::new(&out).get(0).expect("a page");
    let parts = out.get_key(&page.dict, "Contents");
    assert_eq!(parts.as_array().map(<[_]>::len), Some(2));
}

/// Two pages with one content, one of them ten times as large: it counts there. And a content that
/// begins under a matrix on one of the pages counts with that.
#[test]
fn a_content_of_two_pages_counts_on_the_larger() {
    let run_of = lines(300, 8);
    let source = file(
        2,
        &[
            page("/Contents 5 0 R"),
            page("/Contents[6 0 R 5 0 R]/UserUnit 2"),
            stream("", &run_of),
            stream("", "5 0 0 5 0 0 cm"),
        ],
    );
    let (said, out) = shortened(&source);
    assert_eq!((said.streams, said.of), (1, 1200));
    assert_within(&run_of, &content(&out, 0), 10.0);
}

/// Where something else than a page's content draws a form, nobody asked how large it stands there,
/// so it stays: an annotation's appearance (§12.5.5), a pattern's cell (§8.7.3), a soft mask's group
/// (§11.6.5.1). So does a form that places itself, and all of them where a cell without resources of
/// its own takes them from the page (§7.8.3).
#[test]
fn a_form_whose_size_is_not_known_everywhere_stays() {
    let run_of = lines(300, 9);
    let head = "/Type/XObject/Subtype/Form/BBox[0 0 144 144]";
    let cell = "/PatternType 1/PaintType 1/TilingType 1/BBox[0 0 9 9]/XStep 9/YStep 9";
    let in_a_cell = "/Resources<</XObject<</F 5 0 R>>/Pattern<</P 6 0 R>>>>";
    for (entries, own, other) in [
        (
            "/Resources<</XObject<</F 5 0 R>>>>/Annots[<</Type/Annot/Subtype/Stamp\
             /Rect[0 0 9 9]/AP<</N 5 0 R>>>>]",
            "",
            stream("", ""),
        ),
        (
            in_a_cell,
            "",
            stream(
                &format!("{cell}/Resources<</XObject<</X 5 0 R>>>>"),
                "/X Do",
            ),
        ),
        (in_a_cell, "", stream(cell, "/F Do")),
        (
            "/Resources<</XObject<</F 5 0 R>>/ExtGState<</G<</SMask<</S/Alpha/G 5 0 R>>>>>>>>",
            "",
            stream("", ""),
        ),
        (
            "/Resources<</XObject<</F 5 0 R>>>>",
            "/Resources<</XObject<</F 5 0 R>>>>",
            stream("", ""),
        ),
    ] {
        let source = file(
            1,
            &[
                page(&format!("/Contents 4 0 R{entries}")),
                stream("", "/F Do"),
                stream(&format!("{head}{own}"), &format!("{run_of}/F Do")),
                other,
            ],
        );
        let (said, out) = shortened(&source);
        assert_eq!((said.numbers, said.streams), (0, 0), "{entries} {own}");
        assert!(form(&out, 0, "F").starts_with(&run_of), "{entries} {own}");
        assert_eq!(
            said.lines(),
            ["no number of a line or an area is written shorter"]
        );
    }
}

/// Beside a matrix that is none (§8.3.4 has six numbers) nobody knows how large anything stands.
/// Whether it has too few numbers or too many, no path after it is touched.
#[test]
fn nothing_after_a_matrix_that_cannot_be_read_is_shortened() {
    let run_of = lines(300, 11);
    for matrix in ["9 0 0 9 0 cm\n", "1 9 0 0 9 0 0 cm\n"] {
        let (_, out) = shortened(&one(&format!("{matrix}{run_of}"), ""));
        let now = content(&out, 0);
        assert_eq!(now.trim_end(), format!("{matrix}{run_of}").trim_end());
    }
}

/// A butt cap is square to the last piece of its line, however short (§8.4.3.3), so where that piece
/// is a thousandth of a point the end of a broad line turns though no point moves further than it
/// may. The page then keeps its numbers and is named; so does what it shares with another page, and
/// what that page has alone is shortened still.
#[test]
fn a_page_that_would_look_different_keeps_its_numbers_and_is_named() {
    let (own, shared) = (lines(300, 12), lines(300, 13));
    let turned = "40 w 20 72 m 72 72 l 72.0012 72.0031 l S 1 w\n";
    let source = file(
        2,
        &[
            page("/Contents 5 0 R/Resources<</XObject<</F 7 0 R>>>>"),
            page("/Contents 6 0 R/Resources<</XObject<</F 7 0 R>>>>"),
            stream("", &format!("{own}/F Do")),
            stream("", &format!("/F Do {turned}{own}")),
            stream(
                "/Type/XObject/Subtype/Form/BBox[0 0 144 144]/Resources<<>>",
                &shared,
            ),
        ],
    );
    let (said, out) = shortened(&source);
    assert_eq!(said.streams, 1);
    assert_eq!(said.kept.len(), 1);
    assert_eq!(said.kept[0].page, 2);
    assert!(said.kept[0].why.contains("dots differ"), "{said:?}");
    assert!(said.lines()[1].starts_with("page 2 keeps its own numbers: "));
    let first = content(&out, 0);
    assert_within(
        &own,
        first.trim_end().strip_suffix("/F Do").expect("it"),
        1.0,
    );
    assert_eq!(form(&out, 0, "F").trim_end(), shared.trim_end());
    assert!(content(&out, 1).contains(turned));
    assert!(content(&out, 1).trim_end().ends_with(own.trim_end()));
}

/// What cannot be compared is not changed: a page this reader does not draw whole, and one whose
/// content it cannot read.
#[test]
fn a_page_that_cannot_be_compared_keeps_its_numbers() {
    let run_of = lines(300, 14);
    let picture = stream(
        "/Type/XObject/Subtype/Image/Width 9/Height 9/BitsPerComponent 8/ColorSpace/DeviceRGB\
         /Filter/NoSuchDecode",
        "abc",
    );
    let source = file(
        1,
        &[
            page("/Contents 4 0 R/Resources<</XObject<</I 5 0 R>>>>"),
            stream("", &format!("/I Do {run_of}")),
            picture,
        ],
    );
    let (said, out) = shortened(&source);
    assert_eq!(said.numbers, 0);
    assert!(said.kept[0].why.contains("does not draw all of it"));
    assert!(content(&out, 0).contains(&run_of));

    let source = file(
        1,
        &[
            page("/Contents[4 0 R 5 0 R]"),
            stream("", &run_of),
            stream("/Filter/NoSuchDecode", "abc"),
        ],
    );
    let (said, out) = shortened(&source);
    assert_eq!(said.numbers, 0);
    assert!(said.kept[0].why.contains("cannot be read"));
    let first = out.get(ObjectId::new(1, 0));
    assert!(first.as_dict().is_some());
    assert!(content(&out, 0).contains(run_of.trim_end()));
}

/// Shorter numbers are the least loss there is, so `--at-most` tries them after none and before any
/// of the pictures, and says so; a file they do nothing for goes without that step.
#[test]
fn a_file_is_made_to_fit_by_digits_before_dots() {
    let source = one(&lines(2000, 15), "");
    let size = |shorten| {
        let (report, _) =
            run(&source, &plan(shorten, None, PictureLoss::Nothing)).expect("applies");
        report.outputs[0].bytes
    };
    let (whole, shorter) = (size(false), size(true));
    assert!(shorter < whole);
    let (report, out) =
        run(&source, &plan(false, None, PictureLoss::ToFit(shorter))).expect("it fits");
    assert_eq!(u64::try_from(out.len()).ok(), Some(shorter));
    let Origin::Optimized { tried, .. } = &report.outputs[0].origin else {
        unreachable!("a rewrite says it is one");
    };
    let sentences: Vec<String> = tried.iter().map(Tried::sentence).collect();
    assert!(sentences[0].starts_with("nothing lost: "));
    assert!(sentences[1].starts_with("--paths shorten: "));
    assert_eq!(sentences.len(), 2);

    let refusal = run(&source, &plan(false, None, PictureLoss::ToFit(shorter - 1)))
        .expect_err("nothing is as small");
    assert!(
        refusal
            .to_string()
            .contains("nearest is with --paths shorten"),
        "{refusal}"
    );
    let round = one("10 10 m 20 20 l S", "");
    let refusal =
        run(&round, &plan(false, None, PictureLoss::ToFit(1))).expect_err("nothing is as small");
    let Refusal::NoneFits { tried, .. } = refusal else {
        unreachable!("that is why");
    };
    assert_eq!(tried.len(), 1);
}

/// ADR 11056 point 4: a page is heavy by what its paths take after its numbers are shorter.
#[test]
fn a_page_no_longer_heavy_with_shorter_numbers_is_not_drawn() {
    let source = one(&format!("0.2 w {}", lines(12_000, 16)), "");
    for (shorten, heavy_pages) in [(false, 1), (true, 0)] {
        let (report, _) =
            run(&source, &plan(shorten, Some(72), PictureLoss::Nothing)).expect("applies");
        let Origin::Optimized { heavy, .. } = &report.outputs[0].origin else {
            unreachable!("a rewrite says it is one");
        };
        assert_eq!(heavy.len(), heavy_pages, "{heavy:?}");
    }
}

/// `--what` says what shortening would give, the same as it then gives, and writes nothing.
#[test]
fn a_weighing_says_what_shortening_would_give() {
    let source = one(&lines(300, 17), "");
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Weigh(WeighPlan {
            source: 0,
            dots: 72,
            pictures: None,
            shares_only: false,
        }),
        &[Source::new(source.clone())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the file is weighed");
    assert_eq!(sinks.into_outputs().len(), 0);
    let Some(Listed::Weighing(weighing)) = report.listed.first() else {
        unreachable!("a weighing is listed");
    };
    assert_eq!(weighing.paths, Some(shortened(&source).0));
    let lines = weighing.lines();
    assert!(
        lines.iter().any(|line| line.contains("--paths shorten")),
        "{lines:?}"
    );
}

/// §7.3.3 and RFC 0002 section 9: a second run finds nothing more to take.
#[test]
fn a_shortened_file_is_not_shortened_further() {
    let source = one(&lines(300, 18), "");
    let (_, once) = run(&source, &plan(true, None, PictureLoss::Nothing)).expect("applies");
    let (_, twice) = run(&once, &plan(true, None, PictureLoss::Nothing)).expect("applies");
    assert_eq!(content(&open(&once), 0), content(&open(&twice), 0));
}
