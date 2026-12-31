//! *Without hidden layers* (ISO 32000-2 §8.11, ADR 11521): what the document's own configuration hides is
//! in no byte of the copy, and every page of the copy looks as the document's does.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a test states what it needs"
)]

mod support;

use std::fmt::Write as _;

use pdf_model::Pages;
use pdf_model::content::{Interpretation, interpret};
use pdf_render::{Raster, Rasterizer, TargetSpec};
use pdf_syntax::{Document, Object};
use pdf_transform::clean::{CleanPlan, Cleaned, Without};
use pdf_transform::{Budget, MemorySinks, Origin, Plan, Policy, Refusal, Source, apply};

/// Dots an inch the pages are compared at.
const DOTS: f32 = 144.0;

/// The words of every hidden thing below begin with this.
const SECRET: &str = "Hidden";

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

/// A page with a hidden layer (20), a shown one (21) and one hidden on the screen and printed (22), and
/// `content`.
fn layered(content: &str) -> Vec<u8> {
    let helvetica = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned();
    file(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [8 0 R 9 0 R] >> /StructTreeRoot 16 0 R \
         /MarkInfo << /Marked true >> /OCProperties << /OCGs [20 0 R 21 0 R 22 0 R] \
         /D << /OFF [20 0 R 22 0 R] /Order [[(Hidden heading) 20 0 R] 20 0 R [21 0 R] [(Kept heading) 22 0 R]] \
         /AS [<< /Event /Print /Category [/Print] /OCGs [22 0 R] >>] >> >> >>"
            .to_owned(),
        // §7.7.3.4: the resources are the node's, so what goes has to go from there.
        "<< /Type /Pages /Kids [3 0 R 15 0 R] /Count 2 /Resources << /Font << /F 5 0 R /G 6 0 R >> \
         /XObject << /Secret 7 0 R /Both 10 0 R /Bild 11 0 R >> /Properties << /H 20 0 R /V 21 0 R \
         /P 22 0 R /Not 12 0 R /Any 13 0 R >> /Pattern << /W 14 0 R >> >> >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R /Annots [8 0 R 9 0 R] \
         /StructParents 0 >>"
            .to_owned(),
        stream("", content),
        helvetica.clone(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Note (Hidden font) >>".to_owned(),
        // A form that is hidden as a whole.
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 100 100] /OC 20 0 R",
            "BT 0 0 Td (Hidden form) Tj ET",
        ),
        // Two fields, one of them on the hidden layer.
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Hidden field) /V (Hidden value) \
         /Rect [10 10 60 30] /OC 20 0 R >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (kept) /Rect [70 10 120 30] >>".to_owned(),
        // A form with a hidden part, which has no resources of its own.
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 100 100]",
            "0 0 1 rg 0 0 20 20 re f /OC /H BDC BT /G 9 Tf 5 5 Td (Hidden part) Tj ET EMC",
        ),
        stream(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray /Note (Hidden picture)",
            "A",
        ),
        "<< /Type /OCMD /OCGs [20 0 R 21 0 R] /P /AnyOff >>".to_owned(),
        "<< /Type /OCMD /VE [/Or 20 0 R [/And 21 0 R [/Not 20 0 R]]] >>".to_owned(),
        stream(
            "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 5 5] /XStep 5 /YStep 5 \
             /Resources << >> /Note (Hidden pattern)",
            "0 0 2 2 re f",
        ),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
        "<< /Type /StructTreeRoot /K 17 0 R >>".to_owned(),
        "<< /Type /StructElem /S /Document /P 16 0 R /K [18 0 R 19 0 R 23 0 R] /Alt (Hidden and shown) >>"
            .to_owned(),
        "<< /Type /StructElem /S /P /P 17 0 R /Pg 3 0 R /K 0 /ActualText (Hidden words) >>".to_owned(),
        "<< /Type /StructElem /S /P /P 17 0 R /Pg 3 0 R /K 1 /ActualText (Shown words) >>".to_owned(),
        "<< /Type /OCG /Name (Hidden layer) >>".to_owned(),
        "<< /Type /OCG /Name (Shown layer) >>".to_owned(),
        "<< /Type /OCG /Name (Printed layer) /Usage << /Print << /PrintState /ON >> >> >>".to_owned(),
        "<< /Type /StructElem /S /P /P 17 0 R /Pg 3 0 R /K 2 /ActualText (Whole words) >>".to_owned(),
    ])
}

/// Every way a page has of hiding something, among things that are seen and depend on it.
const EVERYTHING: &str = "\
/P << /MCID 0 /ActualText (Hidden too) >> BDC /OC /H BDC BT /G 14 Tf 20 170 Td (Hidden words) Tj ET EMC EMC
/P << /MCID 1 >> BDC BT /F 12 Tf 20 150 Td 2 Tc 90 Tz (Before ) Tj /OC /H BDC (Hidden between) Tj \
[(Hidden) -200 (again)] TJ EMC (after) Tj 0 Tc 100 Tz 0 -14 Td (next) Tj ET EMC
/OC /H BDC q /Pattern cs /W scn 0 0 300 200 re f Q EMC
/OC /H BDC /Pattern cs /W scn 200 150 20 20 re W f EMC 1 0 0 rg 190 140 60 60 re f
q /OC /H BDC 1 0 0 1 40 0 cm 60 0 0 60 0 0 cm /Bild Do /Secret Do 0 g 0 0 1 1 re f EMC \
0 0.5 0 rg 0 0 0.2 0.2 re f Q
/Secret Do q 1 0 0 1 100 60 cm /Both Do Q
/P << /MCID 2 >> BDC 0 0 1 rg 230 20 10 10 re f EMC
/OC /V BDC 0 1 1 rg 150 20 10 10 re f EMC
/OC /P BDC 1 0 1 rg 170 20 10 10 re f EMC
/OC /Not BDC 1 1 0 rg 190 20 10 10 re f EMC
/OC /Any BDC 0 1 0 rg 210 20 10 10 re f EMC";

fn cleaned(bytes: &[u8]) -> Result<(Vec<u8>, Cleaned), Refusal> {
    let sinks = MemorySinks::new();
    let plan = Plan::Clean(CleanPlan {
        source: 0,
        names: "out.pdf".parse().expect("a name"),
        without: Without {
            hidden_layers: true,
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

fn drawn(document: &Document, page: usize) -> (Interpretation, Raster) {
    let pages = Pages::new(document);
    let page = pages.get(page).expect("the page");
    let read = interpret(document, &page);
    let scale = DOTS / 72.0;
    let target = TargetSpec::for_page(&read.display_list, scale, 1 << 28).expect("a target");
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(&read.display_list, target)
        .expect("a raster");
    (read, raster)
}

/// Asserts that every page of `after` looks as `before`'s, by the comparison the renderers are held to.
fn assert_same_look(before: &Document, after: &Document) {
    let many = Pages::new(before).len();
    assert_eq!(many, Pages::new(after).len());
    for page in 0..many {
        let compared = raster_compare::compare(&drawn(before, page).1, &drawn(after, page).1)
            .expect("pages of one size");
        // A distance written with four decimals of a thousandth of an em is no part of a pixel.
        assert!(compared.max_error <= 1, "page {page}: {compared:?}");
    }
}

/// Every string, name and stream of `document`, decoded.
fn everything_said(document: &Document) -> String {
    let mut said =
        String::from_utf8_lossy(document.bytes().whole().expect("in memory")).into_owned();
    for number in document.xref().object_numbers() {
        let object = document.get(document.defined_id(number));
        let _ = write!(said, "\n{object:?}");
        if let Object::Stream(stream) = &object
            && let Some(decoded) = document.decoded_stream_data(stream)
        {
            said.push_str(&String::from_utf8_lossy(&decoded));
        }
        strings(&object, &mut said);
    }
    said
}

fn strings(value: &Object, said: &mut String) {
    match value {
        Object::String(bytes) => {
            said.push('\n');
            said.push_str(&String::from_utf8_lossy(bytes));
        }
        Object::Array(items) => items.iter().for_each(|item| strings(item, said)),
        Object::Dictionary(dict) => dict.iter().for_each(|(_, item)| strings(item, said)),
        Object::Stream(stream) => stream.dict.iter().for_each(|(_, item)| strings(item, said)),
        _ => {}
    }
}

/// The instrument is read first: the document says every hidden word, and the copy none of them. What
/// was seen is where it was, the string after a hidden one included (§9.4.4).
#[test]
fn what_nobody_is_shown_is_not_in_the_copy_and_every_page_looks_the_same() {
    let bytes = layered(EVERYTHING);
    let before = Document::open(bytes.clone()).expect("the document opens");
    assert!(everything_said(&before).contains(SECRET));

    let (copy, account) = cleaned(&bytes).expect("the copy is made");
    let after = Document::open(copy).expect("the copy opens");
    let said = everything_said(&after);
    let from = said.find(SECRET).map(|at| said.get(at..));
    let from = from.map(|from| from.map(|from| from.chars().take(300).collect::<String>()));
    assert_eq!(from, None);
    assert_eq!((account.layers, account.left.as_slice()), (1, &[][..]));
    for kept in [
        "Shown layer",
        "Printed layer",
        "Kept heading",
        "Whole words",
        "kept",
    ] {
        assert!(said.contains(kept), "{kept}");
    }
    // What an element said for all it held is gone with a part of it (§14.9.4).
    assert!(!said.contains("Shown words"));
    assert_same_look(&before, &after);
    assert_eq!(drawn(&after, 0).0.text, "Before  after\nnext");
}

/// What is left can still be switched, and what depended on the layer that went answers as it did with
/// that layer off (§8.11.2.2, Table 97).
#[test]
fn the_layers_that_stay_are_switched_as_before() {
    let bytes = layered(EVERYTHING);
    let (copy, _) = cleaned(&bytes).expect("the copy is made");
    let squares = |bytes: &[u8], on: bool| {
        let document = Document::open(bytes.to_vec()).expect("it opens");
        let mut view = pdf_model::view::ViewState::of(&document);
        let shown = document
            .xref()
            .object_numbers()
            .map(|number| document.defined_id(number))
            .find(|id| {
                document.get(*id).as_dict().is_some_and(|dict| {
                    dict.get("Name").and_then(Object::as_string) == Some(b"Shown layer")
                })
            })
            .expect("the shown layer");
        view.set_group(shown, on);
        let pages = Pages::new(&document);
        let page = pages.get(0).expect("a page");
        let read = pdf_model::content::interpret_with(&document, &page, &view);
        let scale = DOTS / 72.0;
        let target = TargetSpec::for_page(&read.display_list, scale, 1 << 28).expect("a target");
        render_cpu::CpuRasterizer::new()
            .rasterize(&read.display_list, target)
            .expect("a raster")
    };
    for on in [true, false] {
        let before = squares(&bytes, on);
        let after = squares(&copy, on);
        let compared = raster_compare::compare(&before, &after).expect("one size");
        assert!(compared.max_error <= 1, "the layer on: {on}, {compared:?}");
    }
}

/// A document that hides nothing is not touched by the tick.
#[test]
fn a_document_without_a_hidden_layer_loses_nothing() {
    let bytes = String::from_utf8(layered("/OC /H BDC 0 0 9 9 re f EMC"))
        .expect("text")
        .replace("/OFF [20 0 R 22 0 R]", "/OFF [           ]");
    let (copy, account) = cleaned(bytes.as_bytes()).expect("the copy is made");
    assert_eq!(account.layers, 0);
    let after = Document::open(copy).expect("the copy opens");
    assert!(everything_said(&after).contains("Hidden layer"));
}

/// Where the words after a hidden string cannot be put where they are, there is no copy, and the page is
/// named: a page that moved is no copy of this one.
#[test]
fn a_page_that_would_move_is_refused_by_name() {
    let bytes = layered("BT /Nothing 12 Tf /OC /H BDC (Hidden) Tj EMC (after) Tj ET");
    let Err(Refusal::Assembly(why)) = cleaned(&bytes) else {
        panic!("a refusal");
    };
    assert!(why.contains("page 1"), "{why}");
}

/// Every document of the corpus that has layers: the copy is clean and each page looks the same.
#[test]
fn the_corpus_looks_the_same_without_its_hidden_layers() {
    let Some(some) = support::corpus("tracemonkey.pdf") else {
        eprintln!("no corpus here");
        return;
    };
    let mut with_layers = 0_usize;
    let mut left_out = 0_usize;
    for entry in std::fs::read_dir(some.parent().expect("a directory")).expect("the corpus") {
        let path = entry.expect("an entry").path();
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        if path.extension().is_none_or(|kind| kind != "pdf") {
            continue;
        }
        let Ok(before) = Document::open(bytes.clone()) else {
            continue;
        };
        if pdf_model::view::ViewState::of(&before)
            .optional_content()
            .is_none()
        {
            continue;
        }
        with_layers = with_layers.saturating_add(1);
        match cleaned(&bytes) {
            Ok((copy, account)) => {
                left_out = left_out.saturating_add(account.layers);
                eprintln!("{}: {} left out", path.display(), account.layers);
                assert_eq!(account.left, [], "{}", path.display());
                if account.layers > 0 {
                    assert_same_look(&before, &Document::open(copy).expect("the copy opens"));
                }
            }
            Err(why) => eprintln!("{}: {why:?}", path.display()),
        }
    }
    eprintln!("{with_layers} with layers, {left_out} layers left out");
    assert!(with_layers > 0);
}
