//! *Notes and fields become part of the page* (ISO 32000-2 §12.5.5, ADR 11524): the page's content draws
//! what they show, they are gone, and every page looks as it did, on the screen and on paper.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a test states what it needs"
)]

mod support;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Mutex;

use pdf_model::content::{Interpretation, interpret_with};
use pdf_model::optional_content::Purpose;
use pdf_model::view::ViewState;
use pdf_model::{Pages, page_annots};
use pdf_render::{Raster, Rasterizer, TargetSpec};
use pdf_syntax::{Document, Object};
use pdf_transform::clean::joined::Why;
use pdf_transform::clean::{CleanPlan, Cleaned, Without};
use pdf_transform::{Budget, MemorySinks, Origin, Plan, Policy, Refusal, Source, apply};

fn stream(dict: &str, data: &str) -> String {
    format!(
        "<< {dict} /Length {} >>\nstream\n{data}\nendstream",
        data.len()
    )
}

/// `objects`, numbered from one, in a §7.5.4 cross-referenced file.
fn file(objects: &[String]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = writeln!(out, "{} 0 obj\n{object}\nendobj", index.saturating_add(1));
    }
    let at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}\n0000000000 65535 f ");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
    );
    out.into_bytes()
}

fn form(more: &str, data: &str) -> String {
    stream(
        &format!("/Type /XObject /Subtype /Form /BBox [0 0 100 20] {more}"),
        data,
    )
}

/// A document of four pages:
///
/// - the first, turned by a quarter, whose content leaves a state open: a marking that multiplies with its
///   window and a hidden answer, a note that keeps upright, one on a layer, and a field of a tagged form;
/// - the second with one of each kind that stays;
/// - the third, whose content takes away a state it never put, with a stamp;
/// - the fourth with a stamp written in the page's own list, whose form says neither its kind nor its box.
fn annotated() -> Vec<u8> {
    let note = |rest: &str| format!("<< /Type /Annot {rest} >>");
    let page = |rest: &str| format!("<< /Type /Page /Parent 2 0 R {rest} >>");
    file(&[
        // 1
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 20 0 R /MarkInfo << /Marked true >> /StructTreeRoot 24 0 R \
         /OCProperties << /OCGs [23 0 R] /D << /Order [23 0 R] >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R] /Count 4 /MediaBox [0 0 300 200] \
         /Resources << /Font << /F 7 0 R >> /XObject << /Note 11 0 R >> >> >>"
            .to_owned(),
        page("/Contents 8 0 R /Rotate 90 /Annots [12 0 R 13 0 R 14 0 R 15 0 R 16 0 R 17 0 R]"),
        page("/Contents 9 0 R /Annots [26 0 R 27 0 R 28 0 R 29 0 R 30 0 R 31 0 R]"),
        page("/Contents 10 0 R /Annots [32 0 R]"),
        page(
            "/Annots [<< /Type /Annot /Subtype /Stamp /F 4 /Rect [10 10 110 30] /AP << /N 33 0 R >> >>]",
        ),
        // 7
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        stream(
            "",
            "q 0.5 0 0 0.5 0 0 cm 0 1 1 rg 20 20 300 300 re f BT /F 24 Tf 40 340 Td (Page) Tj ET",
        ),
        stream("", "0.9 g 0 0 300 200 re f"),
        stream("", "q Q Q 0.9 g 0 0 300 200 re f"),
        form("", "1 1 0 rg 0 0 100 20 re f"),
        // 12: the marking, its window and an answer nobody is shown
        note(
            "/Subtype /Highlight /F 4 /BM /Multiply /Rect [10 100 110 120] /QuadPoints [10 120 110 120 10 100 \
             110 100] /Popup 13 0 R /Contents (Opened words) /AP << /N 11 0 R >>",
        ),
        note("/Subtype /Popup /Rect [120 100 220 160] /Parent 12 0 R"),
        note("/Subtype /Text /F 30 /Rect [10 100 30 120] /IRT 12 0 R /Contents (Answered)"),
        note("/Subtype /Stamp /F 20 /Rect [150 40 250 60] /AP << /N 18 0 R >>"),
        note("/Subtype /Stamp /F 4 /OC 23 0 R /Rect [120 10 220 30] /AP << /N 19 0 R >>"),
        note(
            "/Subtype /Widget /F 4 /FT /Tx /T (name) /V (Written) /DA (/F 12 Tf 0 g) /Rect [20 70 120 90] \
             /StructParent 7 /AP << /N 21 0 R >>",
        ),
        // 18
        form("/Matrix [0 1 -1 0 0 0]", "1 0 0 rg 0 0 50 20 re f"),
        form("", "0 0 1 rg 0 0 100 20 re f"),
        "<< /Fields [17 0 R 31 0 R] /CO [17 0 R] /XFA 22 0 R /DR << /Font << /F 7 0 R >> >> >>".to_owned(),
        form(
            "/Resources << /Font << /F 7 0 R >> >>",
            "/Tx BMC BT /F 12 Tf 2 5 Td (Written) Tj ET EMC",
        ),
        stream("", "<xdp>Written again</xdp>"),
        "<< /Type /OCG /Name (Layer) >>".to_owned(),
        // 24
        "<< /Type /StructTreeRoot /K 25 0 R /ParentTree << /Nums [7 25 0 R] >> /ParentTreeNextKey 8 >>"
            .to_owned(),
        "<< /Type /StructElem /S /Form /P 24 0 R /Pg 3 0 R /K << /Type /OBJR /Obj 17 0 R >> >>".to_owned(),
        // 26: a square the file holds no picture of, and a stamp over it
        note("/Subtype /Square /F 4 /Rect [10 100 110 150] /C [1 0 0]"),
        note("/Subtype /Stamp /F 4 /Rect [50 110 150 130] /AP << /N 11 0 R >>"),
        note("/Subtype /Stamp /F 6 /Rect [10 10 60 30] /AP << /N 11 0 R >>"),
        note("/Subtype /Stamp /Rect [200 10 250 30] /AP << /N 11 0 R >>"),
        note(
            "/Subtype /FileAttachment /F 4 /Rect [200 100 220 120] /AP << /N 11 0 R >> /FS << /Type /Filespec \
             /F (a) >>",
        ),
        note("/Subtype /Widget /F 4 /FT /Sig /T (sign) /Rect [200 150 290 170] /AP << /N 11 0 R >>"),
        // 32
        note("/Subtype /Stamp /F 4 /Rect [10 10 110 30] /AP << /N 11 0 R >>"),
        stream("", "0 1 0 rg 0 0 100 20 re f"),
    ])
}

/// What can go into its page went, what cannot stays and is counted by why, and nothing looks another way.
#[test]
fn the_page_draws_what_its_notes_and_fields_showed() {
    let bytes = annotated();
    let (plain, _) = cleaned(&bytes, false).expect("a copy");
    let (copy, account) = cleaned(&bytes, true).expect("a copy");
    let (before, after) = (
        Document::open(plain).expect("the copy opens"),
        Document::open(copy).expect("the copy opens"),
    );
    assert_eq!(account.left, []);
    assert_eq!(account.joined.joined, 5);
    assert_eq!(
        account.joined.stay,
        BTreeMap::from([
            (Why::NoPicture, 1),
            (Why::Hidden, 1),
            (Why::OneOutput, 1),
            (Why::Holds, 1),
            (Why::Signature, 1),
            (Why::WithAnother, 1),
            (Why::Page, 1),
        ])
    );
    assert_eq!(differing(&before, &after, 144.0), Vec::<String>::new());
    let listed: Vec<usize> = Pages::new(&after)
        .every()
        .iter()
        .flatten()
        .map(|page| {
            page_annots(&after, &page.dict)
                .as_array()
                .map_or(0, <[Object]>::len)
        })
        .collect();
    assert_eq!(listed, [0, 6, 1, 0]);

    // The instrument sees a mark that is missing: the first page without its notes looks another way.
    let one = drawn(&after, 0, Purpose::View, 144.0).expect("a page");
    let bare = drawn(
        &Document::open(without_notes(&bytes)).expect("it opens"),
        0,
        Purpose::View,
        144.0,
    );
    let compared = raster_compare::compare(&one.1, &bare.expect("a page").1).expect("one size");
    assert!(compared.max_error > 100, "{compared:?}");
}

/// The first page of [`annotated`] with an empty list.
fn without_notes(bytes: &[u8]) -> Vec<u8> {
    let text = String::from_utf8(bytes.to_vec()).expect("text");
    let list = "/Annots [12 0 R 13 0 R 14 0 R 15 0 R 16 0 R 17 0 R]";
    let empty = format!("/Annots [{}]", " ".repeat(list.len().saturating_sub(10)));
    text.replace(list, &empty).into_bytes()
}

/// The field is no field any more, in the form and in Annex K's second statement of it; what was written
/// in it is text of the page, held by the element that held the field (§14.7.5.3); and the layer still
/// hides what was on it.
#[test]
fn a_field_is_text_of_its_page_and_a_layer_still_hides_what_was_on_it() {
    let (copy, _) = cleaned(&annotated(), true).expect("a copy");
    let after = Document::open(copy).expect("the copy opens");
    let catalog = after.catalog().expect("a catalog");
    let form = after.get_key(&catalog, "AcroForm");
    let form = form
        .as_dict()
        .expect("the signature's field keeps the form");
    assert_eq!(
        after
            .get_key(form, "Fields")
            .as_array()
            .map(<[Object]>::len),
        Some(1)
    );
    assert!(form.get("XFA").is_none());

    let tree = after.get_key(&catalog, "StructTreeRoot");
    let element = after.get_key(tree.as_dict().expect("a tree"), "K");
    let held = after.get_key(element.as_dict().expect("an element"), "K");
    let held = after.get_key(held.as_dict().expect("a reference"), "Obj");
    let held = held.as_stream().expect("the form");
    assert_eq!(
        after.get_key(&held.dict, "StructParent").as_integer(),
        Some(7)
    );

    let (read, shown) = drawn(&after, 0, Purpose::View, 72.0).expect("a page");
    assert!(read.text.contains("Written"), "{}", read.text);
    let pages = Pages::new(&after);
    let page = pages.get(0).expect("a page");
    let mut view = ViewState::of(&after);
    let layer = after
        .xref()
        .object_numbers()
        .map(|number| after.defined_id(number))
        .find(|id| {
            after
                .get(*id)
                .as_dict()
                .is_some_and(|dict| after.get_key(dict, "Name").as_string() == Some(b"Layer"))
        })
        .expect("the layer");
    view.set_group(layer, false);
    let read = interpret_with(&after, &page, &view);
    let target = TargetSpec::for_page(&read.display_list, 1.0, 1 << 26).expect("a target");
    let hidden = render_cpu::CpuRasterizer::new()
        .rasterize(&read.display_list, target)
        .expect("a raster");
    let compared = raster_compare::compare(&shown, &hidden).expect("one size");
    assert!(compared.max_error > 100, "{compared:?}");
}

/// The document written whole, with its notes and fields in the pages or as they are.
fn cleaned(bytes: &[u8], joined: bool) -> Result<(Vec<u8>, Cleaned), Refusal> {
    let sinks = MemorySinks::new();
    let plan = Plan::Clean(CleanPlan {
        source: 0,
        names: "out.pdf".parse().expect("a name"),
        without: Without {
            notes_and_fields: joined,
            ..Without::default()
        },
    });
    let mut report = apply(
        &plan,
        &[Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )?;
    let Some(Origin::Cleaned { account, .. }) = report.outputs.pop().map(|output| output.origin)
    else {
        panic!("a clean copy");
    };
    let copy = sinks.into_outputs().pop().expect("a copy").1;
    Ok((copy, *account))
}

fn drawn(
    document: &Document,
    page: usize,
    purpose: Purpose,
    dots: f32,
) -> Option<(Interpretation, Raster)> {
    let pages = Pages::new(document);
    let page = pages.get(page)?;
    let mut view = ViewState::of(document);
    view.set_purpose(purpose);
    let read = interpret_with(document, &page, &view);
    let target = TargetSpec::for_page(&read.display_list, dots / 72.0, 1 << 26).ok()?;
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(&read.display_list, target)
        .ok()?;
    Some((read, raster))
}

/// The pages of `after` that do not look as those of `before`, by the comparison the renderers are held
/// to, each with the output and what was found. Asked of the pages that list an annotation in `before`.
fn differing(before: &Document, after: &Document, dots: f32) -> Vec<String> {
    let mut differing = Vec::new();
    for (at, page) in Pages::new(before).every().iter().enumerate() {
        let lists = page.as_ref().is_some_and(|page| {
            page_annots(before, &page.dict)
                .as_array()
                .is_some_and(|list| !list.is_empty())
        });
        if !lists {
            continue;
        }
        for purpose in [Purpose::View, Purpose::Print] {
            let (one, other) = (
                drawn(before, at, purpose, dots),
                drawn(after, at, purpose, dots),
            );
            let (Some(one), Some(other)) = (one, other) else {
                differing.push(format!("page {at} {purpose:?}: not drawn"));
                continue;
            };
            match raster_compare::compare(&one.1, &other.1) {
                Ok(compared) if compared.max_error <= 1 => {}
                found => differing.push(format!("page {at} {purpose:?}: {found:?}")),
            }
        }
    }
    differing
}

/// Every document of the corpus that lists an annotation: the copy is clean, and each page looks on the
/// screen and on paper as in the copy whose notes and fields stay.
#[test]
fn the_corpus_looks_the_same_with_its_notes_and_fields_in_the_pages() {
    let Some(some) = support::corpus("tracemonkey.pdf") else {
        eprintln!("no corpus here");
        return;
    };
    let mut paths = Vec::new();
    // Where this is set, the documents of that directory and beneath it are asked instead.
    let elsewhere = std::env::var_os("JOINED_CORPUS").map(std::path::PathBuf::from);
    let mut directories =
        vec![elsewhere.unwrap_or_else(|| some.parent().expect("a directory").to_path_buf())];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory).expect("the corpus") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                directories.push(path);
            } else if path.extension().is_some_and(|kind| kind == "pdf") {
                paths.push(path);
            }
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let refused = std::sync::atomic::AtomicUsize::new(0);
    let wrong = Mutex::new(Vec::new());
    let account = Mutex::new((0_usize, 0_usize, BTreeMap::<Why, usize>::new()));
    std::thread::scope(|scope| {
        for _ in 0..6 {
            scope.spawn(|| {
                while let Some(path) =
                    paths.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let Ok(bytes) = std::fs::read(path) else {
                        continue;
                    };
                    let (Ok((plain, _)), Ok((joined, of))) =
                        (cleaned(&bytes, false), cleaned(&bytes, true))
                    else {
                        refused.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        continue;
                    };
                    let mut found = of
                        .left
                        .iter()
                        .map(|left| left.sentence())
                        .collect::<Vec<_>>();
                    if of.joined.joined > 0 {
                        let before = Document::open(plain).expect("the copy opens");
                        let after = Document::open(joined).expect("the copy opens");
                        found.extend(differing(&before, &after, 96.0));
                    }
                    if !found.is_empty() {
                        wrong.lock().expect("no thread fell").push(format!(
                            "{}: {}",
                            path.display(),
                            found.join("; ")
                        ));
                    }
                    let mut account = account.lock().expect("no thread fell");
                    account.0 = account.0.saturating_add(usize::from(of.joined.joined > 0));
                    account.1 = account.1.saturating_add(of.joined.joined);
                    for (why, many) in of.joined.stay {
                        let all = account.2.entry(why).or_default();
                        *all = all.saturating_add(many);
                    }
                }
            });
        }
    });
    let (documents, joined, stay) = account.into_inner().expect("no thread fell");
    eprintln!(
        "{documents} documents, {joined} in their pages, {stay:?} not; no copy is made of {refused:?} of {}",
        paths.len()
    );
    let wrong = wrong.into_inner().expect("no thread fell");
    assert!(documents > 0);
    assert_eq!(wrong, Vec::<String>::new());
}
