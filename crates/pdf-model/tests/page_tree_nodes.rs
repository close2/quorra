//! §7.7.3.2's page tree node, and the one entry that decides whether a dictionary is a page.
//!
//! ISO 32000-2 §7.7.3.2 Table 30 makes a node's children **required**:
//!
//! > ( Required ) An array of indirect references to the immediate children of this node. The
//! > children shall only be page objects or other page tree nodes.
//!
//! Errata Collection 3's Issue #271 adds two rules to that cell — *null entries shall not be
//! present* and *the length of the array shall be at least one* — and a third to `/Count`, which
//! *shall be 1 or greater*. They are written here as prose rather than as part of the quotation
//! because `doc/md/` is what `cargo test -p conformance` verifies a blockquote against.
//!
//! and §7.7.3.3 Table 31 says what a page object calls itself:
//!
//! > ( Required ) The type of PDF object that this dictionary describes; shall be Page for a
//! > page object or Template for an invisible Template page (see 12.7.7, "Named pages").
//!
//! `pdf_model::page` walks the tree by asking for `/Kids` and treating a dictionary without one
//! as a leaf. That is deliberate and stays: a page object that omits `/Type` is common, and
//! trusting the entry in *that* direction would drop such pages from their documents. What it
//! could not distinguish was the file that answers the question itself — a dictionary stating
//! `/Type /Pages` and no `/Kids`, which has said in one breath that it is a node and that it has
//! no children. It was drawn as a page, and since it has no `/Contents` the page came back blank
//! **in silence**.
//!
//! # Each test is a pair differing in one entry
//!
//! Trap 8's fourth shape: the rule is what the *difference* between two files produces, so every
//! fixture below is `hello_world.pdf`'s two-object tree with exactly one thing changed. The
//! reason it needs pinning by hand is the census in ADR 0305: **not one** of the 65 703 crawled
//! web documents that open has such a node, so no corpus this project can grow will exercise it.
//!
//! # Where the witness came from
//!
//! `doc/corpora/format-corpus` (ADR 0305):
//! `pdf-handbuilt-test-corpus/T02-02_005_page-tree-no-kids.pdf`, one of 89 files carrying a
//! single deliberate structural defect apiece and all drawing the same *Hello PDF-world!*. It
//! rendered blank while the survey called it complete; it now draws the same ink as the intact
//! file, because the page its producer wrote is found by the recovery scan Table 31 justifies.
//! ADR 0305.

#![expect(
    clippy::expect_used,
    reason = "test code: a malformed fixture should fail loudly"
)]

use std::path::Path;

use pdf_syntax::Document;

/// `hello_world.pdf`'s shape: a catalogue, one page tree node, one page, one content stream.
///
/// `root` is written verbatim as object 1's dictionary body and `page_type` as object 2's, so a
/// caller changes one entry and nothing else.
fn tree(root: &str, page_type: &str) -> Vec<u8> {
    // No cross-reference table: `Document::open` rebuilds by scanning for object headers, which
    // is what every fixture in `contents_entry.rs` relies on too and keeps the offsets out of a
    // hand-written file where they would rot on the first edit.
    format!(
        "%PDF-1.7\n\
         1 0 obj\n<< {root} >>\nendobj\n\
         2 0 obj\n<< /Parent 1 0 R /MediaBox [0 0 200 100] /Resources << >> {page_type} \
         /Contents 3 0 R >>\nendobj\n\
         3 0 obj\n<< /Length 30 >>\nstream\n0 0 1 rg 10 10 100 50 re f\nendstream\nendobj\n\
         4 0 obj\n<< /Type /Catalog /Pages 1 0 R >>\nendobj\n\
         trailer\n<< /Root 4 0 R /Size 5 >>\n%%EOF\n"
    )
    .into_bytes()
}

/// How many pages the document has, and the media box of page one where there is one.
fn pages_of(bytes: Vec<u8>) -> (usize, Option<[f32; 4]>) {
    let document = Document::open(bytes).expect("the fixture opens");
    let pages = pdf_model::Pages::new(&document);
    (pages.len(), pages.get(0).map(|page| page.media_box))
}

/// The control: an intact tree yields its one page, and the page is object 2's.
///
/// Object 2 states a `/MediaBox` of its own that no other dictionary here states, so the
/// rectangle is what says *which* dictionary became the page.
#[test]
fn an_intact_node_yields_the_page_beneath_it() {
    let (count, media_box) = pages_of(tree("/Type /Pages /Count 1 /Kids [2 0 R]", "/Type /Page"));
    assert_eq!(count, 1);
    assert_eq!(media_box, Some([0.0, 0.0, 200.0, 100.0]));
}

/// The finding. The same file with `/Kids` deleted — and nothing else — must not draw object 1.
///
/// Table 30 makes the entry required, so a node without it has no children; Table 31 then makes
/// object 2 findable by its own declaration, which is `Pages::new`'s recovery scan. The page is
/// the *same* page: same media box, same content.
#[test]
fn a_node_without_kids_is_not_the_page() {
    let (count, media_box) = pages_of(tree("/Type /Pages /Count 1", "/Type /Page"));
    assert_eq!(count, 1);
    assert_eq!(
        media_box,
        Some([0.0, 0.0, 200.0, 100.0]),
        "object 1 has no /MediaBox, so the default US Letter rectangle here would mean the node \
         itself was drawn as the page"
    );
}

/// And where the scan finds nothing either, the document has no first page and says so.
///
/// The pair is the test above with object 2's `/Type` removed: a file whose tree yields nothing
/// and whose objects declare nothing is a file with no page, which every layer above reports by
/// name. A blank page invented here would be this reader's, not the producer's.
#[test]
fn a_node_without_kids_and_nothing_declaring_a_page_has_no_page() {
    let (count, media_box) = pages_of(tree("/Type /Pages /Count 1", ""));
    assert_eq!(count, 0);
    assert_eq!(media_box, None);
}

/// The rule the leaf walk was written for, unchanged: no `/Kids` and no `/Type` is a leaf.
///
/// This is the pair that stops the fix from being "trust `/Type`". A one-page file whose
/// catalogue points straight at a page object that omits Table 31's required entry still has its
/// page, and it is that dictionary rather than a recovered one.
#[test]
fn a_dictionary_with_neither_kids_nor_a_type_is_still_a_leaf() {
    let (count, media_box) = pages_of(tree(
        "/MediaBox [0 0 300 400] /Resources << >> /Contents 3 0 R",
        "/Type /Page",
    ));
    assert_eq!(count, 1);
    assert_eq!(
        media_box,
        Some([0.0, 0.0, 300.0, 400.0]),
        "object 1 is the leaf the catalogue names, and its own rectangle says so"
    );
}

/// A `/Count` on a node with no `/Kids` does not conjure the pages it claims.
///
/// `Pages::new` takes `/Count` as authoritative to keep opening a large document cheap, which is
/// right for every tree that has one. The pair here is the same root with and without children
/// under a `/Count` of 3: with them the entry is believed, without them the walk settles it.
#[test]
fn a_count_without_kids_is_not_believed() {
    let (with_kids, _) = pages_of(tree("/Type /Pages /Count 3 /Kids [2 0 R]", "/Type /Page"));
    assert_eq!(with_kids, 3, "a stated /Count over a real tree is believed");
    let (without_kids, _) = pages_of(tree("/Type /Pages /Count 3", "/Type /Page"));
    assert_eq!(
        without_kids, 1,
        "with no children the entry describes a subtree the file never wrote"
    );
}

/// An **empty** `/Kids` is not children either, so the `/Count` beside it is not believed.
///
/// The pair above is a root with no `/Kids` at all; this is the root that writes the entry and
/// leaves it empty, which the published Table 30 gave a reader nothing to say about — an array
/// is an array. Errata Collection 3's Issue #271 inserts into the cell that the array's *length
/// shall be at least one*, so `[]` is the same self-contradiction as the absent entry: a node
/// stating its children and stating none of them.
///
/// What it cost was a document reporting three pages and producing not one of them, in silence,
/// while the page its producer wrote sat in the file for the recovery scan to find.
#[test]
fn a_count_over_an_empty_kids_is_not_believed() {
    let (count, media_box) = pages_of(tree("/Type /Pages /Count 3 /Kids []", "/Type /Page"));
    assert_eq!(
        count, 1,
        "an empty array states no children, so /Count describes a subtree the file never wrote"
    );
    assert_eq!(
        media_box,
        Some([0.0, 0.0, 200.0, 100.0]),
        "object 2 declares itself a page and the recovery scan finds it"
    );
}

/// A `/Kids` whose children are **not in the file** is not children either.
///
/// The two tests above are about a `/Kids` the file did not write; this is about one it wrote
/// over objects it did not. The guard on the recovery scan was `count == 0` — `/Count`'s own
/// claim — so a root stating three pages over a child that is not there produced no page, no
/// scan and no report, while `len()` went on saying three. Table 30's NOTE is what settles which
/// of the two wins: the entry "is redundant" because the `Kids` array and its descendants
/// "definitively determines the number of descendant pages", and a node with no reachable
/// descendants has none of them. ADR 0782.
///
/// The pair is with `a_count_over_kids_that_are_not_there_keeps_it_where_nothing_declares_a_page`
/// below: same broken tree, and what differs is whether an object in the file declares itself a
/// page.
#[test]
fn a_count_over_kids_that_are_not_there_is_not_believed() {
    let (count, media_box) = pages_of(tree("/Type /Pages /Count 3 /Kids [9 0 R]", "/Type /Page"));
    assert_eq!(
        count, 1,
        "object 9 is not in the file, so the tree has no descendants and states no three pages"
    );
    assert_eq!(
        media_box,
        Some([0.0, 0.0, 200.0, 100.0]),
        "object 2 declares itself a page and the recovery scan finds it"
    );
}

/// The same tree, with nothing in the file declaring itself a page, keeps the number it states.
///
/// **The asymmetry is the decision, and it is a loudness one.** Table 30's NOTE determines the
/// count "by examining the tree itself using the Kids arrays"; a reader that could not examine it
/// has learnt that the number is *unknown*, not that it is nought. Where the recovery finds
/// pages it has positive evidence and `len()` follows it; where it finds none, `/Count` is the
/// only statement anybody has made, the page is asked for and refused, and the refusal is said —
/// which is louder than a document reporting no pages, because a document with no page has
/// nowhere to put a report at all. `doc/traps/parsers-and-streams.md` trap 5.
#[test]
fn a_count_over_kids_that_are_not_there_keeps_it_where_nothing_declares_a_page() {
    let (count, media_box) = pages_of(tree("/Type /Pages /Count 3 /Kids [9 0 R]", ""));
    assert_eq!(
        count, 3,
        "nothing was examined, so the file's own number stands and each page refuses out loud"
    );
    assert_eq!(media_box, None, "and there is no page to give back");
}

/// A node that is its own child is a tree that reaches no page, and the scan is what finds one.
///
/// The witness is `corpus-cache/tika-issue-tracker/batch1/PDFBOX/PDFBOX-4623-1.pdf`, whose root
/// writes `/Count 1 /Kids [2 0 R]` inside object 2 — so every descent revisits the node it came
/// from and `MAX_TREE_DEPTH` ends the walk — while object 3 states `/Type /Page` and one `Tj` of
/// *Hello World*. `poppler` refuses it out loud (*Syntax Error: Loop in Pages tree*) and draws a
/// 1×1 image, which is agreement about the tree and not about the page.
///
/// It is a *pair* with the control at the top of this file rather than a lone fixture, and the
/// one entry that differs is which object `/Kids` names.
#[test]
fn a_node_that_is_its_own_child_reaches_no_page_and_the_scan_finds_one() {
    let (cycle, media_box) = pages_of(tree("/Type /Pages /Count 1 /Kids [1 0 R]", "/Type /Page"));
    assert_eq!(cycle, 1, "the cycle yields nothing and object 2 is found");
    assert_eq!(
        media_box,
        Some([0.0, 0.0, 200.0, 100.0]),
        "and it is the page the producer wrote, at its own size"
    );
}

/// And an empty-`/Kids` node *inside* a tree does not consume the pages it claims.
///
/// The same erratum one level down, where the price is a page's index rather than a page count:
/// `find_leaf` skips a whole subtree on its `/Count` to keep a lookup in a hundred-thousand-page
/// document cheap, and a childless node claiming one page took one off the walk's countdown — so
/// every page after it answered to the number of the page before. Two pages behind such a node
/// is the smallest tree where that is visible, and the root states no `/Count` so that the walk
/// rather than an entry decides how many pages there are.
#[test]
fn an_empty_kids_node_does_not_consume_the_pages_its_count_claims() {
    let bytes = b"%PDF-1.7\n\
         1 0 obj\n<< /Type /Pages /Kids [6 0 R 2 0 R 5 0 R] >>\nendobj\n\
         6 0 obj\n<< /Type /Pages /Parent 1 0 R /Count 1 /Kids [] >>\nendobj\n\
         2 0 obj\n<< /Type /Page /Parent 1 0 R /MediaBox [0 0 200 100] >>\nendobj\n\
         5 0 obj\n<< /Type /Page /Parent 1 0 R /MediaBox [0 0 300 400] >>\nendobj\n\
         4 0 obj\n<< /Type /Catalog /Pages 1 0 R >>\nendobj\n\
         trailer\n<< /Root 4 0 R /Size 7 >>\n%%EOF\n"
        .to_vec();
    let document = Document::open(bytes).expect("the fixture opens");
    let pages = pdf_model::Pages::new(&document);
    assert_eq!(pages.len(), 2, "object 6 has no children and is no page");
    assert_eq!(
        pages.get(0).map(|page| page.media_box),
        Some([0.0, 0.0, 200.0, 100.0])
    );
    assert_eq!(
        pages.get(1).map(|page| page.media_box),
        Some([0.0, 0.0, 300.0, 400.0]),
        "a skip taken on the empty node's /Count would answer page one here and hide page two"
    );
}

/// A `/Kids` entry naming nothing is not a page, and it does not move the pages after it.
///
/// Table 30 says "[t]he children shall only be page objects or other page tree nodes", so an
/// entry resolving to neither is not a child at all — and §7.3.10 makes a reference to an
/// undefined object resolve to null rather than be an error, which is how a file arrives in this
/// shape. Issue #271 states the same conclusion in the cell, *null entries shall not be present*,
/// which makes stepping over one a recovery from a malformed file rather than a reading of a
/// legal array. **The half worth pinning is the counting**: an entry read as a childless page would
/// consume one of the pages the walk counts down on its way to the index it was asked for, and
/// every page after it would answer to the index of the one before. Two pages, with the dangling
/// entry in front of both, is the smallest tree where that is visible.
///
/// It is here because the walk stopped copying the objects it steps over (ADR 0330): a node held
/// by name has to be *asked* whether it is a dictionary, where resolving one answered by handing
/// over nothing.
#[test]
fn a_kids_entry_that_names_no_node_is_not_a_page() {
    // Two pages of different sizes under a root with no `/Count`, so the tree is walked rather
    // than believed and each page's own rectangle says which page came back.
    let bytes = b"%PDF-1.7\n\
         1 0 obj\n<< /Type /Pages /Kids [9 0 R 2 0 R 5 0 R] >>\nendobj\n\
         2 0 obj\n<< /Type /Page /Parent 1 0 R /MediaBox [0 0 200 100] >>\nendobj\n\
         5 0 obj\n<< /Type /Page /Parent 1 0 R /MediaBox [0 0 300 400] >>\nendobj\n\
         4 0 obj\n<< /Type /Catalog /Pages 1 0 R >>\nendobj\n\
         trailer\n<< /Root 4 0 R /Size 6 >>\n%%EOF\n"
        .to_vec();
    let document = Document::open(bytes).expect("the fixture opens");
    let pages = pdf_model::Pages::new(&document);
    assert_eq!(pages.len(), 2, "object 9 does not exist and is not a page");
    assert_eq!(
        pages.get(0).map(|page| page.media_box),
        Some([0.0, 0.0, 200.0, 100.0])
    );
    assert_eq!(
        pages.get(1).map(|page| page.media_box),
        Some([0.0, 0.0, 300.0, 400.0]),
        "an entry counted as a page would have stopped the walk one page early"
    );
}

/// The corpus's one empty-`/Kids` witness keeps all three of its pages, in order.
///
/// `examples/kidless_node_census` over `doc/pdf.js` and `doc/corpora` finds exactly one document
/// whose tree holds a node with an empty `/Kids`, and it writes `/Count 0` beside it — the value
/// Issue #271's third insertion outlaws in the same breath as the empty array. That zero is why
/// the file reads correctly today: `find_leaf` skips a subtree only on a positive `/Count`, so
/// the node consumed nothing. The pair with the fixture above is the point — the fixture writes
/// the count the erratum forbids and the witness writes the one it forbids differently — and
/// this end of it is what says the change is not an over-correction on a real file.
#[test]
fn the_corpus_witness_with_an_empty_kids_yields_its_pages_in_order() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs/issue8088.pdf");
    let bytes = std::fs::read(&path).unwrap_or_else(|error| {
        panic!(
            "{} is unreadable ({error}): run `git submodule update --init`",
            path.display()
        )
    });
    let document = Document::open(bytes).expect("the witness opens");
    let pages = pdf_model::Pages::new(&document);
    assert_eq!(pages.len(), 3);
    let numbers: Vec<Option<u32>> = (0..3)
        .map(|index| {
            pages
                .get(index)
                .and_then(|page| page.id)
                .map(|id| id.number)
        })
        .collect();
    assert_eq!(
        numbers,
        vec![Some(10), Some(1), Some(5)],
        "the tree's own order: the empty node sits between the root and the two pages under it"
    );
}

/// The witness, from `doc/corpora/format-corpus` — a real file rather than a fixture.
///
/// Skipped where the submodule is not checked out, which is the pattern `contents_entry.rs` and
/// `tests/corpus.rs` use: a checkout without submodules is not a broken build, and no gate in
/// `doc/todo/02` §2 is made to depend on this corpus by its being here.
#[test]
fn the_handbuilt_witness_draws_its_page_rather_than_a_blank_one() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../doc/corpora/format-corpus/pdf-handbuilt-test-corpus/\
         T02-02_005_page-tree-no-kids.pdf",
    );
    let bytes = std::fs::read(&path).unwrap_or_else(|error| {
        panic!(
            "{} is unreadable ({error}): run `git submodule update --init`",
            path.display()
        )
    });
    let document = Document::open(bytes).expect("the witness opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the witness has a page");
    let (content, issues) = page.content_with_report(&document);
    assert_eq!(
        issues,
        Vec::new(),
        "the page's own content stream is intact"
    );
    assert!(
        String::from_utf8_lossy(&content).contains("Hello PDF-world!"),
        "the page found is the one the producer wrote, not the node above it"
    );
}

/// Two nodes that name themselves and each other among their `/Kids` — the `vfs_write` fuzz
/// target's finding (ADR 1496). §7.7.3.2 makes the page tree a tree, so a node met again beneath
/// itself is a cycle and stands for no pages; walked as if it were a subtree, every lookup
/// branched until `MAX_NODES_VISITED` and the count ran to hundreds of thousands of pages, each
/// lookup a million visits — a mount over a two-kilobyte file did not answer in five minutes.
#[test]
fn nodes_that_name_their_own_ancestors_stand_for_no_pages() {
    let bytes = b"%PDF-1.7\n\
         1 0 obj\n<< /Type /Pages /Kids [1 0 R 3 0 R 4 0 R 2 0 R] >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Parent 1 0 R /Kids [1 0 R 2 0 R 5 0 R] >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 1 0 R /MediaBox [0 0 100 100] >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 1 0 R /MediaBox [0 0 200 200] >>\nendobj\n\
         5 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>\nendobj\n\
         6 0 obj\n<< /Type /Catalog /Pages 1 0 R >>\nendobj\n\
         trailer\n<< /Root 6 0 R /Size 7 >>\n%%EOF\n"
        .to_vec();
    let document = Document::open(bytes).expect("the fixture opens");
    // The claim is the count: a cycle walked as a subtree branches until the visit bound and
    // stands for hundreds of thousands of pages, which the first assertion reads directly. No
    // clock is asked, because a count does not move with a loaded machine (ADR 5070).
    let pages = pdf_model::Pages::new(&document);
    assert_eq!(pages.len(), 3, "objects 3, 4 and 5, each once");
    let sizes: Vec<_> = (0..pages.len())
        .map(|index| pages.get(index).map(|page| page.media_box[2]))
        .collect();
    assert_eq!(sizes, [Some(100.0), Some(200.0), Some(300.0)]);
}

/// Whether the pages came from a scan, and how many, for one document.
fn found_by_scanning(bytes: Vec<u8>) -> Option<usize> {
    let document = Document::open(bytes).expect("the fixture opens");
    pdf_model::Pages::new(&document).found_by_scanning()
}

/// The control for the four below: a tree that yields its page is not a scan's.
///
/// `Pages::found_by_scanning` is the recovery's statement to a host (ADR 1533), and a statement
/// made of every document would say nothing about any of them.
#[test]
fn a_tree_that_yields_its_page_is_not_said_to_be_a_scan() {
    assert_eq!(
        found_by_scanning(tree("/Type /Pages /Count 1 /Kids [2 0 R]", "/Type /Page")),
        None
    );
}

/// A `/Kids` naming an object the file does not define: §7.3.10 makes the child the null object,
/// the tree yields nothing, and object 2's own declaration is what the page is found by.
#[test]
fn a_kids_entry_naming_nothing_is_a_scan_and_says_how_many_it_found() {
    assert_eq!(
        found_by_scanning(tree("/Type /Pages /Count 1 /Kids [9 0 R]", "/Type /Page")),
        Some(1)
    );
}

/// A catalogue with no `/Pages`, which §7.7.2's Table 29 makes required: there is no tree to walk
/// at all, and the page is found and drawn at its own size by the scan.
#[test]
fn a_catalogue_without_pages_is_a_scan_and_draws_the_page_it_found() {
    let bytes = b"%PDF-1.7\n\
         2 0 obj\n<< /Type /Page /MediaBox [0 0 200 100] /Contents 3 0 R >>\nendobj\n\
         3 0 obj\n<< /Length 30 >>\nstream\n0 0 1 rg 10 10 100 50 re f\nendstream\nendobj\n\
         4 0 obj\n<< /Type /Catalog >>\nendobj\n\
         trailer\n<< /Root 4 0 R /Size 5 >>\n%%EOF\n"
        .to_vec();
    let document = Document::open(bytes).expect("the fixture opens");
    let pages = pdf_model::Pages::new(&document);
    assert_eq!(pages.found_by_scanning(), Some(1));
    let page = pages.get(0).expect("object 2 declares itself a page");
    assert_eq!(Some(page.media_box), Some([0.0, 0.0, 200.0, 100.0]));
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        !interpretation.display_list.commands().is_empty(),
        "the producer's rectangle is drawn"
    );
    assert!(
        interpretation.is_complete(),
        "every mark on the page is the file's, so the page itself reports nothing: \
         {:?}",
        interpretation.unsupported
    );
}

/// A trailer whose `/Root` names an object the file does not hold, in a file with no catalogue
/// either: §7.5.5's Table 15 entrance leads nowhere, the rebuild finds no `/Type /Catalog` to
/// enter by, and the page is still found by its own declaration.
#[test]
fn a_root_naming_nothing_over_a_file_with_no_catalogue_is_a_scan() {
    let bytes = b"%PDF-1.7\n\
         2 0 obj\n<< /Type /Page /MediaBox [0 0 200 100] /Contents 3 0 R >>\nendobj\n\
         3 0 obj\n<< /Length 30 >>\nstream\n0 0 1 rg 10 10 100 50 re f\nendstream\nendobj\n\
         trailer\n<< /Root 9 0 R /Size 10 >>\n%%EOF\n"
        .to_vec();
    let document = Document::open(bytes).expect("the fixture opens");
    let pages = pdf_model::Pages::new(&document);
    assert_eq!(pages.found_by_scanning(), Some(1));
    assert_eq!(
        pages.get(0).map(|page| page.media_box),
        Some([0.0, 0.0, 200.0, 100.0])
    );
}

/// Two pages found with no tree to order them come back in ascending object number — the
/// documented choice ADR 0097 made, which is why the count is said out loud rather than shown
/// as if a tree had stated it.
#[test]
fn pages_found_by_scanning_are_in_object_number_order_and_counted() {
    let bytes = b"%PDF-1.7\n\
         5 0 obj\n<< /Type /Page /MediaBox [0 0 300 400] >>\nendobj\n\
         2 0 obj\n<< /Type /Page /MediaBox [0 0 200 100] >>\nendobj\n\
         4 0 obj\n<< /Type /Catalog >>\nendobj\n\
         trailer\n<< /Root 4 0 R /Size 6 >>\n%%EOF\n"
        .to_vec();
    let document = Document::open(bytes).expect("the fixture opens");
    let pages = pdf_model::Pages::new(&document);
    assert_eq!(pages.found_by_scanning(), Some(2));
    let widths: Vec<_> = (0..pages.len())
        .map(|index| pages.get(index).map(|page| page.media_box[2]))
        .collect();
    assert_eq!(
        widths,
        [Some(200.0), Some(300.0)],
        "object 2 before object 5, whatever order the bytes are in"
    );
}

/// Each page's object and width, through the lookups and through [`pdf_model::Pages::every`].
///
/// Where every `/Count` is true the walk's leaves are the lookups' answer (ADR 1953, ADR 5847), so
/// the assertion is equality, page for page.
fn both_ways(bytes: Vec<u8>) -> Vec<Option<(Option<pdf_syntax::ObjectId>, f32)>> {
    let document = Document::open(bytes).expect("the fixture opens");
    let pages = pdf_model::Pages::new(&document);
    let looked_up: Vec<_> = (0..pages.len())
        .map(|index| pages.get(index).map(|page| (page.id, page.media_box[2])))
        .collect();
    let walked: Vec<_> = pages
        .every()
        .into_iter()
        .map(|page| page.map(|page| (page.id, page.media_box[2])))
        .collect();
    assert_eq!(
        walked, looked_up,
        "one walk answers what the lookups answer"
    );
    walked
}

/// A two-level tree whose every `/Count` is true: the walk's own route, in the tree's order, with
/// the width the intermediate node passes down (§7.7.3.4) on the pages that state none.
#[test]
fn every_page_in_one_walk_is_every_page_looked_up() {
    let bytes = b"%PDF-1.7\n\
         1 0 obj\n<< /Type /Pages /Count 3 /Kids [2 0 R 7 0 R] >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Parent 1 0 R /Count 2 /MediaBox [0 0 150 150] /Kids [3 0 R 5 0 R] >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R >>\nendobj\n\
         5 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] >>\nendobj\n\
         7 0 obj\n<< /Type /Page /Parent 1 0 R /MediaBox [0 0 200 100] >>\nendobj\n\
         4 0 obj\n<< /Type /Catalog /Pages 1 0 R >>\nendobj\n\
         trailer\n<< /Root 4 0 R /Size 8 >>\n%%EOF\n"
        .to_vec();
    let widths: Vec<Option<f32>> = both_ways(bytes)
        .into_iter()
        .map(|page| page.map(|(_, width)| width))
        .collect();
    assert_eq!(widths, [Some(150.0), Some(300.0), Some(200.0)]);
}

/// A `/Count` that is false: ISO 32000-2 Table 30 calls `/Count` redundant and the `/Kids` arrays
/// what "definitively determines the number of descendant pages", so `every` answers the pages
/// the arrays hold, in their order, where the lookups skip by the false count (ADR 5847).
#[test]
fn a_false_count_beneath_the_root_is_answered_by_the_kids() {
    let bytes = b"%PDF-1.7\n\
         1 0 obj\n<< /Type /Pages /Count 3 /Kids [2 0 R 7 0 R] >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Parent 1 0 R /Count 1 /Kids [3 0 R 5 0 R] >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>\nendobj\n\
         5 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] >>\nendobj\n\
         7 0 obj\n<< /Type /Page /Parent 1 0 R /MediaBox [0 0 200 100] >>\nendobj\n\
         4 0 obj\n<< /Type /Catalog /Pages 1 0 R >>\nendobj\n\
         trailer\n<< /Root 4 0 R /Size 8 >>\n%%EOF\n"
        .to_vec();
    let document = Document::open(bytes).expect("the fixture opens");
    let widths: Vec<Option<f32>> = pdf_model::Pages::new(&document)
        .every()
        .into_iter()
        .map(|page| page.map(|page| page.media_box[2]))
        .collect();
    assert_eq!(
        widths,
        [Some(100.0), Some(300.0), Some(200.0)],
        "object 2's two kids, then object 7"
    );
}

/// 2497-D10: a root `/Count` of 2^20 over 16 384 empty nodes, one node whose `/Count` is false and
/// one page is answered by one walk and sized by the page it finds: no answer padded to the
/// root's count, and no lookup per index it states, which was 2^20 lookups of 2^14 nodes each
/// (ADR 5847).
#[test]
fn a_root_count_far_past_its_pages_sizes_nothing() {
    const EMPTY: usize = 1 << 14;
    use std::fmt::Write as _;
    let mut body = String::from("%PDF-1.7\n");
    let mut kids: Vec<String> = (0..EMPTY).map(|at| format!("{} 0 R", at + 10)).collect();
    kids.push("2 0 R".to_owned());
    write!(
        body,
        "1 0 obj\n<< /Type /Pages /Count 1048576 /MediaBox [0 0 100 100] /Kids [{}] >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Parent 1 0 R /Count 5 /Kids [3 0 R] >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R >>\nendobj\n",
        kids.join(" ")
    )
    .expect("writing to a String cannot fail");
    for at in 0..EMPTY {
        write!(
            body,
            "{} 0 obj\n<< /Type /Pages /Parent 1 0 R /Count 0 /Kids [] >>\nendobj\n",
            at + 10
        )
        .expect("writing to a String cannot fail");
    }
    write!(
        body,
        "4 0 obj\n<< /Type /Catalog /Pages 1 0 R >>\nendobj\n\
         trailer\n<< /Root 4 0 R /Size {} >>\n%%EOF\n",
        EMPTY + 10
    )
    .expect("writing to a String cannot fail");
    let document = Document::open(body.into_bytes()).expect("the fixture opens");
    let started = std::time::Instant::now();
    let pages = pdf_model::Pages::new(&document).every();
    let elapsed = started.elapsed();
    assert_eq!(pages.len(), 1, "one entry for the one page the tree holds");
    assert_eq!(
        pages
            .first()
            .and_then(Option::as_ref)
            .and_then(|page| page.id)
            .map(|id| id.number),
        Some(3)
    );
    assert!(
        elapsed < std::time::Duration::from_secs(5),
        "one walk, not one per stated index: {elapsed:?}"
    );
}

/// Ten thousand pages in one `/Kids` array — Isartor's `6-1-12-t01-fail-a.pdf`'s shape — come
/// back from one walk, where asking for each by index reads the array from its start each time.
/// The bound is generous for a `dev` build; the lookups took 27 s over this shape in `release`.
#[test]
fn a_wide_kids_array_is_walked_once() {
    const PAGES: usize = 10_000;
    use std::fmt::Write as _;
    let mut body = String::from("%PDF-1.7\n");
    let kids: Vec<String> = (0..PAGES).map(|at| format!("{} 0 R", at + 10)).collect();
    write!(
        body,
        "1 0 obj\n<< /Type /Pages /Count {PAGES} /MediaBox [0 0 100 100] /Kids [{}] >>\nendobj\n",
        kids.join(" ")
    )
    .expect("writing to a String cannot fail");
    for at in 0..PAGES {
        write!(
            body,
            "{} 0 obj\n<< /Type /Page /Parent 1 0 R >>\nendobj\n",
            at + 10
        )
        .expect("writing to a String cannot fail");
    }
    body.push_str(
        "4 0 obj\n<< /Type /Catalog /Pages 1 0 R >>\nendobj\n\
         trailer\n<< /Root 4 0 R /Size 10010 >>\n%%EOF\n",
    );
    let document = Document::open(body.into_bytes()).expect("the fixture opens");
    let started = std::time::Instant::now();
    let pages = pdf_model::Pages::new(&document).every();
    let elapsed = started.elapsed();
    assert_eq!(pages.iter().flatten().count(), PAGES);
    assert_eq!(
        pages
            .last()
            .and_then(|page| page.as_ref())
            .and_then(|page| page.id)
            .map(|id| id.number),
        Some(10_009)
    );
    assert!(
        elapsed < std::time::Duration::from_secs(5),
        "one walk, not one per page: {elapsed:?}"
    );
}

/// The two shapes above whose lookups step over something — the empty node and the cycle —
/// agree too.
#[test]
fn the_walk_steps_over_what_the_lookups_step_over() {
    let empty = b"%PDF-1.7\n\
         1 0 obj\n<< /Type /Pages /Kids [6 0 R 2 0 R 5 0 R] >>\nendobj\n\
         6 0 obj\n<< /Type /Pages /Parent 1 0 R /Count 1 /Kids [] >>\nendobj\n\
         2 0 obj\n<< /Type /Page /Parent 1 0 R /MediaBox [0 0 200 100] >>\nendobj\n\
         5 0 obj\n<< /Type /Page /Parent 1 0 R /MediaBox [0 0 300 400] >>\nendobj\n\
         4 0 obj\n<< /Type /Catalog /Pages 1 0 R >>\nendobj\n\
         trailer\n<< /Root 4 0 R /Size 7 >>\n%%EOF\n"
        .to_vec();
    assert_eq!(both_ways(empty).len(), 2);
    let cycle = b"%PDF-1.7\n\
         1 0 obj\n<< /Type /Pages /Kids [1 0 R 3 0 R 4 0 R 2 0 R] >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Parent 1 0 R /Kids [1 0 R 2 0 R 5 0 R] >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 1 0 R /MediaBox [0 0 100 100] >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 1 0 R /MediaBox [0 0 200 200] >>\nendobj\n\
         5 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>\nendobj\n\
         6 0 obj\n<< /Type /Catalog /Pages 1 0 R >>\nendobj\n\
         trailer\n<< /Root 6 0 R /Size 7 >>\n%%EOF\n"
        .to_vec();
    assert_eq!(both_ways(cycle).len(), 3);
}

/// A tree of pages told apart by their widths, `nodes` being its page tree nodes.
///
/// Pages 11 to 13 are 100, 200 and 300 wide.
fn widths_of(nodes: &str) -> (Document, Vec<Option<f32>>) {
    let bytes = format!(
        "%PDF-1.7\n{nodes}\
         11 0 obj\n<< /Type /Page /MediaBox [0 0 100 50] >>\nendobj\n\
         12 0 obj\n<< /Type /Page /MediaBox [0 0 200 50] >>\nendobj\n\
         13 0 obj\n<< /Type /Page /MediaBox [0 0 300 50] >>\nendobj\n\
         4 0 obj\n<< /Type /Catalog /Pages 1 0 R >>\nendobj\n\
         trailer\n<< /Root 4 0 R /Size 14 >>\n%%EOF\n"
    );
    let document = Document::open(bytes.into_bytes()).expect("the fixture opens");
    let widths = {
        let pages = pdf_model::Pages::new(&document);
        (0..pages.len())
            .map(|index| pages.get(index).map(|page| page.media_box[2]))
            .collect()
    };
    (document, widths)
}

/// Whether the document says a `/Count` of its tree was not used.
fn says_the_count_is_unusable(document: &Document) -> bool {
    document
        .repairs()
        .iter()
        .any(|repair| repair.class.name == "model/page-count-unusable")
}

/// **A `/Count` below the number of the node's own children is not the document's length.**
///
/// ISO 32000-2 Table 30: the `Kids` array and its descendants are what "definitively determines
/// the number of descendant pages", and three children cannot have two pages among them. The entry
/// is believed without a walk wherever nothing beside it says otherwise.
#[test]
fn a_count_below_the_number_of_children_does_not_hide_the_last_page() {
    let (document, widths) =
        widths_of("1 0 obj\n<< /Type /Pages /Count 2 /Kids [11 0 R 12 0 R 13 0 R] >>\nendobj\n");
    assert_eq!(widths, [Some(100.0), Some(200.0), Some(300.0)]);
    assert!(says_the_count_is_unusable(&document));

    let (document, widths) =
        widths_of("1 0 obj\n<< /Type /Pages /Count 3 /Kids [11 0 R 12 0 R 13 0 R] >>\nendobj\n");
    assert_eq!(widths, [Some(100.0), Some(200.0), Some(300.0)]);
    assert!(!says_the_count_is_unusable(&document), "the control");

    // Two pages and a name of nothing: the entry is right and the array is what is damaged.
    let (document, widths) =
        widths_of("1 0 obj\n<< /Type /Pages /Count 2 /Kids [11 0 R 9 0 R 13 0 R] >>\nendobj\n");
    assert_eq!(widths, [Some(100.0), Some(300.0)]);
    assert!(!says_the_count_is_unusable(&document));
}

/// The same one level down, where the price is the second page and every later page's number.
#[test]
fn a_subtree_that_states_too_few_pages_is_not_stepped_over_by_its_count() {
    let under = |root: &str| {
        widths_of(&format!(
            "1 0 obj\n<< /Type /Pages /Count {root} /Kids [2 0 R 13 0 R] >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Parent 1 0 R /Count 1 /Kids [11 0 R 12 0 R] >>\nendobj\n"
        ))
    };
    // The root right, and the root made of the same wrong number.
    for root in ["3", "2"] {
        let (document, widths) = under(root);
        assert_eq!(
            widths,
            [Some(100.0), Some(200.0), Some(300.0)],
            "/Count {root}"
        );
        assert!(says_the_count_is_unusable(&document), "/Count {root}");
    }
}
