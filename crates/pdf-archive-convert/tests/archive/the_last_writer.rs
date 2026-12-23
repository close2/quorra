//! Where two edits of one conversion reach one object, the second keeps what the first wrote.
//!
//! Each fixture asks for two edits of one page tree node, one page or one parent tree, and holds
//! the output to both: the pages appended beside a `/Kids` restated (ISO 32000-2 §7.7.3.2, Table
//! 30), the marks relocated onto a page that is photographed or loses a resource (§7.8.3, §12.5.5),
//! and the parent tree extended or rebuilt while an annotation's entry leaves it (§14.7.5.4). A
//! conversion whose edits agree the first time converts once, so `settled` is empty.

use super::*;
use pdf_archive_convert::Configuration;
use pdf_archive_convert::profiles::named;
use pdf_syntax::object::{Dictionary, Object};

/// The plan the shipped `profile` makes at `target`, with the losses it grants and `more` rows.
fn shipped(profile: &str, target: Target) -> ArchivePlan {
    let text = named(profile).expect("a shipped profile").text;
    let config = Configuration::read(text, target).expect("it reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(text, target)
    }
}

/// `plan` with the row that lays a text attachment out as an appended page.
fn laying_out_the_note(plan: ArchivePlan) -> ArchivePlan {
    let row = "[site.\"embedded-files/embedded-file-is-itself-pdfa\"]\nremedy = \"preserve\"\n\
               placement = \"append\"\non-failure = \"discard\"\n";
    let target = plan.target;
    let mut preservations = plan_from(row, target).preservations;
    let answered: Vec<_> = preservations.iter().map(|row| row.site.clone()).collect();
    preservations.extend(
        plan.preservations
            .iter()
            .filter(|row| !answered.contains(&row.site))
            .cloned(),
    );
    ArchivePlan {
        preservations,
        ..plan
    }
}

/// The catalog entry naming one attached text file, whose specification is object `at`.
fn a_note_at(at: usize) -> String {
    format!("/Names << /EmbeddedFiles << /Names [(note.txt) {at} 0 R] >> >>")
}

/// The attached text file's two objects, the specification at `at`.
fn the_note(at: usize) -> [Vec<u8>; 2] {
    let text = b"Kept as a page.\n";
    [
        format!(
            "<< /Type /Filespec /F (note.txt) /UF (note.txt) /EF << /F {} 0 R >> >>",
            at.saturating_add(1)
        )
        .into_bytes(),
        stream(
            &format!(
                "/Type /EmbeddedFile /Subtype /text#2Fplain /Length {}",
                text.len()
            ),
            text,
        ),
    ]
}

/// `bytes` with object `number` written again as `body` by an incremental update (§7.5.6).
fn updated(mut bytes: Vec<u8>, number: u32, body: &str) -> Vec<u8> {
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let trailer = text.rfind("trailer\n<<").expect("a trailer");
    let end = text.rfind(">>\nstartxref\n").expect("its end");
    let before = text[end..]
        .lines()
        .nth(2)
        .expect("the last section's offset")
        .to_owned();
    let entries = &text[trailer.saturating_add(10)..end];
    let entries = entries
        .split_once("/Prev")
        .map_or(entries, |(own, _)| own)
        .to_owned();
    let object = bytes.len();
    bytes.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    let section = bytes.len();
    bytes.extend_from_slice(
        format!(
            "xref\n{number} 1\n{object:010} 00000 n \ntrailer\n<<{entries} /Prev {before} >>\n\
             startxref\n{section}\n%%EOF\n"
        )
        .as_bytes(),
    );
    bytes
}

/// Converts under `plan`, holding the output to the target and to having been written in one pass.
fn in_one_pass(source: &[u8], plan: &ArchivePlan, label: &str) -> (Converted, Vec<u8>) {
    let (report, output) = convert_with_plan(source, plan);
    let output =
        output.unwrap_or_else(|| panic!("{label}: it converts\n{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, plan.target).verdict(),
        Verdict::Conforms,
        "{label}"
    );
    assert_eq!(
        conversion(&report).settled,
        Vec::<&str>::new(),
        "{label}: the first output stands"
    );
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let name = format!("last-writer-{}.pdf", label.replace([' ', '/'], "-"));
        std::fs::write(std::path::Path::new(&directory).join(name), &output)
            .expect("the artifact is written");
    }
    (report, output)
}

fn opened(output: &[u8]) -> Document {
    Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens")
}

/// The colour of the first page at `x`, `y` in its own 200-unit square, y up.
fn colour_at(output: &[u8], x: usize, y: usize) -> [u8; 3] {
    use pdf_render::Rasterizer as _;
    let document = opened(output);
    let page = pdf_model::Pages::new(&document).get(0).expect("the page");
    let drawn = pdf_model::interpret(&document, &page);
    assert!(drawn.unsupported.is_empty(), "{:?}", drawn.unsupported);
    let target =
        pdf_render::TargetSpec::for_page(&drawn.display_list, 1.0, 16 << 20).expect("a target");
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(&drawn.display_list, target)
        .expect("a raster");
    let (pixels, _) = raster.data.as_chunks::<4>();
    let (rows, _) = pixels.as_chunks::<200>();
    let row = rows.iter().rev().nth(y).expect("a row of the page");
    let [red, green, blue, _] = row[x];
    [red, green, blue]
}

/// Whether a colour is the fixture's yellow, whose blue the profile's table may round.
fn is_yellow([red, green, blue]: [u8; 3]) -> bool {
    red > 250 && green > 250 && blue < 5
}

/// A `Sound` annotation over the ink, printed, drawing object `form`.
fn a_sound(form: usize) -> String {
    format!("<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /F 4 /AP << /N {form} 0 R >> >>")
}

/// The yellow square the annotation draws.
fn a_yellow_square() -> Vec<u8> {
    let marks = b"1 1 0 rg 0 0 40 40 re f\n";
    stream(
        &format!(
            "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Resources << >> /Length {}",
            marks.len()
        ),
        marks,
    )
}

const TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];

fn base(target: Target) -> Conforming {
    match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    }
}

#[test]
fn a_page_appended_beside_a_kid_that_names_nothing_stays_in_the_tree() {
    // Table 30: `/Kids` lists page objects or page tree nodes, and `/Count` the leaves beneath.
    // Object 99 is not in the file, so its entry goes and the count is the one page's and the
    // appended one's.
    let target = Target::Two(Level::B);
    let source = Conforming {
        catalog: a_note_at(6),
        more_pages: vec![99],
        binary_objects: the_note(6).to_vec(),
        contents: Some((String::new(), b"1 0 0 rg 10 10 50 50 re f".to_vec())),
        ..Conforming::part_two()
    }
    .build();
    let plan = laying_out_the_note(plan_from("", target));
    let (report, output) = in_one_pass(&source, &plan, "a null kid");
    assert_eq!(conversion(&report).attachments.len(), 1);
    let document = opened(&output);
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "Pages");
    let root = root.as_dict().expect("the root");
    assert_eq!(document.get_key(root, "Count").as_integer(), Some(2));
    let kids = document.get_key(root, "Kids");
    let kids = kids.as_array().expect("an array");
    assert_eq!(kids.len(), 2, "the page and the appended one: {kids:?}");
    assert!(
        kids.iter()
            .all(|kid| document.resolve(kid).as_dict().is_some())
    );
}

#[test]
fn marks_relocated_onto_a_photographed_page_are_drawn_over_the_photograph() {
    // `at-least-a-scan` takes both losses: the content stream's undefined operator has the page
    // photographed, and the `Sound` annotation's appearance goes onto the page it was on.
    for target in TARGETS {
        let source = Conforming {
            page: "/Annots [6 0 R]".to_owned(),
            contents: Some((
                String::new(),
                b"q 0 0 0 rg 0 0 50 50 re f 1 2 Frobnicate".to_vec(),
            )),
            objects: vec![a_sound(7)],
            binary_objects: vec![a_yellow_square()],
            ..base(target)
        }
        .build();
        let label = format!("photographed {target}");
        let (report, output) = in_one_pass(&source, &shipped("at-least-a-scan", target), &label);
        assert_eq!(conversion(&report).photographed.len(), 1, "{label}");
        assert_eq!(conversion(&report).preserved.len(), 1, "{label}");
        assert!(is_yellow(colour_at(&output, 40, 50)), "{label}: the marks");
        assert_eq!(colour_at(&output, 10, 10), [0, 0, 0], "{label}: the page");
    }
}

#[test]
fn a_resource_taken_out_of_a_page_stays_out_when_marks_are_relocated_onto_it() {
    // The image no content names fails section 6.2.8's `/Interpolate` and goes with its entry,
    // whether the page writes its `/Resources` in place, names it, or inherits it (§7.7.3.4).
    let image = String::from_utf8_lossy(&stream(
        "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
         /BitsPerComponent 8 /Interpolate true /Length 1",
        b"\x00",
    ))
    .into_owned();
    let page = |resources: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] {resources} /Contents 4 0 R \
             /Annots [6 0 R] >>"
        )
    };
    for target in TARGETS {
        let source = Conforming {
            page: "/Annots [6 0 R]".to_owned(),
            resources: "/XObject << /Im0 7 0 R >>".to_owned(),
            contents: Some((String::new(), b"0 0 0 rg 0 0 50 50 re f".to_vec())),
            objects: vec![
                a_sound(10),
                image.clone(),
                "<< /XObject 9 0 R >>".to_owned(),
                "<< /Im0 7 0 R >>".to_owned(),
            ],
            binary_objects: vec![a_yellow_square()],
            ..base(target)
        }
        .build();
        let named = updated(source.clone(), 3, &page("/Resources 8 0 R"));
        let node = "<< /Type /Pages /Kids [3 0 R] /Count 1 /Resources << /XObject << /Im0 7 0 R \
                    >> >> >>";
        let inherited = updated(updated(source.clone(), 3, &page("")), 2, node);
        // The exemption withdraws nothing from a dictionary a page only inherits, so its entry stays
        // and the marks are named beside it.
        for (shape, source, taken_out) in [
            ("in place", source, 1),
            ("named", named, 1),
            ("inherited", inherited, 0),
        ] {
            let label = format!("resource {shape} {target}");
            let (report, output) =
                in_one_pass(&source, &shipped("at-least-a-scan", target), &label);
            assert_eq!(
                conversion(&report).removed_unreferenced_resources.len(),
                taken_out,
                "{label}"
            );
            assert_eq!(
                String::from_utf8_lossy(&output).contains("/Im0"),
                taken_out == 0,
                "{label}: the entry removed is in no dictionary of the output"
            );
            assert!(is_yellow(colour_at(&output, 40, 50)), "{label}: the marks");
        }
    }
}

#[test]
fn a_q_balanced_in_its_own_stream_is_not_closed_again_by_the_relocation() {
    // §8.4.2's balance across the `/Contents` array: the page's stream leaves a `q` open, which
    // the write as drawn closes at the stream's end, so the relocation's stream has the one `q`
    // it wrote itself left to close.
    for target in TARGETS {
        let source = Conforming {
            page: "/Annots [6 0 R]".to_owned(),
            contents: Some((String::new(), b"q 0 0 0 rg 0 0 50 50 re f".to_vec())),
            objects: vec![a_sound(7)],
            binary_objects: vec![a_yellow_square()],
            ..base(target)
        }
        .build();
        let label = format!("open q {target}");
        let (_, output) = in_one_pass(&source, &shipped("as-shown", target), &label);
        assert!(is_yellow(colour_at(&output, 40, 50)), "{label}: the marks");
        let document = opened(&output);
        let page = pdf_model::Pages::new(&document).get(0).expect("the page");
        let (content, _) = page.content_with_report(&document);
        let text = String::from_utf8_lossy(&content).into_owned();
        let count = |operator| {
            text.split_whitespace()
                .filter(|word| *word == operator)
                .count()
        };
        assert_eq!(count("q"), count("Q"), "{label}: {text}");
    }
}

/// A tagged page, `/StructParents 0`, holding one sequence and a hidden `Link` whose object
/// reference is all of element 10, with an attached text file at 11; the parent tree is `tree`.
fn a_hidden_link(tree: &str, page_entries: &str) -> Vec<u8> {
    Conforming {
        catalog: format!(
            "/MarkInfo << /Marked true >> /StructTreeRoot 6 0 R /Lang (en) {}",
            a_note_at(11)
        ),
        page: format!("{page_entries} /Annots [8 0 R]"),
        contents: Some((
            String::new(),
            b"/P << /MCID 0 >> BDC 1 0 0 rg 20 20 50 50 re f EMC".to_vec(),
        )),
        objects: vec![
            format!("<< /Type /StructTreeRoot /K 7 0 R {tree} >>"),
            "<< /Type /StructElem /S /Document /P 6 0 R /K [9 0 R 10 0 R] >>".to_owned(),
            "<< /Type /Annot /Subtype /Link /Rect [10 10 50 50] /F 2 /StructParent 1 \
             /Contents (Hidden) /Border [0 0 0] >>"
                .to_owned(),
            "<< /Type /StructElem /S /P /P 7 0 R /Pg 3 0 R /K 0 >>".to_owned(),
            "<< /Type /StructElem /S /Link /P 7 0 R /Pg 3 0 R /K << /Type /OBJR /Obj 8 0 R >> >>"
                .to_owned(),
        ],
        binary_objects: the_note(11).to_vec(),
        ..Conforming::part_two()
    }
    .build()
}

/// The element a page's sequence `mcid` finds through the parent tree, by its type.
fn found(document: &Document, page: &Dictionary, mcid: i64) -> Option<Vec<u8>> {
    let element =
        pdf_model::structure::ParentTree::for_page(document, page).element(document, mcid)?;
    document
        .get_key(&element, "S")
        .as_name()
        .map(|name| name.as_bytes().to_vec())
}

fn hiding_nothing(plan: ArchivePlan) -> ArchivePlan {
    ArchivePlan {
        authorised: Authorisations {
            hidden_annotation: true,
            ..plan.authorised
        },
        ..plan
    }
}

#[test]
fn a_parent_tree_that_gains_a_page_and_loses_an_annotation_does_both() {
    // §14.7.5.4: the appended page's key has its entry, the annotation's has none, and the page
    // the producer wrote keeps its own. The tree's root is a leaf, or a node of one leaf, and an
    // object or written in the structure tree root.
    let target = Target::Two(Level::B);
    let plan = hiding_nothing(laying_out_the_note(plan_from("", target)));
    let leaf = "<< /Nums [0 [9 0 R] 1 10 0 R] >>";
    for (label, tree) in [
        ("direct leaf", leaf),
        ("indirect leaf", "13 0 R"),
        ("direct node", "<< /Kids [14 0 R] >>"),
        ("indirect node", "15 0 R"),
    ] {
        let mut source = a_hidden_link(
            &format!("/ParentTree {tree} /ParentTreeNextKey 2"),
            "/StructParents 0",
        );
        for (number, body) in [
            (13, leaf),
            (14, "<< /Limits [0 1] /Nums [0 [9 0 R] 1 10 0 R] >>"),
            (15, "<< /Kids [14 0 R] >>"),
        ] {
            source = updated(source, number, body);
        }
        // Table 15's `/Size` counts the objects the updates added.
        let source = String::from_utf8_lossy(&source)
            .contains("/Size 13")
            .then(|| resized(&source))
            .expect("the fixture's size");
        let (_, output) = in_one_pass(&source, &plan, label);
        assert!(
            !String::from_utf8_lossy(&output).contains("(Hidden)"),
            "{label}: nothing carries the annotation"
        );
        let document = opened(&output);
        let pages = pdf_model::Pages::new(&document);
        assert_eq!(pages.len(), 2, "{label}");
        let page = |index| pages.get(index).expect("the page").dict.clone();
        assert_eq!(found(&document, &page(0), 0).as_deref(), Some(&b"P"[..]));
        assert_eq!(
            found(&document, &page(1), 0).as_deref(),
            Some(&b"P"[..]),
            "{label}: the appended page finds its element"
        );
    }
}

/// `source` with every `/Size 13` written `/Size 16`.
fn resized(source: &[u8]) -> Vec<u8> {
    let (was, now) = (b"/Size 13", b"/Size 16");
    let mut out = source.to_vec();
    let mut at = 0;
    while let Some(found) = out[at..]
        .windows(was.len())
        .position(|window| window == was)
    {
        let start = at.saturating_add(found);
        at = start.saturating_add(was.len());
        out[start..at].copy_from_slice(now);
    }
    out
}

#[test]
fn a_rebuilt_parent_tree_holds_no_entry_for_an_annotation_the_archive_removes() {
    // §14.7.5.4 asks an entry for "each object that is a content item of at least one structure
    // element", and an annotation the archive takes off its page is an item of none.
    let target = Target::Two(Level::B);
    let plan = plan_from("", target);
    let source = a_hidden_link("", "");
    for (label, plan) in [
        (
            "rebuilt",
            hiding_nothing(ArchivePlan {
                authorised: Authorisations {
                    embedded_file: true,
                    ..Authorisations::default()
                },
                ..plan.clone()
            }),
        ),
        (
            "rebuilt and extended",
            hiding_nothing(laying_out_the_note(plan)),
        ),
    ] {
        let (report, output) = in_one_pass(&source, &plan, label);
        let rebuilt = conversion(&report)
            .decided
            .iter()
            .find(|decided| decided.decision == Decision::Mechanical(Rewrite::ParentTreeRebuilt))
            .expect("the parent tree is rebuilt");
        assert_eq!(rebuilt.changed, 1, "{label}: the page's entry alone");
        assert!(
            !String::from_utf8_lossy(&output).contains("(Hidden)"),
            "{label}: nothing carries the annotation"
        );
        let document = opened(&output);
        let page = pdf_model::Pages::new(&document).get(0).expect("the page");
        assert_eq!(found(&document, &page.dict, 0).as_deref(), Some(&b"P"[..]));
    }
}

#[test]
fn an_element_that_loses_a_photographed_pages_leaf_still_gains_the_appended_pages() {
    // The one `Document` element holds the photographed page's sequence itself, so its `/K` loses
    // that leaf and gains the `Part` the appended page is described by.
    let target = Target::Two(Level::B);
    let source = Conforming {
        catalog: format!(
            "/MarkInfo << /Marked true >> /StructTreeRoot 6 0 R /Lang (en) {}",
            a_note_at(9)
        ),
        page: "/StructParents 0".to_owned(),
        contents: Some((
            String::new(),
            b"/P << /MCID 0 >> BDC 1 0 0 rg 20 20 50 50 re f 1 2 Frobnicate EMC".to_vec(),
        )),
        objects: vec![
            "<< /Type /StructTreeRoot /K 7 0 R /ParentTree 8 0 R /ParentTreeNextKey 1 >>"
                .to_owned(),
            "<< /Type /StructElem /S /Document /P 6 0 R /Pg 3 0 R /K [0] >>".to_owned(),
            "<< /Nums [0 [7 0 R]] >>".to_owned(),
        ],
        binary_objects: the_note(9).to_vec(),
        ..Conforming::part_two()
    }
    .build();
    let plan = laying_out_the_note(shipped("at-least-a-scan", target));
    let (report, output) = in_one_pass(&source, &plan, "untagged and extended");
    assert_eq!(conversion(&report).photographed.len(), 1);
    let document = opened(&output);
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "StructTreeRoot");
    let element = document.get_key(root.as_dict().expect("the root"), "K");
    let element = match element {
        Object::Array(items) => document.resolve(&items[0]),
        single => single,
    };
    let kids = document.get_key(element.as_dict().expect("the Document"), "K");
    let kids = kids.as_array().expect("its kids");
    let types: Vec<Option<Vec<u8>>> = kids
        .iter()
        .map(|kid| {
            document
                .resolve(kid)
                .as_dict()
                .and_then(|kid| document.get_key(kid, "S").as_name().cloned())
                .map(|name| name.as_bytes().to_vec())
        })
        .collect();
    assert_eq!(
        types,
        [Some(b"Part".to_vec())],
        "the leaf went, the page came"
    );
}
