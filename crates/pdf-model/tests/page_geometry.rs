//! What a page *is*, before anything is drawn on it: ISO 32000-2 §7.7.3.
//!
//! Four numbers and two entries decide the size, orientation and origin of every page, and
//! getting any of them wrong moves the whole picture rather than one object on it. The
//! oracle catches that as a `GEOMETRY` verdict — "the comparison cannot even proceed" — which
//! is a blunt instrument: it says the page is the wrong size and nothing about which entry
//! made it so. This file states each rule on its own.
//!
//! **`/UserUnit` is the one a reader easily never reads**, and all three of the oracle's
//! geometry disagreements were it (ADR 0038). Two documents carried
//! `/UserUnit 3` and came out a third of the size two references produced; the third,
//! recorded in `oracle.rs` as "the reverse case … has not been looked into", writes
//! `/MediaBox [0 0 8.5 11]` with `/UserUnit 72` — a page stated in **inches**.

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test code: a malformed fixture should fail loudly, and the fixtures are small \
              pages where no index can overflow"
)]

use std::fmt::Write as _;

use pdf_render::{Rasterizer, TargetSpec};
use pdf_syntax::Document;
use render_cpu::CpuRasterizer;

/// Pixel budget, far above the small pages these tests build.
const GENEROUS: u64 = 1 << 30;

/// A one-page PDF with the given extra entries on the page object, drawing one black square
/// in the bottom-left corner of user space.
fn page_with(entries: &str) -> Vec<u8> {
    let content = "0 g 0 0 10 10 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 50] {entries} \
         /Resources << >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
        content.len().saturating_add(1)
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Renders page one at one device pixel per seventy-second of an inch.
fn render(bytes: Vec<u8>) -> pdf_render::Raster {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.is_complete(),
        "the fixture should draw completely: {:?}",
        interpretation.unsupported
    );
    let target = TargetSpec::for_page(&interpretation.display_list, 1.0, GENEROUS)
        .expect("a small page is a valid target");
    CpuRasterizer::new()
        .rasterize(&interpretation.display_list, target)
        .expect("the display list holds nothing the CPU backend refuses")
}

/// Whether the pixel at `(x, y)` carries the fixture's black square.
///
/// Darkness rather than alpha: §11.4.7 makes the page an isolated group imposed on the
/// medium, so every pixel of a finished render is opaque and an alpha test would say the
/// whole page is marked.
fn marked(raster: &pdf_render::Raster, x: u32, y: u32) -> bool {
    let at = ((y * raster.width + x) * 4) as usize;
    raster.data[at] < 128
}

/// §7.7.3.3 Table 31's `/UserUnit` scales the page and everything on it.
///
/// > A positive number that shall give the size of default user space units, in multiples of
/// > 1 ⁄ 72 inch. The range of supported values shall be implementation-dependent. Default
/// > value: 1.0 (user space unit is 1 ⁄ 72 inch).
///
/// A device asked to draw at a resolution is asked in inches, so a unit that is three
/// seventy-seconds of an inch makes the page three times as large in device pixels and
/// everything on it with it. That is what `mutool` and `ghostscript` do; `poppler` does not,
/// and the clause is what settles it rather than the vote.
#[test]
fn a_user_unit_scales_the_page_and_its_contents() {
    let plain = render(page_with(""));
    assert_eq!((plain.width, plain.height), (100, 50));
    assert!(marked(&plain, 5, 45), "the square is at the bottom left");
    assert!(!marked(&plain, 25, 45), "and is ten units across");

    let scaled = render(page_with("/UserUnit 3"));
    assert_eq!(
        (scaled.width, scaled.height),
        (300, 150),
        "three seventy-seconds of an inch per unit is three times the page"
    );
    assert!(
        marked(&scaled, 25, 145),
        "the square scales with the page — 10 units is now 30 pixels"
    );
    assert!(!marked(&scaled, 35, 145), "and stops where 30 pixels stop");
}

/// A page whose `/MediaBox` is stated in inches, which is what `/UserUnit 72` means.
///
/// `issue19176.pdf` is this fixture: `[0 0 8.5 11]` with `/UserUnit 72` is US Letter. It sat
/// on the oracle's geometry list under a comment calling it "the reverse case" of the two
/// documents that scale *up*, and it is the same entry read the same way.
#[test]
fn a_page_stated_in_inches_is_the_size_those_inches_are() {
    let document = Document::open(page_with_media_box("[0 0 8.5 11]", "/UserUnit 72"))
        .expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let list = pdf_model::interpret(&document, &page).display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let raster = CpuRasterizer::new().rasterize(&list, target).expect("ok");
    assert_eq!((raster.width, raster.height), (612, 792), "US Letter");
}

/// The entry must be positive, and a value that is not is the default rather than a refusal.
///
/// Table 31 says "a positive number". Zero would collapse the page to nothing and a negative
/// one would turn it inside out; both are malformed rather than meaningful, and §7.7.3.3
/// states no recovery, so the default of 1.0 is this reader's documented choice.
#[test]
fn a_user_unit_that_is_not_positive_is_the_default() {
    for stated in ["/UserUnit 0", "/UserUnit -3", "/UserUnit (three)"] {
        let raster = render(page_with(stated));
        assert_eq!(
            (raster.width, raster.height),
            (100, 50),
            "{stated} must leave the page its stated size"
        );
    }
}

/// `/UserUnit` is **not** inheritable, and §7.7.3.3 is what says so.
///
/// > Attributes that are not explicitly identified in the table as inheritable shall not be
/// > inherited.
///
/// §7.7.3.4 describes how the inheritable ones are found; that sentence, which closes the
/// question for every entry the table does not mark, is one clause earlier. Four entries in
/// Table 31 are marked inheritable — `/Resources`, `/MediaBox`, `/CropBox`
/// and `/Rotate` — and `/UserUnit` sits among a dozen that are not. Reading it through the
/// same inheritance the media box uses is the obvious mistake and would scale pages that
/// state nothing.
#[test]
fn a_user_unit_on_an_ancestor_is_not_inherited() {
    let content = "0 g 0 0 10 10 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 /UserUnit 3 /MediaBox [0 0 100 50] \
         /Rotate 90 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /Resources << >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
        content.len().saturating_add(1)
    );
    let raster = render(assemble(&body));
    // `/MediaBox` and `/Rotate` are inheritable, so the page is 100x50 turned on its side.
    assert_eq!(
        (raster.width, raster.height),
        (50, 100),
        "the inheritable entries apply and /UserUnit does not"
    );
}

/// The same builder, with the media box spelled out.
fn page_with_media_box(media_box: &str, entries: &str) -> Vec<u8> {
    let content = "0 g 0 0 10 10 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox {media_box} {entries} \
         /Resources << >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
        content.len().saturating_add(1)
    );
    assemble(&body)
}

/// Wraps numbered objects in a header, a cross-reference table and a trailer.
fn assemble(body: &str) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A one-page PDF with a catalog entry as well as page entries, filling the whole medium.
///
/// The content is a 100×50 black rectangle covering the media box, so what any test of a
/// boundary asks is *where the ink stops* — which is the only observable difference between
/// displaying one boundary and clipping to another.
fn page_and_catalog(catalog: &str, entries: &str) -> Vec<u8> {
    let content = "0 g 0 0 100 50 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R {catalog} >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 50] {entries} \
         /Resources << >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
        content.len().saturating_add(1)
    );
    assemble(&body)
}

/// §14.11.2.1's five boundaries, with the clause's defaults and its intersection rule.
///
/// The three production boxes default to the crop box, are read from the page object alone
/// (§7.7.3.4 makes only four entries inheritable, and none of these is one), and are clipped
/// to the medium: "[i]f the bounds of the crop, trim, bleed or art box extends outside of the
/// bounds of the media box, a processor shall treat the box as its intersection with the
/// media box."
#[test]
fn the_five_page_boundaries_default_and_are_clipped_to_the_medium() {
    use pdf_model::page::Boundary;

    let bytes = page_and_catalog(
        "",
        "/CropBox [10 5 90 45] /BleedBox [0 0 200 200] /TrimBox [20 10 80 40]",
    );
    let document = Document::open(bytes).expect("a valid fixture");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");

    assert_eq!(page.boundary(Boundary::Media), [0.0, 0.0, 100.0, 50.0]);
    assert_eq!(page.boundary(Boundary::Crop), [10.0, 5.0, 90.0, 45.0]);
    assert_eq!(
        page.boundary(Boundary::Bleed),
        [0.0, 0.0, 100.0, 50.0],
        "a bleed box past the medium is its intersection with it"
    );
    assert_eq!(page.boundary(Boundary::Trim), [20.0, 10.0, 80.0, 40.0]);
    assert_eq!(
        page.boundary(Boundary::Art),
        page.boundary(Boundary::Crop),
        "an absent art box is the crop box"
    );
    assert_eq!(
        page.display_box, page.crop_box,
        "with no /ViewArea, the displayed region is the crop box"
    );
}

/// §12.2's `/ViewArea` decides which boundary is displayed, and `/ViewClip` what is clipped.
///
/// Table 147 states them as two questions: `/ViewArea` is "the name of the page boundary
/// representing the area of a page that shall be displayed when viewing the document on the
/// screen", `/ViewClip` "the name of the page boundary to which the contents of a page shall
/// be clipped". So a document may show the medium and still clip the ink to its trim box, and
/// the margin between the two is blank rather than absent — which is what this measures: the
/// raster is the media box's 100×50, and the ink stops at the trim box.
///
/// Both entries are deprecated in PDF 2.0 and both are read, for the reason §8.6.5.1's
/// withdrawn `CalCMYK` is: deprecation tells a *writer* what to stop doing.
#[test]
fn view_area_and_view_clip_choose_what_is_displayed_and_what_is_clipped() {
    let bytes = page_and_catalog(
        "/ViewerPreferences << /ViewArea /MediaBox /ViewClip /TrimBox >>",
        "/CropBox [10 5 90 45] /TrimBox [20 10 80 40]",
    );
    let raster = render(bytes);
    assert_eq!(
        (raster.width, raster.height),
        (100, 50),
        "the media box is displayed, not the crop box"
    );
    assert!(
        marked(&raster, 50, 25),
        "the trim box's interior is painted"
    );
    assert!(
        !marked(&raster, 5, 25),
        "and a point inside the medium but outside the trim box is not"
    );
    assert!(
        !marked(&raster, 50, 45),
        "which holds on the other axis too"
    );
}

/// With no preference, the crop box is both, which is Table 147's own default.
///
/// The point of the assertion is that the feature costs nothing when it is not asked for:
/// every corpus document takes this path, and a display list with a clip in it would be a
/// different display list.
#[test]
fn no_view_preference_displays_the_crop_box_and_clips_to_nothing_else() {
    let bytes = page_and_catalog("", "/CropBox [10 5 90 45] /TrimBox [20 10 80 40]");
    let raster = render(bytes);
    assert_eq!((raster.width, raster.height), (80, 40));
    assert!(marked(&raster, 5, 20), "the crop box's interior is painted");
    assert!(marked(&raster, 75, 20), "all of it, trim box or no");
}

/// ISO 32000-2 §7.7.3.1: the tree may be any shape, and the walk must not assume one.
///
/// > Compliant PDF processors shall be prepared to handle any form of tree structure built of
/// > such nodes.
///
/// The tree below is deliberately none of the shapes the clause's NOTE describes: it is
/// unbalanced, its depths differ between branches, one intermediate node omits `/Type`
/// (§7.7.3.2's Table 30 requires it and real files leave it out, so the walk decides a leaf by
/// the absence of `/Kids`), and one node states a `/Count` that is wrong. What the pages'
/// *order* has to be is the order the `/Kids` arrays give, depth first, which is the only thing
/// that makes a page number mean anything — so each leaf carries a media box of its own width
/// and the assertion reads them back as a sequence.
#[test]
fn a_page_tree_of_any_shape_yields_its_pages_in_the_order_its_kids_arrays_give() {
    // 2 ─┬─ 3 (a page, width 10)
    //    ├─ 4 ─┬─ 5 (a page, width 20)
    //    │     └─ 6 ─── 7 (a page, width 30)   ← a node with no /Type
    //    └─ 8 (a page, width 40)
    let page = |number: u32, parent: u32, width: u32| {
        format!(
            "{number} 0 obj\n<< /Type /Page /Parent {parent} 0 R \
             /MediaBox [0 0 {width} 10] /Resources << >> >>\nendobj\n"
        )
    };
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R 8 0 R] /Count 4 >>\nendobj\n\
         {}\
         4 0 obj\n<< /Type /Pages /Parent 2 0 R /Kids [5 0 R 6 0 R] /Count 99 >>\nendobj\n\
         {}\
         6 0 obj\n<< /Parent 4 0 R /Kids [7 0 R] >>\nendobj\n\
         {}{}",
        page(3, 2, 10),
        page(5, 4, 20),
        page(7, 6, 30),
        page(8, 2, 40)
    );

    let document = Document::open(assemble(&body)).expect("a valid PDF");
    let pages = pdf_model::Pages::new(&document);
    assert_eq!(
        pages.len(),
        4,
        "four leaves, whatever the /Count entries say"
    );

    let widths: Vec<u32> = (0..4)
        .map(|index| {
            let page = pages.get(index).expect("each of the four leaves");
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "test code: every media box here is a small literal"
            )]
            let width = page.media_box[2] as u32;
            width
        })
        .collect();
    assert_eq!(
        widths,
        vec![10, 20, 30, 40],
        "depth first, in each node's own /Kids order"
    );
}

/// The one-page builder again, with the whole `/MediaBox` entry supplied — including no entry.
///
/// The page tree node states none either, so what a caller passes is *all* the file says about
/// its own geometry, which is what §7.7.3.4's rule is about.
fn page_stating(media_box_entry: &str) -> Vec<u8> {
    let content = "0 g 0 0 10 10 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R {media_box_entry} \
         /Resources << >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
        content.len().saturating_add(1)
    );
    assemble(&body)
}

/// The pair that pins §7.7.3.4's rule for the entry it makes required.
///
/// ISO 32000-2 §7.7.3.3 Table 31 makes `/MediaBox` "( Required; inheritable )", and §7.7.3.4
/// says where an inheritable required entry may be written instead:
///
/// > If such an attribute is omitted from a page object, its value shall be inherited from an
/// > ancestor node in the page tree. If the attribute is a required one, a value shall be
/// > supplied in an ancestor node.
///
/// So the two files below differ in exactly one thing — whether *anybody* supplies it — and the
/// difference between them is the whole rule (trap 8's fourth shape). The standard states no
/// recovery for the second, so [`pdf_model::Page::DEFAULT_MEDIA_BOX`] stands in; what this pins
/// is that standing in is **said out loud**, because a page whose size is a guess of ours places
/// every one of the producer's marks somewhere the producer did not ask for.
///
/// The witnesses are real and are in four corpora — `format-corpus`'
/// `T02-03_008_page-object-mediabox-missing.pdf` is built to carry this defect and nothing else
/// — but they are all in optional checkouts, and the pair here runs everywhere. ADR 0389.
#[test]
fn a_page_whose_ancestry_states_no_media_box_is_drawn_on_a_default_and_says_so() {
    use pdf_model::{MediaBoxSubstitution, Unsupported};

    let stated = Document::open(page_stating("/MediaBox [0 0 100 50]")).expect("a valid PDF");
    let pages = pdf_model::Pages::new(&stated);
    let page = pages.get(0).expect("the one page");
    assert_eq!(page.media_box, [0.0, 0.0, 100.0, 50.0]);
    assert_eq!(
        page.substituted_media_box, None,
        "the file supplies the entry, so nothing is substituted"
    );
    assert!(
        pdf_model::interpret(&stated, &page).is_complete(),
        "and nothing is reported"
    );

    let silent = Document::open(page_stating("")).expect("a valid PDF");
    let pages = pdf_model::Pages::new(&silent);
    let page = pages.get(0).expect("the one page");
    assert_eq!(
        page.media_box,
        pdf_model::Page::DEFAULT_MEDIA_BOX,
        "no ancestor states one, and the standard states no recovery"
    );
    assert_eq!(
        page.substituted_media_box,
        Some(MediaBoxSubstitution::Absent),
        "and the page carries why"
    );
    let interpretation = pdf_model::interpret(&silent, &page);
    let reported: Vec<&Unsupported> = interpretation
        .unsupported
        .iter()
        .filter(|item| matches!(item, Unsupported::MediaBox { .. }))
        .collect();
    assert_eq!(
        reported.len(),
        1,
        "reported once for the page, not per mark"
    );
    let Some(Unsupported::MediaBox { detail }) = reported.first() else {
        panic!("the report names the page rather than a mark");
    };
    assert!(
        detail.contains("§7.7.3.4"),
        "the sentence cites the clause the file broke: {detail}"
    );
}

/// The third file of the same pair: the entry is written and is not §7.9.5's rectangle.
///
/// > A rectangle shall be written as an array of four numbers giving the coordinates of a pair
/// > of diagonally opposite corners.
///
/// A producer that wrote three numbers has made a different mistake from one that wrote
/// nothing, and a reader that says "no `/MediaBox`" about it is telling a person to look for an
/// entry that is there. `format-corpus`'
/// `T02-03_009_page-object-mediabox-not-rectangle.pdf` is the corpus witness, and it is the only
/// one of this kind on this disk — `pdftoppm`, `mutool` and `gs` answer it with three different
/// page sizes, which is what a clause stating no recovery looks like from outside.
#[test]
fn a_media_box_that_is_not_a_rectangle_is_reported_as_the_different_mistake_it_is() {
    use pdf_model::{MediaBoxSubstitution, Unsupported};

    let document = Document::open(page_stating("/MediaBox [0 612 792]")).expect("a valid PDF");
    let pages = pdf_model::Pages::new(&document);
    let page = pages.get(0).expect("the one page");
    assert_eq!(page.media_box, pdf_model::Page::DEFAULT_MEDIA_BOX);
    assert_eq!(
        page.substituted_media_box,
        Some(MediaBoxSubstitution::NotARectangle),
        "the entry is written; what is wrong is its value"
    );
    let interpretation = pdf_model::interpret(&document, &page);
    let detail = interpretation
        .unsupported
        .iter()
        .find_map(|item| match item {
            Unsupported::MediaBox { detail } => Some(detail.clone()),
            _ => None,
        })
        .expect("the substitution is reported");
    assert!(
        detail.contains("§7.9.5"),
        "the sentence names the shape the value failed to be: {detail}"
    );
}

/// The fourth file of the same family: §7.9.5's rectangle, enclosing no area.
///
/// This one is not a malformed value at all, which is what made it invisible. §7.9.5 says so
/// itself, in the NOTE under the sentence the test above quotes:
///
/// > NOTE Rectangles can have a width of zero or height of zero.
///
/// So the array passes every test a rectangle reader can apply, and the requirement it fails is
/// Table 31's — that this rectangle "shall define the boundaries of the physical medium on which
/// the page shall be displayed or printed". A medium of zero extent bounds nothing, and a page
/// measured against one has no area for a mark to land in. Refusing it as degenerate in
/// `TargetSpec::for_page` would make the whole document **unviewable**, which is a worse outcome
/// than any wrong pixel and the one outcome the substitution exists to avoid (ADR 0410).
///
/// Both axes are pinned, because a producer can flatten a page in one: `[0 0 0 0]` is the corpus
/// witness (`boundingBox_invalid.pdf`, whose first page is captioned *Empty `/MediaBox`*) and
/// `[0 0 612 0]` is the same failure with a width. **§14.11.2's other four boxes have never had
/// this defect** — each of them *defaults* to a larger box, so `build_page` falls back to one
/// already known good, and the media box is the one they all fall back to. ADR 0410.
#[test]
fn a_media_box_enclosing_no_area_is_a_rectangle_and_still_not_a_medium() {
    use pdf_model::{MediaBoxSubstitution, Unsupported};

    for entry in ["/MediaBox [0 0 0 0]", "/MediaBox [0 0 612 0]"] {
        let document = Document::open(page_stating(entry)).expect("a valid PDF");
        let pages = pdf_model::Pages::new(&document);
        let page = pages.get(0).expect("the one page");
        assert_eq!(
            page.media_box,
            pdf_model::Page::DEFAULT_MEDIA_BOX,
            "{entry} bounds no medium, so the page's extent is this reader's"
        );
        assert_eq!(
            page.substituted_media_box,
            Some(MediaBoxSubstitution::Empty),
            "{entry} is §7.9.5's rectangle, so it is not the NotARectangle mistake"
        );
        assert!(
            page.width() > 0.0 && page.height() > 0.0,
            "{entry} must leave a page with somewhere to draw"
        );
        let interpretation = pdf_model::interpret(&document, &page);
        let detail = interpretation
            .unsupported
            .iter()
            .find_map(|item| match item {
                Unsupported::MediaBox { detail } => Some(detail.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{entry}: the substitution is reported"));
        assert!(
            detail.contains("Table 31"),
            "{entry}: the sentence names the requirement the value failed, which is not \
             §7.9.5's: {detail}"
        );
    }

    // The other direction, and it is what makes the rule a rule rather than a clamp: a stated
    // rectangle *with* area is still the producer's, however small.
    let thin = Document::open(page_stating("/MediaBox [0 0 612 1]")).expect("a valid PDF");
    let pages = pdf_model::Pages::new(&thin);
    let page = pages.get(0).expect("the one page");
    assert_eq!(page.media_box, [0.0, 0.0, 612.0, 1.0]);
    assert_eq!(
        page.substituted_media_box, None,
        "one unit of height is a medium; zero is not"
    );
}

/// An unusable `/MediaBox` on the page does not take a usable one on its parent away.
///
/// §7.7.3.4 makes the entry inheritable, so a value written higher in the tree is a value the
/// file *has* stated for this page. A leaf that then writes nonsense has made a mistake about
/// its own entry, not about its ancestry — and discarding the ancestor's rectangle over it would
/// throw away the one statement of the page's size the producer got right. So the value falls
/// back and only the fault is remembered, for the case where there is nothing to fall back to.
///
/// Pinned for both faults, because `Inherited::overlay` handles them on one path. ADR 0410.
#[test]
fn an_unusable_media_box_falls_back_to_the_ancestors_rather_than_erasing_it() {
    for entry in ["/MediaBox [0 0 0 0]", "/MediaBox [0 612 792]"] {
        let content = "0 g 0 0 10 10 re f";
        let body = format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 100 50] >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R {entry} \
             /Resources << >> /Contents 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
            content.len().saturating_add(1)
        );
        let document = Document::open(assemble(&body)).expect("a valid PDF");
        let pages = pdf_model::Pages::new(&document);
        let page = pages.get(0).expect("the one page");
        assert_eq!(
            page.media_box,
            [0.0, 0.0, 100.0, 50.0],
            "{entry}: the ancestor's rectangle is the file's own statement of the page's size"
        );
        assert_eq!(
            page.substituted_media_box, None,
            "{entry}: nothing was substituted, so nothing is reported"
        );
    }
}

/// §14.11.2.1 intersects a boundary with `MediaBox` even when that intersection is empty.
/// Each supplied box is itself nondegenerate. `ViewArea` selects `MediaBox` so the output
/// viewport remains meaningful while `ViewClip` selects the boundary being checked.
#[test]
fn a_disjoint_page_boundary_clips_all_content_instead_of_defaulting_to_the_medium() {
    let mut painted = Vec::new();
    for name in ["CropBox", "BleedBox", "TrimBox", "ArtBox"] {
        let preferences = format!("/ViewerPreferences << /ViewArea /MediaBox /ViewClip /{name} >>");
        let draw = |rectangle: &str| {
            let bytes = page_and_catalog(&preferences, &format!("/{name} {rectangle}"));
            let document = Document::open(bytes.clone()).expect("exact-xref fixture");
            assert!(
                !document.was_recovered(),
                "fixture does not require recovery"
            );
            render(bytes)
        };
        // The partial-overlap control must use the intersection, not the box's default.
        let overlapping = draw("[50 10 150 40]");
        assert_eq!((overlapping.width, overlapping.height), (100, 50));
        assert!(marked(&overlapping, 75, 25), "{name} overlap paints");
        assert!(
            !marked(&overlapping, 25, 25),
            "{name} clips the left margin"
        );
        assert!(!marked(&overlapping, 75, 5), "{name} clips the other axis");

        let disjoint = draw("[120 10 150 40]");
        assert_eq!((disjoint.width, disjoint.height), (100, 50));
        painted.push((
            name,
            disjoint
                .data
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p != &[255, 255, 255, 255]),
        ));
    }
    assert_eq!(
        painted,
        vec![
            ("CropBox", false),
            ("BleedBox", false),
            ("TrimBox", false),
            ("ArtBox", false)
        ],
        "a present nondegenerate box wholly outside the medium has an empty intersection, not an absent-value default"
    );
}

/// §7.7.3.4: the nearest inherited `CropBox` controls the viewport and content placement;
/// an explicit leaf `CropBox` overrides it. Both controls have distinct visible margins.
#[test]
fn inherited_crop_box_reaches_the_rendered_page_and_a_leaf_can_override_it() {
    let draw = |leaf: &str| {
        let content = "0 g 10 0 20 50 re f";
        let body = format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 100 50] /CropBox [0 0 100 50] >>\nendobj\n\
             3 0 obj\n<< /Type /Pages /Parent 2 0 R /Kids [4 0 R] /Count 1 /CropBox [10 5 90 45] >>\nendobj\n\
             4 0 obj\n<< /Type /Page /Parent 3 0 R /Resources << >> /Contents 5 0 R {leaf} >>\nendobj\n\
             5 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
            content.len()
        );
        let bytes = assemble(&body);
        let document = Document::open(bytes.clone()).expect("exact-xref fixture");
        assert!(!document.was_recovered());
        render(bytes)
    };
    let inherited = draw("");
    assert_eq!((inherited.width, inherited.height), (80, 40));
    assert!(marked(&inherited, 5, 20));
    assert!(!marked(&inherited, 25, 20));
    let explicit = draw("/CropBox [20 10 80 40]");
    assert_eq!((explicit.width, explicit.height), (60, 30));
    assert!(marked(&explicit, 5, 15));
    assert!(!marked(&explicit, 15, 15));
}

/// A zero-area `/CropBox` stated on a page is read as absent, so the crop box an ancestor states
/// is the page's, as §7.7.3.4 makes an absent one: "its value shall be inherited from an ancestor
/// node". The clause inherits only what is omitted, and `[0 0 0 0]` is stated, so this is a repair
/// and it is logged as one, once (ADR 7861). With no ancestor's box behind it the page has no crop
/// box defined at all, and Table 31's default, the media box, is the crop.
#[test]
fn a_zero_area_crop_box_gives_way_to_the_ancestors() {
    let page_of = |node: &str| {
        let content = "0 g 0 0 10 10 re f";
        let body = format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 600 800] {node} \
             >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /CropBox [0 0 0 0] /Resources << >> \
             /Contents 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
            content.len().saturating_add(1)
        );
        let document = Document::open(assemble(&body)).expect("exact-xref fixture");
        let page = pdf_model::Pages::new(&document).get(0).expect("one page");
        let logged = document
            .repairs()
            .iter()
            .filter(|repair| repair.class.name == "model/page-boundary-unusable")
            .count();
        (page, logged)
    };

    let (page, logged) = page_of("/CropBox [50 50 550 750]");
    assert_eq!(
        page.crop_box,
        [50.0, 50.0, 550.0, 750.0],
        "the ancestor's crop box"
    );
    assert_eq!(
        page.display_box,
        [50.0, 50.0, 550.0, 750.0],
        "shown at that crop box"
    );
    assert!(page.crop_box_defined, "the ancestor defines one");
    assert_eq!(logged, 1, "the empty box is a repair, logged once");

    let (page, logged) = page_of("");
    assert_eq!(
        page.crop_box,
        [0.0, 0.0, 600.0, 800.0],
        "the media box, Table 31's default"
    );
    assert!(
        !page.crop_box_defined,
        "an empty box read as absent defines no crop box for Table 396 to style"
    );
    assert_eq!(logged, 1, "the empty box is a repair, logged once");
}

/// §7.9.5: "A rectangle shall be written as an array of four numbers". A page boundary of more is
/// read by its first four, which is a repair, and it is logged at each page that uses the box: not at
/// a page that states its own in place of the one above it.
#[test]
fn a_page_boundary_of_more_than_four_numbers_is_a_repair() {
    let logged = |node: &str, page: &str| {
        let body = format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 {node} >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /Resources << >> {page} >>\nendobj\n"
        );
        let document = Document::open(assemble(&body)).expect("exact-xref fixture");
        let page = pdf_model::Pages::new(&document).get(0).expect("one page");
        assert_eq!(page.media_box, [0.0, 0.0, 600.0, 800.0], "{node} {page:?}");
        document
            .repairs()
            .iter()
            .filter(|repair| repair.class.name == "model/page-boundary-past-four")
            .count()
    };
    let whole = "/MediaBox [0 0 600 800]";
    let more = "/MediaBox [0 0 600 800 99]";
    assert_eq!(logged(whole, ""), 0);
    assert_eq!(logged(more, ""), 1);
    assert_eq!(logged("", more), 1);
    assert_eq!(logged(more, whole), 0);
    for key in ["CropBox", "BleedBox", "TrimBox", "ArtBox"] {
        assert_eq!(
            logged(whole, &format!("/{key} [9 9 90 90 1 2]")),
            1,
            "{key}"
        );
    }
}
