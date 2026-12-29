//! `split`: RFC 0002 section 6.1's verb over its section 10's serializer, held to the clauses it writes against.
//!
//! The committed documents are the population — every checkout has them once
//! the `doc/specs` submodule is checked out — and each test states one property of a piece:
//! §7.7.3.4's inheritance flattened onto the page, the producer's content stream carried byte
//! for byte, a reference out of the piece written as §7.3.10's null and reported,
//! determinism, and the page drawn bit-identically to the source's (RFC 0002 section 9 layer 3).
//!
//! `qpdf --check`, where it is installed, is **evidence about the reading and never its
//! definition** (principle 5): what it says about a file this program wrote raises or lowers
//! confidence that the writer-side clauses were read right, and a disagreement is a question
//! for the standard.

#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::print_stderr,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly, and a \
              skipped test says so"
)]

mod support;

use std::collections::BTreeSet;
use std::fmt::Write as _;

use pdf_model::Pages;
use pdf_model::destination::Destination;
use pdf_model::outline::Outline;
use pdf_model::page_label::PageLabels;
use pdf_model::retrieval::sections;
use pdf_syntax::{Document, Limits, Object};
use pdf_transform::range::Selection;
use pdf_transform::render::{ImageFormat, RenderPlan, Sizing};
use pdf_transform::split::{Pieces, SplitPlan};
use pdf_transform::{Budget, MemorySinks, Origin, Plan, Policy, Refusal, Report, Source, apply};

use support::committed;

/// Splits `bytes`, answering the report and every piece by name.
fn split(bytes: &[u8], pages: &str, pieces: Pieces) -> (Report, Vec<(String, Vec<u8>)>) {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Split(SplitPlan {
            source: 0,
            pages: pages.parse::<Selection>().expect("a selection"),
            pieces,
            names: "piece-%d.pdf".parse().expect("a pattern"),
        }),
        &[Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the split applies");
    (report, sinks.into_outputs())
}

/// One named output of a split, by the name the pattern gave it.
///
/// **By name, never by position.** `split` writes its pieces across rayon and [`MemorySinks`]
/// keeps them "in the order they were opened", which is thread order; three of these tests
/// indexed the vector instead and one of them failed on a run where the second piece finished
/// first — a test of the scheduler wearing a gate's name (trap 30).
fn piece(outputs: &[(String, Vec<u8>)], name: &str) -> Vec<u8> {
    outputs
        .iter()
        .find(|(written, _)| written == name)
        .map_or_else(
            || panic!("no piece named {name}: {:?}", names(outputs)),
            |(_, bytes)| bytes.clone(),
        )
}

/// Every output's name, for a failure to print.
fn names(outputs: &[(String, Vec<u8>)]) -> Vec<String> {
    outputs.iter().map(|(name, _)| name.clone()).collect()
}

/// Page 1 of `bytes` as a PPM, or `None` where nothing was drawn.
fn draw(bytes: &[u8]) -> Option<Vec<u8>> {
    let sinks = MemorySinks::new();
    apply(
        &Plan::Render(RenderPlan {
            source: 0,
            pages: "1".parse::<Selection>().expect("a selection"),
            size: Sizing::Dpi(72.0),
            format: ImageFormat::Ppm,
            page_box: None,
            annotations: true,
            names: "page.ppm".parse().expect("a pattern"),
            strips: None,
        }),
        &[Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .ok()?;
    let mut outputs = sinks.into_outputs();
    (!outputs.is_empty()).then(|| outputs.remove(0).1)
}

/// Every page becomes a file, each holding exactly the page it names.
#[test]
fn a_document_becomes_one_file_per_page_and_each_holds_its_own() {
    let bytes = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    let source = Document::open_with_limits(bytes.clone(), Limits::DEFAULT).expect("it opens");
    let count = Pages::new(&source).len();
    assert!(count >= 1, "the fixture has pages");

    let (report, outputs) = split(&bytes, "1-end", Pieces::EachPage);
    assert_eq!(outputs.len(), count, "one file per page");
    assert_eq!(report.outputs.len(), count);
    assert!(report.refused.is_empty(), "{:?}", report.refused);

    for (ordinal, output) in report.outputs.iter().enumerate() {
        let name = format!("piece-{}.pdf", ordinal.saturating_add(1));
        let read = Document::open_with_limits(piece(&outputs, &name), Limits::DEFAULT)
            .unwrap_or_else(|error| panic!("{name}: does not open: {error}"));
        assert_eq!(Pages::new(&read).len(), 1, "{name}: one page");
        let origin = &output.origin;
        assert!(
            matches!(
                origin,
                Origin::Piece { first_page, pages, .. }
                    if *first_page == ordinal + 1 && *pages == 1
            ),
            "{name}: {origin:?}"
        );
    }
}

/// ISO 32000-2 §7.7.3.4's four inheritable attributes are written onto the emitted page.
///
/// > If such an attribute is omitted from a page object, its value shall be inherited from an
/// > ancestor node in the page tree.
///
/// The ancestors are not in the piece, so an attribute one of them carried has to be on the
/// page or the piece has lost it — and a `/MediaBox` lost is a page whose size is a reader's
/// guess. What is asserted is the *result*: the piece's page states its own media box, and it
/// is the one the source's page inherited.
#[test]
fn the_inheritable_attributes_are_flattened_onto_every_piece() {
    let bytes = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    let source = Document::open_with_limits(bytes.clone(), Limits::DEFAULT).expect("it opens");
    let before = Pages::new(&source).get(0).expect("page 1").media_box;

    let (_, outputs) = split(&bytes, "1", Pieces::EachPage);
    let piece = &outputs[0].1;
    let read = Document::open_with_limits(piece.clone(), Limits::DEFAULT).expect("it opens");
    let page = Pages::new(&read).get(0).expect("page 1");
    // The comparison is exact on purpose and the values are not computed: both sides read the
    // same four numbers out of the same `/MediaBox` array, so a difference is a lost or
    // rewritten entry rather than an arithmetic one.
    {
        assert_eq!(page.media_box, before, "the media box came across");
    }
    assert!(
        page.dict.get("MediaBox").is_some(),
        "and it is on the page itself, since no ancestor of it is in the piece"
    );
    assert!(
        page.dict.get("Resources").is_some(),
        "§7.7.3.4's /Resources likewise"
    );
    assert_eq!(
        page.dict.get("Parent").and_then(Object::as_reference),
        Some(pdf_syntax::ObjectId::new(2, 0)),
        "Table 30's /Parent names the piece's own tree, which takes the second number"
    );
}

/// RFC 0002 section 11.1: "every content stream in their output is a producer's, carried byte for
/// byte". The comparison is of the *encoded* bytes, because a re-encoded stream would pass a
/// comparison of decoded ones.
#[test]
fn the_producers_content_stream_crosses_byte_for_byte() {
    let bytes = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    let source = Document::open_with_limits(bytes.clone(), Limits::DEFAULT).expect("it opens");
    let before = encoded_contents(&source).expect("page 1 states contents");

    let (_, outputs) = split(&bytes, "1", Pieces::EachPage);
    let read = Document::open_with_limits(outputs[0].1.clone(), Limits::DEFAULT).expect("it opens");
    let after = encoded_contents(&read).expect("the piece states contents");
    assert_eq!(before, after, "the stream was re-encoded on the way out");
}

/// Page 1's `/Contents` as the file holds it, encoded.
fn encoded_contents(document: &Document) -> Option<Vec<u8>> {
    let page = Pages::new(document).get(0)?;
    let mut out = Vec::new();
    match document.get_key(&page.dict, "Contents") {
        Object::Stream(stream) => out.extend_from_slice(&stream.data),
        Object::Array(items) => {
            for item in items.iter() {
                if let Some(stream) = document.resolve(item).as_stream() {
                    out.extend_from_slice(&stream.data);
                }
            }
        }
        _ => return None,
    }
    Some(out)
}

/// RFC 0002 section 9's layer 3, and the load-bearing one: the piece's page draws as the source's did.
#[test]
fn a_piece_draws_bit_identically_to_the_page_it_came_from() {
    let bytes = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    let (_, outputs) = split(&bytes, "1", Pieces::EachPage);
    let before = draw(&bytes).expect("the source page draws");
    let after = draw(&outputs[0].1).expect("the piece draws");
    assert_eq!(
        before, after,
        "the same content stream, resources and boxes shall mark the same pixels"
    );
}

/// RFC 0002 section 9's first layer: same source, same plan, same bytes, with no flag needed.
#[test]
fn the_same_split_twice_writes_the_same_bytes() {
    let bytes = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    let (_, once) = split(&bytes, "1", Pieces::EachPage);
    let (_, twice) = split(&bytes, "1", Pieces::EachPage);
    assert_eq!(once, twice);
}

/// `--pages 1-2,3` writes one file per comma-separated group, and `--every n` writes chunks.
#[test]
fn the_cuts_are_where_the_grammar_and_the_flag_say_they_are() {
    let bytes = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    let source = Document::open_with_limits(bytes.clone(), Limits::DEFAULT).expect("it opens");
    let count = Pages::new(&source).len();
    assert!(
        count >= 3,
        "the fixture has {count} pages and this needs three"
    );
    let (_, groups) = split(&bytes, "1-2,3", Pieces::Groups);
    assert_eq!(groups.len(), 2, "one piece per comma-separated group");
    let first =
        Document::open_with_limits(piece(&groups, "piece-1.pdf"), Limits::DEFAULT).expect("opens");
    assert_eq!(Pages::new(&first).len(), 2);
    let second =
        Document::open_with_limits(piece(&groups, "piece-2.pdf"), Limits::DEFAULT).expect("opens");
    assert_eq!(Pages::new(&second).len(), 1);

    let (_, chunks) = split(&bytes, "1-3", Pieces::Every(2));
    assert_eq!(chunks.len(), 2, "three pages in twos is two pieces");
    let last =
        Document::open_with_limits(piece(&chunks, "piece-2.pdf"), Limits::DEFAULT).expect("opens");
    assert_eq!(
        Pages::new(&last).len(),
        1,
        "the last piece is the remainder"
    );
}

/// The document-level constructs a piece does not carry are named in a warning, never dropped
/// in silence — trap 5, and RFC 0002 section 6.1's "not silently".
///
/// `/Outlines`, `/Names`, `/Dests` and `/PageLabels` are not on this list and have their own tests
/// below (ADR 0862); what stays here is what `split` still leaves behind.
#[test]
fn what_a_piece_does_not_carry_is_named() {
    let bytes = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    let source = Document::open_with_limits(bytes.clone(), Limits::DEFAULT).expect("it opens");
    let catalog = source.catalog().expect("a catalog");
    let stated: Vec<&str> = ["Threads", "Collection", "Perms"]
        .into_iter()
        .filter(|key| catalog.get(key).is_some())
        .collect();
    let (report, _) = split(&bytes, "1", Pieces::EachPage);
    if stated.is_empty() {
        eprintln!("skipped: the fixture states none of the constructs a piece leaves behind");
        return;
    }
    let said: String = report
        .warnings
        .iter()
        .map(|warning| warning.detail.clone())
        .collect::<Vec<_>>()
        .join(" ");
    for key in stated {
        assert!(
            said.contains(key),
            "the report does not name /{key}: {said:?}"
        );
    }
}

/// §12.4.2: a piece's labels are the labels its pages had, keyed by the *piece's* own indices.
///
/// The clause makes a page index "the page's relative position within the document" and requires
/// the number tree to "include a value for page index 0", so a piece that carried the source's
/// tree unchanged would state one with no value for its own first page. What is asserted is the
/// property that follows: page *k* of the piece is labelled what the source page it came from
/// was labelled.
#[test]
fn a_pieces_page_labels_are_its_own_indices_and_its_sources_labels() {
    let bytes = std::fs::read(committed("PDF20_AN002-AF.pdf")).expect("a committed document");
    let source = Document::open_with_limits(bytes.clone(), Limits::DEFAULT).expect("it opens");
    let before = PageLabels::read(&source);
    assert!(!before.is_empty(), "the fixture states no §12.4.2 labels");
    let (_, outputs) = split(&bytes, "4-6", Pieces::Groups);
    let read =
        Document::open_with_limits(piece(&outputs, "piece-1.pdf"), Limits::DEFAULT).expect("opens");
    let after = PageLabels::read(&read);
    assert!(
        !after.is_empty(),
        "the source labels its pages and the piece labels none"
    );
    for (position, index) in (3..6_usize).enumerate() {
        assert_eq!(
            after.label(position),
            before.label(index),
            "piece page {position} came from source page {index}"
        );
    }
}

/// §12.3.3: the piece's outline is the subset that reaches its pages, and every item in it
/// resolves to a page the piece holds.
///
/// The strong half is the second clause of that sentence: an outline carried whole would name
/// pages the piece does not have, and Table 151's hierarchy would still read as valid. What
/// discriminates is asking the *output* where its items go.
#[test]
fn a_pieces_outline_resolves_only_to_pages_the_piece_holds() {
    let bytes = std::fs::read(committed("PDF20_AN002-AF.pdf")).expect("a committed document");
    let source = Document::open_with_limits(bytes.clone(), Limits::DEFAULT).expect("it opens");
    let pages = Pages::new(&source);
    assert!(
        !Outline::read(&source, &pages).is_empty(),
        "the fixture states no §12.3.3 outline"
    );
    let (_, outputs) = split(&bytes, "5-7", Pieces::Groups);
    let read =
        Document::open_with_limits(piece(&outputs, "piece-1.pdf"), Limits::DEFAULT).expect("opens");
    let held = Pages::new(&read);
    assert_eq!(held.len(), 3);
    let outline = Outline::read(&read, &held);
    assert!(
        !outline.is_empty(),
        "three pages of a document with an outline and the piece carries none"
    );
    let carried = sections(&read, &held, &outline);
    assert!(
        !carried.is_empty(),
        "the piece states an outline whose items resolve nowhere"
    );
    for section in &carried {
        assert!(
            section.first_page < held.len(),
            "{:?} resolves to page {} of a {}-page piece",
            section.title,
            section.first_page,
            held.len()
        );
    }
    // Table 151: "The parent of a top-level item shall be the outline dictionary itself", and
    // `/Prev` is "( Required for all but the first item at each level )" — so the first item of
    // the rebuilt chain states none.
    let catalog = read.catalog().expect("a catalog");
    let root = read.get_key(&catalog, "Outlines");
    let root = root.as_dict().expect("an outline dictionary");
    let first = root
        .get("First")
        .and_then(Object::as_reference)
        .expect("/First");
    let item = read.get(first);
    let item = item.as_dict().expect("an outline item");
    assert!(
        item.get("Prev").is_none(),
        "the chain's first item states /Prev"
    );
    assert_eq!(
        item.get("Parent").and_then(Object::as_reference),
        catalog.get("Outlines").and_then(Object::as_reference),
        "a top-level item's /Parent is the outline dictionary itself"
    );
}

/// §12.3.2.4: the named destinations a piece keeps are the ones that resolve inside it.
///
/// A name is not an indirect reference, so §7.3.10's null cannot stand in for one that names a
/// page the piece does not hold — which is why the entry is dropped rather than carried.
#[test]
fn a_pieces_named_destinations_all_resolve_inside_it() {
    let bytes = std::fs::read(committed("Well-Tagged-PDF-WTPDF-1.0.pdf")).expect("committed");
    let source = Document::open_with_limits(bytes.clone(), Limits::DEFAULT).expect("it opens");
    let catalog = source.catalog().expect("a catalog");
    let names = source.get_key(&catalog, "Names");
    let stated = names
        .as_dict()
        .map(|names| source.get_key(names, "Dests"))
        .and_then(|root| {
            root.as_dict()
                .map(|root| pdf_syntax::tree::name_entries(root, &|o| source.resolve(o)).len())
        })
        .unwrap_or_default();
    assert!(stated > 0, "the fixture states no §12.3.2.4 name tree");
    let (_, outputs) = split(&bytes, "6-12", Pieces::Groups);
    let read =
        Document::open_with_limits(piece(&outputs, "piece-1.pdf"), Limits::DEFAULT).expect("opens");
    let held = Pages::new(&read);
    let catalog = read.catalog().expect("a catalog");
    let names = read.get_key(&catalog, "Names");
    let names = names.as_dict().expect("the piece states a name dictionary");
    let root = read.get_key(names, "Dests");
    let root = root.as_dict().expect("the piece states a /Dests tree");
    let kept = pdf_syntax::tree::name_entries(root, &|o| read.resolve(o));
    assert!(!kept.is_empty(), "seven pages and not one destination kept");
    assert!(
        kept.len() < stated,
        "a seven-page piece of a {}-page document kept all {stated} destinations",
        Pages::new(&source).len()
    );
    for (key, value) in &kept {
        let landed = Destination::read(&read, value)
            .and_then(|destination| destination.page_index(&read, &held));
        assert!(
            landed.is_some_and(|index| index < held.len()),
            "{:?} resolves to {landed:?} in a {}-page piece",
            String::from_utf8_lossy(key),
            held.len()
        );
    }
}

/// RFC 0002 section 6.1's `--at-bookmarks`: a piece begins where an outline item at the stated
/// depth or shallower lands, and the pieces cover the selection exactly once.
#[test]
fn at_bookmarks_cuts_where_the_outline_lands_and_loses_no_page() {
    let bytes = std::fs::read(committed("PDF20_AN002-AF.pdf")).expect("a committed document");
    let source = Document::open_with_limits(bytes.clone(), Limits::DEFAULT).expect("it opens");
    let pages = Pages::new(&source);
    let outline = Outline::read(&source, &pages);
    let marks: BTreeSet<usize> = sections(&source, &pages, &outline)
        .into_iter()
        .filter(|section| section.depth == 0)
        .map(|section| section.first_page)
        .collect();
    assert!(
        marks.len() >= 2,
        "the fixture's outline names fewer than two pages at level 1"
    );
    let (report, outputs) = split(&bytes, "1-end", Pieces::AtBookmarks(1));
    // One piece per mark, plus a leading one where the first mark is not the first page.
    let expected = marks.len() + usize::from(!marks.contains(&0));
    assert_eq!(outputs.len(), expected, "{:?}", names(&outputs));

    let mut covered = Vec::new();
    for output in &report.outputs {
        let Origin::Piece {
            first_page, pages, ..
        } = output.origin
        else {
            panic!("a split writes pieces");
        };
        covered.extend(first_page..first_page + pages);
    }
    covered.sort_unstable();
    assert_eq!(
        covered,
        (1..=Pages::new(&source).len()).collect::<Vec<_>>(),
        "the pieces cover every page exactly once"
    );

    // Every piece but the first begins on a marked page.
    let mut starts: Vec<usize> = report
        .outputs
        .iter()
        .filter_map(|output| match output.origin {
            Origin::Piece { first_page, .. } => Some(first_page - 1),
            _ => None,
        })
        .collect();
    starts.sort_unstable();
    for start in starts.iter().skip(usize::from(!marks.contains(&0))) {
        assert!(
            marks.contains(start),
            "a piece begins on unmarked page {start}"
        );
    }
}

/// `--at-bookmarks` on a document whose outline names no page is refused by name, never answered
/// with one piece that cut nowhere.
#[test]
fn at_bookmarks_without_an_outline_is_refused_by_name() {
    let sinks = MemorySinks::new();
    let empty = apply(
        &Plan::Split(SplitPlan {
            source: 0,
            pages: "1-end".parse::<Selection>().expect("a selection"),
            pieces: Pieces::AtBookmarks(1),
            names: "piece-%d.pdf".parse().expect("a pattern"),
        }),
        &[Source::new(
            std::fs::read(committed("PDF-Declarations.pdf")).expect("a committed document"),
        )],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    );
    match empty {
        Err(Refusal::NoBookmarks { at, depth }) => {
            assert_eq!((at, depth), (0, 1));
            assert_eq!(empty_exit(), 2, "§12.3.3 says nowhere to cut, so exit 2");
        }
        Ok(_) => panic!(
            "this fixture's outline does resolve at level 1, so nothing is refused: the test \
             needs a fixture whose outline does not"
        ),
        Err(other) => panic!("--at-bookmarks answered {other}"),
    }
}

/// The status [`Refusal::NoBookmarks`] carries, named where the test above reads it.
fn empty_exit() -> u8 {
    Refusal::NoBookmarks { at: 0, depth: 1 }.exit().code()
}

/// A piece this program wrote holds §7.5's file structure, read by this tree's own reader.
///
/// `qpdf --check`'s verdict is printed beside it: agreement raises confidence that §7.5.4 and
/// §7.5.5 were read right on the way out; it is never the definition of right, and a disagreement
/// would be a question for the standard.
#[test]
fn a_piece_this_program_wrote_holds_the_file_structure() {
    let bytes = std::fs::read(committed("PDF20_AN001-BPC.pdf")).expect("a committed document");
    let (_, outputs) = split(&bytes, "1", Pieces::EachPage);
    support::assert_file_structure(&outputs[0].1, "the first piece");
}

/// A one-page document whose §7.9.6 `/Dests` tree states a null key between two real ones.
///
/// Built rather than found (trap 4's other half): Errata Collection 3's Issue #307 adds *Keys
/// shall not be the null object.* to Table 36's `/Names` row, so a file that states one is by
/// that erratum's own words a file that should not exist, and no corpus document has one. The
/// keys are `aa`, null and `ac`, each naming a different destination on the one page, so a
/// writer that dropped the null *element* rather than its whole pair would re-pair the
/// remainder and give `ac` the wrong array.
fn null_key_document() -> Vec<u8> {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Names << /Dests << /Names \
                [(aa) 5 0 R null 6 0 R (ac) 7 0 R] >> >> >>\nendobj\n\
                2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
                3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
                /Contents 4 0 R >>\nendobj\n\
                4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
                5 0 obj\n[3 0 R /XYZ 0 11 null]\nendobj\n\
                6 0 obj\n[3 0 R /XYZ 0 22 null]\nendobj\n\
                7 0 obj\n[3 0 R /XYZ 0 33 null]\nendobj\n";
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
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<0102> <0304>] >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Every key of every §7.9.6 tree the catalog's `/Names` holds, in the file's own order.
///
/// The verbs write each tree as one node — §7.9.6 permits it, "[i]f the root node has a Names
/// entry, it shall be the only node in the tree" — so one level is the whole of it.
fn tree_keys(document: &Document) -> Vec<Object> {
    let Ok(catalog) = document.catalog() else {
        return Vec::new();
    };
    let names = document.get_key(&catalog, "Names");
    let Some(names) = names.as_dict() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (_, node) in names.iter() {
        let node = document.resolve(node);
        let Some(node) = node.as_dict() else {
            continue;
        };
        let array = document.get_key(node, "Names");
        if let Some(array) = array.as_array() {
            for pair in array.chunks(2) {
                if let Some(key) = pair.first() {
                    out.push(key.clone());
                }
            }
        }
    }
    out
}

/// A null key in the source's name tree does not reach a piece's.
///
/// `tests/merge.rs`'s reasoning, at the other writer: Errata Collection 3's Issue #307 adds
/// *Keys shall not be the null object.* to Table 36's `/Names` row, and this tree meets it by
/// construction — the reader drops the null key's pair and `filing::tree_root` takes its keys
/// as bytes (ADR 1211). What is asserted is that a null cannot cross.
#[test]
fn a_sources_null_name_tree_key_does_not_cross_into_a_piece() {
    let source = null_key_document();
    let (_, pieces) = split(&source, "1", Pieces::EachPage);
    let [(_, bytes)] = &pieces[..] else {
        panic!("one page makes one piece, and split wrote {}", pieces.len());
    };
    let document = Document::open(bytes.clone()).expect("the piece opens");

    let keys = tree_keys(&document);
    assert!(
        !keys.iter().any(|key| matches!(key, Object::Null)),
        "no key of a written tree is the null object: {keys:?}"
    );
    let strings: BTreeSet<Vec<u8>> = keys
        .iter()
        .filter_map(|key| key.as_string().map(<[u8]>::to_vec))
        .collect();
    assert_eq!(
        strings,
        BTreeSet::from([b"aa"[..].to_vec(), b"ac"[..].to_vec()]),
        "the pairs either side of the null keep their own keys, and the null keeps nothing"
    );
}

/// §14.12's hierarchy does not cross into a piece, and neither does the back-pointer to it.
///
/// `/DPartRoot` is a catalog entry a piece does not carry, and Table 31 permits a page's `/DPart`
/// only where the page is in some `DPart`'s range — "( Required, if this page is within the range
/// of a `DPart`, not permitted otherwise; PDF 2.0 )" — so a piece whose catalog states no hierarchy
/// may state no `/DPart` on any page. The warning names what was left behind (ADR 1461).
#[test]
fn a_pieces_pages_state_no_document_part_the_piece_does_not_carry() {
    let source = support::document_parts();
    let before = Document::open(source.clone()).expect("the fixture opens");
    assert!(
        support::states_document_parts(&before),
        "the fixture states the hierarchy, or this test exercises nothing"
    );
    let (report, outputs) = split(&source, "1-end", Pieces::EachPage);
    assert_eq!(outputs.len(), 2, "two pages make two pieces");
    for (name, bytes) in &outputs {
        let piece = Document::open(bytes.clone()).expect("the piece opens");
        assert!(
            !support::states_document_parts(&piece),
            "{name} states a /DPart or /DPartRoot"
        );
    }
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("DPartRoot")),
        "the report names the hierarchy it left behind: {:?}",
        report.warnings
    );
}

/// Web capture's content database does not cross into a piece, and the report says so.
///
/// §14.10.1 records the database in two structures, the catalog's `/SpiderInfo` and §14.10.3.1's
/// name trees. This PDF 1.7 fixture checks the product's deliberate omission/reporting policy
/// for a derived piece (ADR 1461). Section 3.15 additionally recommends not writing these
/// deprecated structures into PDF 2.0 output; that version-specific recommendation is not
/// itself the reason an older-version output must omit them.
/// A name tree past the walk's bound is carried into a piece as far as the walk read it, and the
/// report says the rest is not (ADR 5689, review 2497's D05).
#[test]
fn a_piece_names_a_name_tree_cut_at_the_walks_bound() {
    let (report, _) = split(&support::cut_name_tree(), "1", Pieces::EachPage);
    let named = report
        .warnings
        .iter()
        .filter(|warning| {
            warning
                .detail
                .contains("/Names /Dests was read only as far as")
                && warning.detail.contains("syntax/tree-key-bytes")
        })
        .count();
    assert_eq!(named, 1, "{:?}", report.warnings);
}

#[test]
fn a_piece_carries_no_web_capture_database() {
    let source = support::web_capture();
    let before = Document::open(source.clone()).expect("the fixture opens");
    assert_eq!(
        support::web_capture_trees(&before),
        ["IDS", "URLS"],
        "the fixture states both trees, or this test exercises nothing"
    );
    let (report, outputs) = split(&source, "1", Pieces::EachPage);
    let piece = Document::open(piece(&outputs, "piece-1.pdf")).expect("the piece opens");
    assert_eq!(support::web_capture_trees(&piece), [] as [&str; 0]);
    let said: Vec<&str> = report
        .warnings
        .iter()
        .map(|warning| warning.detail.as_str())
        .collect();
    for tree in ["/IDS", "/URLS"] {
        assert!(
            said.iter()
                .any(|detail| detail.contains("§14.10.3.1") && detail.contains(tree)),
            "the report names {tree}: {said:?}"
        );
    }
}

/// A two-page table whose header row is on page 1 and whose cell is on page 2, the cell naming
/// the header by Table 384's `/Headers`.
fn table_across_two_pages() -> Vec<u8> {
    let content = "/TD << /MCID 0 >> BDC\nEMC\n";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 5 0 R /StructParents 0 >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 5 0 R /StructParents 1 >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}endstream",
            content.len()
        ),
        "<< /Type /StructTreeRoot /K [7 0 R] /ParentTree << /Nums [0 [11 0 R] 1 [13 0 R]] >> \
         /ParentTreeNextKey 2 /IDTree << /Names [(h1) 11 0 R] >> >>"
            .to_owned(),
        "<< /Type /StructElem /S /Table /P 6 0 R /K [8 0 R 9 0 R] >>".to_owned(),
        "<< /Type /StructElem /S /THead /P 7 0 R /K [10 0 R] >>".to_owned(),
        "<< /Type /StructElem /S /TBody /P 7 0 R /K [12 0 R] >>".to_owned(),
        "<< /Type /StructElem /S /TR /P 8 0 R /K [11 0 R] >>".to_owned(),
        "<< /Type /StructElem /S /TH /P 10 0 R /Pg 3 0 R /K [0] /ID (h1) >>".to_owned(),
        "<< /Type /StructElem /S /TR /P 9 0 R /K [13 0 R] >>".to_owned(),
        "<< /Type /StructElem /S /TD /P 12 0 R /Pg 4 0 R /K [0] \
         /A << /O /Table /Headers [(h1)] >> >>"
            .to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let _ = write!(
        out,
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len().saturating_add(1)
    );
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
        objects.len().saturating_add(1)
    );
    out.into_bytes()
}

/// Table 384's `/Headers`: "each string shall be the element identifier … for a TH structure
/// element". A split that does not carry the header row's page does not write its `TH`, and the
/// output's `/IDTree` does not name it, so the cell's string naming it goes too and the report
/// says so; split out the page that holds the header, and the cell's string stays (ADR 7865).
#[test]
fn a_header_cell_the_split_did_not_carry_leaves_the_cells_headers() {
    let bytes = table_across_two_pages();
    let headers_of_the_cell = |piece_bytes: Vec<u8>| -> Option<Vec<Vec<u8>>> {
        let read = Document::open_with_limits(piece_bytes, Limits::DEFAULT).expect("opens");
        let mut found = None;
        for number in 1..64 {
            let object = read.get(pdf_syntax::object::ObjectId {
                number,
                generation: 0,
            });
            let Object::Dictionary(dict) = object else {
                continue;
            };
            if read
                .get_key(&dict, "S")
                .as_name()
                .map(|name| name.as_bytes().to_vec())
                != Some(b"TD".to_vec())
            {
                continue;
            }
            let attributes = read.get_key(&dict, "A");
            let attributes = attributes.as_dict().expect("the cell's attribute object");
            found = Some(match read.get_key(attributes, "Headers") {
                Object::Array(items) => items
                    .iter()
                    .filter_map(|item| match item {
                        Object::String(bytes) => Some(bytes.to_vec()),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            });
        }
        found
    };

    let (report, outputs) = split(&bytes, "2", Pieces::EachPage);
    assert_eq!(
        headers_of_the_cell(piece(&outputs, "piece-1.pdf")),
        Some(Vec::new()),
        "the cell is carried and names no header the piece does not hold"
    );
    let said: String = report
        .warnings
        .iter()
        .map(|warning| warning.detail.clone())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        said.contains("§14.8.5.7: 1 /Headers string(s)"),
        "the string taken out is reported: {said:?}"
    );

    let (_, outputs) = split(&bytes, "1-2", Pieces::Every(2));
    assert_eq!(
        headers_of_the_cell(piece(&outputs, "piece-1.pdf")),
        Some(vec![b"h1".to_vec()]),
        "where the header is carried, the cell still names it"
    );
}

/// A one-page tagged file of `objects`, numbered from 1, whose page is object 3.
fn tagged_file(objects: &[&str]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Every warning a split said, joined.
fn said(report: &Report) -> String {
    report
        .warnings
        .iter()
        .map(|warning| warning.detail.clone())
        .collect::<Vec<_>>()
        .join(" ")
}

/// §14.7.5.4's `/StructParents` is "\[t]he integer key of this object's entry in the structural
/// parent tree". A source page stating a key its own tree has no entry for is carried with none,
/// rather than with a fresh key that names nothing in the tree the piece does state, and the report
/// counts it — the rule `/StructParent` on an annotation already follows (ADR 0831).
#[test]
fn a_page_key_the_source_tree_never_entered_is_not_carried() {
    let content = "/P << /MCID 0 >> BDC\nEMC\n";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}endstream",
        content.len()
    );
    let bytes = tagged_file(&[
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R /MarkInfo << /Marked true >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 4 0 R /StructParents 9 >>",
        &stream,
        "<< /Type /StructTreeRoot /K [6 0 R] /ParentTree << /Nums [0 [6 0 R]] >> \
         /ParentTreeNextKey 10 >>",
        "<< /Type /StructElem /S /P /P 5 0 R /Pg 3 0 R /K [0] >>",
    ]);
    let (report, outputs) = split(&bytes, "1", Pieces::EachPage);
    let read = Document::open_with_limits(piece(&outputs, "piece-1.pdf"), Limits::DEFAULT)
        .expect("the piece opens");
    let pages = support::page_dictionaries(&read);
    let [page] = pages.as_slice() else {
        panic!("one page: {pages:?}");
    };
    assert_eq!(page.get("StructParents"), None, "no key naming nothing");
    let check = support::check_structure(&read);
    assert!(check.carried, "the tree is carried");
    assert_eq!(check.faults, Vec::<String>::new());
    assert!(
        said(&report).contains("§14.7.5.4: 1 page(s) state a /StructParents key"),
        "the page is counted: {:?}",
        said(&report)
    );
}

/// Table 355's `/Ref` is an array of references to structure elements. A split that does not carry
/// the page of one it names cannot name it, so the reference goes, and the report counts it; one
/// whose element is carried stays, and is not counted.
#[test]
fn a_reference_to_an_element_the_split_did_not_carry_is_counted() {
    let content = "/P << /MCID 0 >> BDC\nEMC\n";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}endstream",
        content.len()
    );
    let bytes = tagged_file(&[
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 5 0 R /StructParents 0 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 5 0 R /StructParents 1 >>",
        &stream,
        "<< /Type /StructTreeRoot /K [7 0 R] /ParentTree << /Nums [0 [8 0 R] 1 [9 0 R]] >> \
         /ParentTreeNextKey 2 >>",
        "<< /Type /StructElem /S /Sect /P 6 0 R /K [8 0 R 9 0 R] >>",
        "<< /Type /StructElem /S /P /P 7 0 R /Pg 3 0 R /K [0] /Ref [7 0 R 9 0 R] >>",
        "<< /Type /StructElem /S /Note /P 7 0 R /Pg 4 0 R /K [0] /Ref [7 0 R] >>",
    ]);
    let (report, _) = split(&bytes, "1", Pieces::EachPage);
    assert!(
        said(&report).contains("Table 355: 1 /Ref reference(s)"),
        "{:?}",
        said(&report)
    );
    let (report, _) = split(&bytes, "2", Pieces::EachPage);
    assert!(!said(&report).contains("/Ref"), "{:?}", said(&report));
}

/// Table 355 makes `/P` "( Required; shall be an indirect reference )", so an element written
/// directly into its parent's `/K` is one the carry, which rebuilds the hierarchy by reference,
/// does not write. Its page is carried, so the report names the element's form as the reason
/// rather than counting it among those "dropped for reaching no page" (ADR 9439).
#[test]
fn an_element_written_inside_its_parent_is_reported_for_what_it_is() {
    let content = "/P << /MCID 0 >> BDC\nEMC\n/P << /MCID 1 >> BDC\nEMC\n";
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}endstream",
        content.len()
    );
    let bytes = tagged_file(&[
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R /MarkInfo << /Marked true >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 4 0 R /StructParents 0 >>",
        &stream,
        "<< /Type /StructTreeRoot /K [6 0 R] /ParentTree << /Nums [0 [null 7 0 R]] >> \
         /ParentTreeNextKey 1 >>",
        "<< /Type /StructElem /S /Sect /P 5 0 R /K [<< /S /P /P 6 0 R /Pg 3 0 R /K 0 >> 7 0 R] >>",
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K [1] >>",
    ]);
    let (report, _) = split(&bytes, "1", Pieces::EachPage);
    let said = said(&report);
    assert!(
        said.contains(
            "Table 355: 1 structure element(s) are written directly in their parent's /K"
        ),
        "the inline element is named: {said:?}"
    );
    assert!(
        said.contains("2 element(s) written, 0 dropped for reaching no page"),
        "and it is not counted as reaching no page: {said:?}"
    );
}

/// ISO 32000-2 §7.7.3.4's inheritance crosses into each piece for an entry the page states as
/// nothing — an undefined object, which is a null and so absent (§7.3.7) — as it does for one the
/// page does not state: each piece's page is turned and cropped as it was shown.
#[test]
fn a_piece_keeps_what_the_page_s_ancestor_answered_for() {
    for rotate in ["270", "270.0"] {
        let source = support::turned_by_an_ancestor(rotate);
        let (_, outputs) = split(&source, "1-end", Pieces::EachPage);
        for name in ["piece-1.pdf", "piece-2.pdf"] {
            let document = Document::open(piece(&outputs, name)).expect("it opens");
            let page = Pages::new(&document).get(0).expect("a page");
            assert_eq!(page.rotate, 270, "{name}, /Rotate {rotate}");
            assert_eq!(page.crop_box, [10.0, 10.0, 90.0, 90.0], "{name}");
        }
    }
}

/// How many bytes each font and picture of the documents below weighs, so that a piece's length
/// counts them.
const WEIGHT: usize = 20_000;

/// Two pages with one dictionary of fonts and pictures between them, stated by `place`: page 1's
/// content is `content`, page 2's draws the second picture. `drawing` is the first picture's
/// dictionary, and `annotation` an annotation of page 1.
fn pages_in_common(inherited: bool, content: &str, drawing: &str, annotation: &str) -> Vec<u8> {
    let weight = "0".repeat(WEIGHT);
    let stream = |entries: &str, data: &str| {
        format!(
            "<< {entries} /Length {} >>\nstream\n{data}\nendstream",
            data.len()
        )
    };
    let (tree, page) = if inherited {
        ("/Resources 5 0 R", "")
    } else {
        ("", "/Resources 5 0 R")
    };
    let page = |contents: usize, annotations: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] {page} /Contents {contents} 0 R \
             /Annots [{annotations}] >>"
        )
    };
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!("<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 {tree} >>"),
        page(6, annotation),
        page(7, ""),
        "<< /XObject << /A 8 0 R /B 9 0 R >> /Font << /F 10 0 R >> \
         /ColorSpace << /DefaultRGB [/CalRGB << /WhitePoint [0.95 1 1.09] >>] >> >>"
            .to_owned(),
        stream("", content),
        stream("", "/B Do"),
        stream(&format!("/Type /XObject {drawing} /Private 11 0 R"), "q Q"),
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << >> /Private 12 0 R",
            "q Q",
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Private 13 0 R >>".to_owned(),
        stream("", &weight),
        stream("", &weight),
        stream("", &weight),
    ];
    tagged_file(&objects.iter().map(String::as_str).collect::<Vec<_>>())
}

/// ADR 11140, counted: of a dictionary two pages have in common a piece of one carries what that
/// page's content names, and everything where the content does not show what is used. Each case
/// says how many of the three heavy entries cross.
#[test]
fn a_piece_carries_the_shared_resources_its_page_uses() {
    const OWN: &str = "/Subtype /Form /BBox [0 0 1 1] /Resources << >>";
    const NONE_OF_ITS_OWN: &str = "/Subtype /Form /BBox [0 0 1 1]";
    let borrowing_note = "<< /Type /Annot /Subtype /Stamp /Rect [0 0 9 9] /AP << /N 8 0 R >> >>";
    for (content, drawing, annotation, heavy) in [
        ("/A Do", OWN, "", 1),
        ("BT /F 9 Tf (x) Tj ET", OWN, "", 1),
        ("0 0 1 1 re f", OWN, "", 0),
        // A name in a string is not a name.
        ("BT (/B Do) Tj ET", OWN, "", 0),
        // Table 93: a form without resources looks its names up in the page's.
        ("/A Do", NONE_OF_ITS_OWN, "", 3),
        ("", NONE_OF_ITS_OWN, borrowing_note, 3),
        ("", OWN, borrowing_note, 1),
        // §8.9.7: the samples of an inline image are no tokens.
        ("BI /W 1 /H 1 /BPC 8 /CS /G ID ( EI /A Do", OWN, "", 3),
    ] {
        for inherited in [false, true] {
            let bytes = pages_in_common(inherited, content, drawing, annotation);
            let (_, outputs) = split(&bytes, "1-end", Pieces::EachPage);
            let first = piece(&outputs, "piece-1.pdf");
            assert_eq!(
                first.len() / WEIGHT,
                heavy,
                "{content:?} {drawing:?} {annotation:?}, inherited: {inherited}"
            );
            assert_eq!(draw(&first), draw(&bytes), "{content:?}");
            // §8.6.5.6: a default colour space is used without being named.
            let read = Document::open(first).expect("it opens");
            let page = Pages::new(&read).get(0).expect("a page");
            let spaces = read.get_key(&page.resources, "ColorSpace");
            assert!(
                spaces
                    .as_dict()
                    .is_some_and(|spaces| spaces.get("DefaultRGB").is_some())
            );
        }
    }
    // A piece that holds every page the dictionary serves carries it whole, as its producer
    // wrote it.
    let bytes = pages_in_common(false, "", OWN, "");
    let (_, outputs) = split(&bytes, "1-end", Pieces::Groups);
    assert_eq!(piece(&outputs, "piece-1.pdf").len() / WEIGHT, 3);
}

/// §14.7.6.2: a class does nothing until an element's `/C` names it, so a piece carries the
/// classes its elements name and not what the others hold.
#[test]
fn a_piece_carries_the_classes_its_elements_name() {
    let stream = "<< /Length 5 >>\nstream\nq Q n\nendstream";
    let bytes = tagged_file(&[
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 5 0 R /StructParents 0 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 5 0 R /StructParents 1 >>",
        stream,
        "<< /Type /StructTreeRoot /K [7 0 R 8 0 R] /ParentTreeNextKey 2 \
         /ParentTree << /Nums [0 [7 0 R] 1 [8 0 R]] >> \
         /ClassMap << /One << /O /Layout >> /Two << /O /Table >> /Three << /O /List >> >> >>",
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K [0] /C [/One 0 /Three] >>",
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 4 0 R /K [0] /C /Two >>",
    ]);
    for (pages, classes) in [
        ("1", vec!["One", "Three"]),
        ("2", vec!["Two"]),
        ("1-end", vec!["One", "Three", "Two"]),
    ] {
        let (_, outputs) = split(&bytes, pages, Pieces::Groups);
        let read = Document::open(piece(&outputs, "piece-1.pdf")).expect("it opens");
        let catalog = read.catalog().expect("a catalog");
        let root = read.get_key(&catalog, "StructTreeRoot");
        let map = read.get_key(root.as_dict().expect("a tree"), "ClassMap");
        let stated: Vec<String> = map
            .as_dict()
            .expect("a class map")
            .iter()
            .map(|(name, _)| String::from_utf8_lossy(name.as_bytes()).into_owned())
            .collect();
        assert_eq!(stated, classes, "pages {pages}");
    }
}

/// §14.7.3: an element's type is what the role map makes of it, through as many types as the map
/// states. A piece that dropped elements still maps the types of those it kept.
#[test]
fn a_piece_maps_the_types_of_its_elements() {
    let stream = "<< /Length 5 >>\nstream\nq Q n\nendstream";
    let bytes = tagged_file(&[
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 5 0 R /StructParents 0 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 5 0 R /StructParents 1 >>",
        stream,
        "<< /Type /StructTreeRoot /K [7 0 R 8 0 R] /ParentTreeNextKey 2 \
         /ParentTree << /Nums [0 [7 0 R] 1 [8 0 R]] >> \
         /RoleMap << /Headline /Title /Title /H1 >> >>",
        "<< /Type /StructElem /S /Headline /P 6 0 R /Pg 3 0 R /K [0] >>",
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 4 0 R /K [0] >>",
    ]);
    let (_, outputs) = split(&bytes, "1", Pieces::Groups);
    let read = Document::open(piece(&outputs, "piece-1.pdf")).expect("it opens");
    let catalog = read.catalog().expect("a catalog");
    let root = read.get_key(&catalog, "StructTreeRoot");
    let map = read.get_key(root.as_dict().expect("a tree"), "RoleMap");
    let map = map.as_dict().expect("a role map");
    for (from, to) in [("Headline", "Title"), ("Title", "H1")] {
        let mapped = read.get_key(map, from);
        assert_eq!(
            mapped.as_name().map(|name| name.as_bytes().to_vec()),
            Some(to.as_bytes().to_vec()),
            "{from}"
        );
    }
}
