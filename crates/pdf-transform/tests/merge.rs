//! `merge`: RFC 0002 section 6.2's verb, held to the clauses each of its reconciliations is
//! derived from.
//!
//! The committed documents are the population — every checkout has them once
//! the `doc/specs` submodule is checked out — and each test states one property of the merged
//! document: the pages are the sources' in order and draw as they did, §7.9.6's colliding
//! destination names are renamed and their references rewritten, §12.3.3's outlines are one
//! spliced chain, §12.4.2's labels are the ones the pages had, §14.11.5's array lands where the
//! clause puts it, and §12.7.4.2's field-name collision is refused by name.
//!
//! Two fixtures are built here rather than found, in the form `tests/writer.rs` builds its own:
//! no committed document has an interactive form with a *filled* field, so nothing in the tree
//! can make §12.7.4.2's collision happen. Everything else is a real document (trap 4).
//!
//! `qpdf --check`, where it is installed, is **evidence about the reading and never its
//! definition** (principle 5).

#![expect(
    clippy::expect_used,
    clippy::print_stderr,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly, and a \
              skipped test says so"
)]

mod support;

use std::collections::BTreeSet;
use std::fmt::Write as _;

use pdf_model::Pages;
use pdf_model::page_label::PageLabels;
use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Limits, Object};
use pdf_transform::merge::{Input, MergePlan};
use pdf_transform::range::Selection;
use pdf_transform::render::{ImageFormat, RenderPlan, Sizing};
use pdf_transform::split::{Pieces, SplitPlan};
use pdf_transform::update::InfoEntry;
use pdf_transform::{Budget, MemorySinks, Origin, Plan, Policy, Refusal, Report, Source, apply};

use support::committed;

/// The first fixture, and the one most tests use: five pages, an outline, `/PageLabels` and an
/// `/AcroForm`.
const FIRST: &str = "PDF20_AN001-BPC.pdf";

/// The second: fourteen pages, an outline, a `/Names` `/Dests` tree of clause anchors, and its
/// own `/AcroForm` default resources.
const SECOND: &str = "ISO_TS_32001-2022_sponsored_EC3.pdf";

/// The one committed document that states a catalog `/OutputIntents` (§14.11.5).
const WITH_INTENT: &str = "Tagged-PDF-Best-Practice-Guide.pdf";

/// Merges these inputs, answering the report and the one output.
fn merge(inputs: &[(&[u8], &str)], collate: bool) -> Result<(Report, Vec<u8>), Refusal> {
    merge_stating(inputs, collate, &[])
}

/// [`merge`], with §14.3.3's entries the merged document states.
fn merge_stating(
    inputs: &[(&[u8], &str)],
    collate: bool,
    information: &[InfoEntry],
) -> Result<(Report, Vec<u8>), Refusal> {
    let sinks = MemorySinks::new();
    let plan = Plan::Merge(MergePlan {
        inputs: inputs
            .iter()
            .enumerate()
            .map(|(source, (_, pages))| Input {
                source,
                pages: pages.parse::<Selection>().expect("a selection"),
            })
            .collect(),
        collate,
        information: information.to_vec(),
        names: "merged.pdf".parse().expect("a pattern"),
    });
    let sources: Vec<Source> = inputs
        .iter()
        .map(|(bytes, _)| Source::new(bytes.to_vec()))
        .collect();
    let report = apply(
        &plan,
        &sources,
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )?;
    let mut outputs = sinks.into_outputs();
    assert_eq!(outputs.len(), 1, "a merge writes one file");
    Ok((report, outputs.remove(0).1))
}

/// One page of `bytes` as a PPM, or `None` where nothing was drawn.
fn draw(bytes: &[u8], page: usize) -> Option<Vec<u8>> {
    let sinks = MemorySinks::new();
    apply(
        &Plan::Render(RenderPlan {
            source: 0,
            pages: page.to_string().parse::<Selection>().expect("a selection"),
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

/// One page's `/Contents` as the file holds it: the encoded bytes, joined.
fn encoded_contents(document: &Document, index: usize) -> Option<Vec<u8>> {
    let page = Pages::new(document).get(index)?;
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

/// The named destination an outline item or annotation states, as §12.3.2.3 and §12.6.4.2 put
/// one: a `/Dest` entry, or a `/GoTo` action's `/D`, either as a name or as a string.
fn named_destination(document: &Document, dict: &pdf_syntax::Dictionary) -> Option<Vec<u8>> {
    let direct = document.get_key(dict, "Dest");
    let value = if direct.is_null() {
        let action = document.get_key(dict, "A");
        action
            .as_dict()
            .map_or(Object::Null, |action| document.get_key(action, "D"))
    } else {
        direct
    };
    match value {
        Object::Name(name) => Some(name.as_bytes().to_vec()),
        Object::String(bytes) => Some(bytes.to_vec()),
        _ => None,
    }
}

/// Every top-level outline item of a document, in chain order.
fn top_level_items(document: &Document) -> Vec<ObjectId> {
    let Ok(catalog) = document.catalog() else {
        return Vec::new();
    };
    let outlines = document.get_key(&catalog, "Outlines");
    let Some(dict) = outlines.as_dict() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut next = dict.get("First").and_then(Object::as_reference);
    while let Some(id) = next {
        if out.contains(&id) || out.len() > 4096 {
            break;
        }
        out.push(id);
        let item = document.get(id);
        next = item
            .as_dict()
            .and_then(|item| item.get("Next"))
            .and_then(Object::as_reference);
    }
    out
}

/// The pages of two documents become one document's, in the order the inputs were given, and
/// each carries its producer's content stream byte for byte.
#[test]
fn the_merged_pages_are_the_sources_in_order_and_carry_their_own_streams() {
    let first = std::fs::read(committed(FIRST)).expect("a committed document");
    let second = std::fs::read(committed(SECOND)).expect("a committed document");
    let (report, merged) = merge(&[(&first, "1-2"), (&second, "1-3")], false).expect("it merges");

    let read = Document::open_with_limits(merged.clone(), Limits::DEFAULT).expect("it opens");
    assert_eq!(Pages::new(&read).len(), 5, "two pages then three");
    assert!(
        matches!(
            &report.outputs.first().expect("one output").origin,
            Origin::Merged { sources, pages, .. } if sources == &[0, 1] && *pages == 5
        ),
        "{:?}",
        report.outputs.first().map(|output| &output.origin)
    );

    let a = Document::open_with_limits(first, Limits::DEFAULT).expect("it opens");
    let b = Document::open_with_limits(second, Limits::DEFAULT).expect("it opens");
    // RFC 0002 section 11.1: "every content stream in their output is a producer's, carried
    // byte for byte". The *encoded* bytes, because a re-encoded stream would pass a comparison
    // of decoded ones.
    for (index, (source, at)) in [(&a, 0), (&a, 1), (&b, 0), (&b, 1), (&b, 2)]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            encoded_contents(source, at),
            encoded_contents(&read, index),
            "page {} of the merge is not its source page's stream",
            index.saturating_add(1)
        );
    }
}

/// RFC 0002 section 9's layer 3, and the load-bearing one: a carried page draws as it did.
#[test]
fn every_carried_page_draws_bit_identically_to_the_page_it_came_from() {
    let first = std::fs::read(committed(FIRST)).expect("a committed document");
    let second = std::fs::read(committed(SECOND)).expect("a committed document");
    let (_, merged) = merge(&[(&first, "1-2"), (&second, "1-2")], false).expect("it merges");
    for (position, (bytes, page)) in [(&first, 1), (&first, 2), (&second, 1), (&second, 2)]
        .into_iter()
        .enumerate()
    {
        let before = draw(bytes, page).expect("the source page draws");
        let after = draw(&merged, position.saturating_add(1)).expect("the merged page draws");
        assert_eq!(
            before,
            after,
            "page {} of the merge does not mark what its source page marked",
            position.saturating_add(1)
        );
    }
}

/// RFC 0002 section 9's first layer: same sources, same plan, same bytes, with no flag needed.
#[test]
fn the_same_merge_twice_writes_the_same_bytes() {
    let first = std::fs::read(committed(FIRST)).expect("a committed document");
    let second = std::fs::read(committed(SECOND)).expect("a committed document");
    let (_, once) = merge(&[(&first, "1-2"), (&second, "1-3")], false).expect("it merges");
    let (_, twice) = merge(&[(&first, "1-2"), (&second, "1-3")], false).expect("it merges");
    assert_eq!(once, twice);
}

/// RFC 0002 section 9's property gate: `split` then `merge` reproduces the source's pages.
///
/// The document is cut into one file per page and the pieces are put back in order; every page
/// of the result must draw as the corresponding page of the original did. It is the strongest
/// statement available about the two verbs together, because it composes both writers and judges
/// the composition by layer 3 rather than by either verb's own bookkeeping.
///
/// **The suite's other property gate is not taken and this is what it costs**: `optimize` is
/// idempotent — its own output, optimised again, byte-identical — and `optimize` does not exist
/// (RFC 0002 section 6.5). Writing the gate now would be a test of nothing, and it is a line of
/// the round that lands that verb.
#[test]
fn splitting_a_document_and_merging_the_pieces_back_reproduces_its_pages() {
    let bytes = std::fs::read(committed(FIRST)).expect("a committed document");
    let source = Document::open_with_limits(bytes.clone(), Limits::DEFAULT).expect("it opens");
    let count = Pages::new(&source).len();

    let sinks = MemorySinks::new();
    apply(
        &Plan::Split(SplitPlan {
            source: 0,
            pages: "1-end".parse::<Selection>().expect("a selection"),
            pieces: Pieces::EachPage,
            names: "piece-%d.pdf".parse().expect("a pattern"),
        }),
        &[Source::new(bytes.clone())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the split applies");
    // **By name, not by position.** `split` writes its pieces across rayon and `MemorySinks`
    // keeps them in the order they were *opened*, which is thread order; taking them in that
    // order would put the pages back in a different one on some runs and none on others.
    let written = sinks.into_outputs();
    assert_eq!(written.len(), count, "one piece per page");
    let pieces: Vec<Vec<u8>> = (1..=count)
        .map(|page| {
            written
                .iter()
                .find(|(name, _)| name == &format!("piece-{page}.pdf"))
                .map(|(_, bytes)| bytes.clone())
                .expect("a piece named for every page")
        })
        .collect();

    let inputs: Vec<(&[u8], &str)> = pieces.iter().map(|piece| (piece.as_slice(), "1")).collect();
    let (_, merged) = merge(&inputs, false).expect("the pieces merge");
    let read = Document::open_with_limits(merged.clone(), Limits::DEFAULT).expect("it opens");
    assert_eq!(Pages::new(&read).len(), count, "the pages all came back");
    for page in 1..=count {
        assert_eq!(
            draw(&bytes, page),
            draw(&merged, page),
            "page {page} of the round trip does not mark what the original marked"
        );
    }
}

/// §7.9.6: "[t]he keys contained within the various nodes' Names entries shall not overlap", so
/// a key two sources share is renamed — and every `/Dest` and `/GoTo` naming it is rewritten,
/// which is what keeps the second source's outline pointing where its own document pointed.
#[test]
fn a_colliding_destination_name_is_renamed_and_the_references_to_it_rewritten() {
    let bytes = std::fs::read(committed(SECOND)).expect("a committed document");
    let source = Document::open_with_limits(bytes.clone(), Limits::DEFAULT).expect("it opens");
    let before = top_level_items(&source);
    let named: Vec<Vec<u8>> = before
        .iter()
        .filter_map(|id| named_destination(&source, source.get(*id).as_dict()?))
        .collect();
    assert!(
        !named.is_empty(),
        "the fixture's outline names destinations by string"
    );

    // The same document as both inputs: every one of its destination names collides with
    // itself, which is the sharpest form of the case.
    let (report, merged) = merge(&[(&bytes, "1-2"), (&bytes, "1-2")], false).expect("it merges");
    let said: Vec<&str> = report
        .warnings
        .iter()
        .map(|warning| warning.detail.as_str())
        .filter(|detail| detail.contains("§7.9.6"))
        .collect();
    assert!(!said.is_empty(), "no rename was reported");

    let read = Document::open_with_limits(merged, Limits::DEFAULT).expect("it opens");
    let after = top_level_items(&read);
    assert_eq!(
        after.len(),
        before.len().saturating_mul(2),
        "both outlines' top-level items are in the merged chain"
    );
    let destinations: Vec<Vec<u8>> = after
        .iter()
        .filter_map(|id| named_destination(&read, read.get(*id).as_dict()?))
        .collect();
    for name in &named {
        let mut renamed = name.clone();
        renamed.extend_from_slice(b" (2)");
        assert!(
            destinations.contains(name),
            "the first source's outline lost {}",
            String::from_utf8_lossy(name)
        );
        assert!(
            destinations.contains(&renamed),
            "the second source's outline still names {} rather than the key it was given",
            String::from_utf8_lossy(name)
        );
    }
    // And the key it was given is in the merged tree, so the reference resolves.
    let catalog = read.catalog().expect("a catalog");
    let dictionary = read.get_key(&catalog, "Names");
    let dictionary = dictionary.as_dict().expect("a /Names dictionary");
    let root = read.get_key(dictionary, "Dests");
    let root = root.as_dict().expect("a /Dests tree");
    let keys: Vec<Vec<u8>> = pdf_syntax::tree::name_entries(root, &|object| read.resolve(object))
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    for name in &named {
        let mut renamed = name.clone();
        renamed.extend_from_slice(b" (2)");
        assert!(
            keys.contains(&renamed),
            "the renamed key is not in the tree"
        );
    }
    // §7.9.6's own order, which is what a reader binary-searches by.
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(
        keys, sorted,
        "the merged tree's keys are not in lexical order"
    );
}

/// §12.3.3: Table 151 makes a top-level item's `/Parent` "the outline dictionary itself", and
/// the items "a linked list, chained together through their Prev and Next entries". The merged
/// chain is one list over both sources' items, in input order.
#[test]
fn the_outlines_are_spliced_into_one_chain() {
    let first = std::fs::read(committed(FIRST)).expect("a committed document");
    let second = std::fs::read(committed(SECOND)).expect("a committed document");
    let a = Document::open_with_limits(first.clone(), Limits::DEFAULT).expect("it opens");
    let b = Document::open_with_limits(second.clone(), Limits::DEFAULT).expect("it opens");
    let expected = top_level_items(&a)
        .len()
        .saturating_add(top_level_items(&b).len());
    assert!(expected > 2, "both fixtures have outlines");

    let (_, merged) = merge(&[(&first, "1-2"), (&second, "1-2")], false).expect("it merges");
    let read = Document::open_with_limits(merged, Limits::DEFAULT).expect("it opens");
    let catalog = read.catalog().expect("a catalog");
    let outlines = read.get_key(&catalog, "Outlines");
    let root = outlines.as_dict().expect("an outline dictionary");
    let items = top_level_items(&read);
    assert_eq!(items.len(), expected, "the chain is both sources' items");
    assert_eq!(
        root.get("First").and_then(Object::as_reference),
        items.first().copied(),
        "Table 150's /First is the head of the chain"
    );
    assert_eq!(
        root.get("Last").and_then(Object::as_reference),
        items.last().copied(),
        "and /Last is its tail"
    );
    let outline_id = catalog
        .get("Outlines")
        .and_then(Object::as_reference)
        .expect("the outline is an indirect object");
    for (position, id) in items.iter().enumerate() {
        let item = read.get(*id);
        let item = item.as_dict().expect("an outline item");
        assert_eq!(
            item.get("Parent").and_then(Object::as_reference),
            Some(outline_id),
            "item {position}'s parent is not the merged outline dictionary"
        );
        assert_eq!(
            item.get("Prev").and_then(Object::as_reference),
            position
                .checked_sub(1)
                .and_then(|before| items.get(before))
                .copied(),
            "item {position}'s /Prev"
        );
        assert_eq!(
            item.get("Next").and_then(Object::as_reference),
            items.get(position.saturating_add(1)).copied(),
            "item {position}'s /Next"
        );
    }
}

/// §12.4.2: the merged tree holds one entry per page, each reproducing the label that page had.
#[test]
fn every_page_keeps_the_label_it_had_in_its_own_document() {
    let first = std::fs::read(committed(FIRST)).expect("a committed document");
    let second = std::fs::read(committed(SECOND)).expect("a committed document");
    let one = Document::open_with_limits(first.clone(), Limits::DEFAULT).expect("it opens");
    let two = Document::open_with_limits(second.clone(), Limits::DEFAULT).expect("it opens");
    let ones = PageLabels::read(&one);
    let twos = PageLabels::read(&two);
    assert!(
        !ones.is_empty() && !twos.is_empty(),
        "both fixtures label their pages"
    );

    let (_, merged) = merge(&[(&first, "1-3"), (&second, "1-3")], false).expect("it merges");
    let read = Document::open_with_limits(merged, Limits::DEFAULT).expect("it opens");
    let labels = PageLabels::read(&read);
    for index in 0..3 {
        assert_eq!(
            labels.label(index),
            ones.label(index),
            "page {index} of the first source lost its label"
        );
        assert_eq!(
            labels.label(index.saturating_add(3)),
            twos.label(index),
            "page {index} of the second source lost its label"
        );
    }
}

/// §14.11.5: "when processing a page that has an associated (page-level) output intent, that
/// page-level output intent shall be used" — so where the sources disagree, each source's array
/// goes onto its own pages and the merged catalog states none.
#[test]
fn the_output_intent_goes_onto_the_pages_of_the_source_that_stated_it() {
    let with = std::fs::read(committed(WITH_INTENT)).expect("a committed document");
    let without = std::fs::read(committed(FIRST)).expect("a committed document");
    let stating = Document::open_with_limits(with.clone(), Limits::DEFAULT).expect("it opens");
    let catalog = stating.catalog().expect("a catalog");
    assert!(
        catalog.get("OutputIntents").is_some(),
        "the fixture states a catalog /OutputIntents"
    );

    let (_, merged) = merge(&[(&with, "1-2"), (&without, "1-2")], false).expect("it merges");
    let read = Document::open_with_limits(merged, Limits::DEFAULT).expect("it opens");
    let catalog = read.catalog().expect("a catalog");
    assert!(
        catalog.get("OutputIntents").is_none(),
        "a catalog array would claim the other source's pages too"
    );
    let pages = Pages::new(&read);
    for index in 0..2 {
        assert!(
            pages
                .get(index)
                .expect("a page")
                .dict
                .get("OutputIntents")
                .is_some(),
            "page {index} came from the source that stated one and does not carry it"
        );
    }
    for index in 2..4 {
        assert!(
            pages
                .get(index)
                .expect("a page")
                .dict
                .get("OutputIntents")
                .is_none(),
            "page {index} came from a source that stated none and was given one"
        );
    }
}

/// §12.7.4.2: "actual field dictionaries with the same fully qualified field name shall have
/// the same field type ( FT ), value ( V ), and default value ( DV )."
///
/// Two documents whose field agrees are one field with two representations, which the clause
/// permits: they merge, with a warning naming the field. Two whose `/V` differs cannot both be
/// in one document, and the merge is refused by name.
#[test]
fn a_field_name_two_sources_disagree_about_is_refused_by_name() {
    let agreeing = form_document("(typed)");
    let differing = form_document("(other)");

    let (report, _) = merge(&[(&agreeing, "1"), (&agreeing.clone(), "1")], false)
        .expect("two identical fields are one field with two representations");
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("§12.7.4.2") && warning.detail.contains("Name")),
        "the permitted collision is not named: {:?}",
        report.warnings
    );

    match merge(&[(&agreeing, "1"), (&differing, "1")], false) {
        Err(Refusal::FieldCollision { fields }) => {
            assert!(fields.contains("Name"), "{fields}");
        }
        Err(other) => panic!("refused for the wrong reason: {other}"),
        Ok(_) => panic!("two fields with one name and two values were written into one document"),
    }
}

/// §12.7.4.2's fully qualified name is made of Table 226's `/T`, "(Optional) The partial field
/// name", whose type is text string, and §7.9.2.2 makes a text string's encoding a representation
/// of its characters. `(Name)` in `PDFDocEncoding` and `<FEFF004E0061006D0065>` in UTF-16BE are
/// therefore one name, and two sources stating it with different values are the collision the
/// clause forbids, refused by the name a person reads.
#[test]
fn one_field_name_in_two_encodings_is_one_name() {
    let pdf_doc = named_form_document("(Name)", "(a)");
    let utf16 = named_form_document("<FEFF004E0061006D0065>", "(b)");
    let utf8 = named_form_document("<EFBBBF4E616D65>", "(c)");
    for (other, encoding) in [(&utf16, "UTF-16BE"), (&utf8, "UTF-8")] {
        match merge(&[(&pdf_doc, "1"), (other, "1")], false) {
            Err(Refusal::FieldCollision { fields }) => {
                assert!(fields.starts_with("Name ("), "{encoding}: {fields}");
            }
            Err(refused) => panic!("{encoding}: refused for the wrong reason: {refused}"),
            Ok(_) => panic!(
                "{encoding}: one field name written in two encodings, with two values, was \
                 written into one document"
            ),
        }
    }
}

/// §12.7.4.1: "[a]n interactive PDF processor shall not limit the range of inheritance for field
/// dictionaries".
///
/// The merge walks the hierarchy to a bound all the same, because a hostile file's `/Kids` can
/// nest without end; what it owes is that a field past the bound is said, since that field is
/// tested for no §12.7.4.2 collision and a signature there keeps its `/V` (ADR 2154). A form
/// nested one link past the bound is named, and one that is not is not.
#[test]
fn a_field_hierarchy_past_the_merges_bound_is_named() {
    let past = |report: &Report| {
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("§12.7.4.1"))
    };
    let (deep, _) = merge(&[(&nested_form_document(257), "1")], false)
        .expect("a deep form is a form, and it merges");
    assert!(
        past(&deep),
        "a field past the bound was not named: {:?}",
        deep.warnings
    );
    let (shallow, _) =
        merge(&[(&nested_form_document(256), "1")], false).expect("a form at the bound merges");
    assert!(
        !past(&shallow),
        "a form the walk reached whole was reported as cut: {:?}",
        shallow.warnings
    );
}

/// Table 31: a page's `/Parent` is "the page tree node that is the immediate parent of this page
/// object", so a page cannot be in the merged tree twice.
#[test]
fn a_page_named_twice_is_refused() {
    let bytes = std::fs::read(committed(FIRST)).expect("a committed document");
    match merge(&[(&bytes, "1-2"), (&bytes.clone(), "1")], false) {
        Ok(_) => {}
        Err(other) => {
            panic!("two different sources holding the same bytes are two documents: {other}")
        }
    }
    match merge(&[(&bytes, "1,1")], false) {
        Err(Refusal::PageTwice { at, page }) => {
            assert_eq!((at, page), (0, 1));
        }
        Err(other) => panic!("refused for the wrong reason: {other}"),
        Ok(_) => panic!("one page was put in the tree twice"),
    }
}

/// `--collate` interleaves the inputs a page at a time — pdftk's `shuffle`.
#[test]
fn collate_takes_one_page_from_each_input_in_turn() {
    let first = std::fs::read(committed(FIRST)).expect("a committed document");
    let second = std::fs::read(committed(SECOND)).expect("a committed document");
    let (_, merged) = merge(&[(&first, "1-2"), (&second, "1-2")], true).expect("it merges");
    let a = Document::open_with_limits(first, Limits::DEFAULT).expect("it opens");
    let b = Document::open_with_limits(second, Limits::DEFAULT).expect("it opens");
    let read = Document::open_with_limits(merged, Limits::DEFAULT).expect("it opens");
    assert_eq!(Pages::new(&read).len(), 4);
    for (index, (source, at)) in [(&a, 0), (&b, 0), (&a, 1), (&b, 1)].into_iter().enumerate() {
        assert_eq!(
            encoded_contents(source, at),
            encoded_contents(&read, index),
            "collated page {index} is not the page it should be"
        );
    }
}

/// What the merged document does not carry is named, never dropped in silence — trap 5.
#[test]
fn what_the_merge_does_not_carry_is_named() {
    let first = std::fs::read(committed(FIRST)).expect("a committed document");
    let second = std::fs::read(committed(SECOND)).expect("a committed document");
    let (report, _) = merge(&[(&first, "1"), (&second, "1")], false).expect("it merges");
    let said: String = report
        .warnings
        .iter()
        .map(|warning| warning.detail.clone())
        .collect::<Vec<_>>()
        .join(" ");
    for key in ["Metadata", "Info"] {
        assert!(
            said.contains(key),
            "the report does not name /{key}: {said:?}"
        );
    }
}

/// A merged document holds §7.5's file structure — `startxref`, every offset, `/Size` — read by this
/// tree's own reader, with `qpdf --check`'s verdict printed beside it as evidence (principle 5).
#[test]
fn a_merged_document_holds_the_file_structure() {
    let first = std::fs::read(committed(FIRST)).expect("a committed document");
    let second = std::fs::read(committed(SECOND)).expect("a committed document");
    let (_, merged) = merge(&[(&first, "1-2"), (&second, "1-3")], false).expect("it merges");
    support::assert_file_structure(&merged, "the merged document");
}

/// The structure check can fail: one byte inserted after the header moves every object one byte
/// past the offset §7.5.4's entry states, and the check names them (review 2308 T05, ADR 5670).
#[test]
fn the_file_structure_check_names_an_offset_that_misses_its_object() {
    let first = std::fs::read(committed(FIRST)).expect("a committed document");
    let (_, merged) = merge(&[(&first, "1")], false).expect("it merges");
    support::assert_file_structure(&merged, "the merged page");
    let header_end = merged
        .iter()
        .position(|&byte| byte == b'\n')
        .expect("a header line");
    let mut shifted = merged.clone();
    shifted.insert(header_end.saturating_add(1), b'\n');
    let faults = support::file_structure_faults(&shifted);
    assert!(
        faults.iter().any(|fault| fault.contains("§7.5.4")),
        "{faults:?}"
    );
}

/// A one-page document with one filled text field called `Name`.
///
/// Built rather than found: no committed document has an interactive form with a value in it,
/// so §12.7.4.2's collision cannot be made to happen out of the tree's own files. The shape is
/// Table 224's minimum — an `/AcroForm` with `/Fields` — and Table 226's, with the field and its
/// single widget merged into one dictionary as §12.7.2 permits.
fn form_document(value: &str) -> Vec<u8> {
    named_form_document("(Name)", value)
}

/// [`form_document`], its field's `/T` written as `name`, a string token in any of §7.9.2.2's
/// encodings.
fn named_form_document(name: &str, value: &str) -> Vec<u8> {
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 0 Tf 0 g) >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T {name} /V {value} /Rect [10 10 190 40] /F 4 /P 3 0 R >>\nendobj\n"
    );
    with_cross_reference(&body)
}

/// A one-page document whose form is a chain of `fields` fields, each the only kid of the one
/// before it, the last a filled text field merged with its widget.
///
/// Built rather than found, on `form_document`'s precedent: the deepest chain the census finds on
/// this disk is 32 links (ADR 1198), so no committed document reaches the merge's bound.
fn nested_form_document(fields: usize) -> Vec<u8> {
    const FIRST: usize = 5;
    let last = FIRST.saturating_add(fields).saturating_sub(1);
    let mut body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{FIRST} 0 R] /DA (/Helv 0 Tf 0 g) >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> /Contents 4 0 R /Annots [{last} 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n"
    );
    for id in FIRST..last {
        let parent = if id == FIRST {
            String::new()
        } else {
            format!(" /Parent {} 0 R", id.saturating_sub(1))
        };
        let _ = write!(
            body,
            "{id} 0 obj\n<< /T (f{id}) /Kids [{} 0 R]{parent} >>\nendobj\n",
            id.saturating_add(1)
        );
    }
    let _ = write!(
        body,
        "{last} 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (leaf) /V (typed) /Parent {} 0 R /Rect [10 10 190 40] /F 4 /P 3 0 R >>\nendobj\n",
        last.saturating_sub(1)
    );
    with_cross_reference(&body)
}

/// `body`, numbered from 1 in the order its objects are written, behind a header and in front of
/// a cross-reference table and trailer that point at them.
fn with_cross_reference(body: &str) -> Vec<u8> {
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

/// A one-page tagged document, with the three §14.7 namespaces two sources can collide in.
///
/// Built rather than found, on `form_document`'s precedent and for the same reason: the corpus
/// walk merges each document with **one** fixed second document, so no pair of corpus files
/// exercises an `/ID` two sources share or a class two sources define differently, and neither
/// collision can be made to happen out of the tree's own files. The shape is Table 354's and
/// Table 355's minimum — a root with `/K`, `/ParentTree`, `/RoleMap`, `/ClassMap` and `/IDTree`,
/// and one `/Document` element over one leaf whose `/K` is §14.7.5.2's integer.
fn tagged_document(identifier: &str, role: &str, align: &str) -> Vec<u8> {
    tagged_document_with(identifier, role, align, ParentTreeValue::Direct)
}

/// Which of §7.3.10's two forms the fixture's parent-tree value takes.
///
/// The clause makes a reference "equivalent" to the object it names, so both are one document as
/// far as §14.7.5.4 is concerned — and a writer that reads only the first form writes a value
/// naming nothing (ADR 0838).
#[derive(Clone, Copy)]
enum ParentTreeValue {
    /// `/Nums [7 [7 0 R]]` — the array written where the number tree states it.
    Direct,
    /// `/Nums [7 9 0 R]`, with `9 0 obj [7 0 R]` — the array as an object of its own, which is
    /// what most producers of the corpus's tagged documents write.
    OutOfLine,
}

/// [`tagged_document`], with the parent-tree value in either of §7.3.10's two forms.
fn tagged_document_with(
    identifier: &str,
    role: &str,
    align: &str,
    parent_tree: ParentTreeValue,
) -> Vec<u8> {
    // §14.7.5.2's marked-content sequence, with the identifier the parent tree indexes by.
    let content = "/P << /MCID 0 >> BDC\nEMC\n";
    let tree = match parent_tree {
        ParentTreeValue::Direct => "8 0 obj\n<< /Nums [7 [7 0 R]] >>\nendobj\n".to_owned(),
        ParentTreeValue::OutOfLine => {
            "8 0 obj\n<< /Nums [7 9 0 R] >>\nendobj\n9 0 obj\n[7 0 R]\nendobj\n".to_owned()
        }
    };
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R /MarkInfo << /Marked true \
         >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 4 0 R /StructParents 7 >>\nendobj\n\
         4 0 obj\n<< /Length {len} >>\nstream\n{content}endstream\nendobj\n\
         5 0 obj\n<< /Type /StructTreeRoot /K [6 0 R] /ParentTree 8 0 R /ParentTreeNextKey 8 \
         /RoleMap << /Title /{role} >> /ClassMap << /Pa1 << /O /Layout /TextAlign /{align} >> >> \
         /IDTree << /Names [({identifier}) 7 0 R] >> >>\nendobj\n\
         6 0 obj\n<< /Type /StructElem /S /Document /P 5 0 R /K [7 0 R] >>\nendobj\n\
         7 0 obj\n<< /Type /StructElem /S /Title /P 6 0 R /Pg 3 0 R /K [0] /ID ({identifier}) \
         /C /Pa1 >>\nendobj\n\
         {tree}",
        len = content.len(),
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
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<0102> <0304>] >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Table 355 makes an element's `/ID` "unique among all elements in the document's structure
/// hierarchy", and the merged document is one hierarchy — so two sources stating one identifier
/// is refused by name rather than renamed.
///
/// A rename is what §14.7.6.2's class names get, and the difference is which clause closes the
/// set of referrers: §14.7.6.2 says a class is named by an element's `/C` and nothing else,
/// while §14.8.5's `/Headers` attribute is "an array of byte strings, where each byte string
/// shall be the element identifier" and Annex E permits further attributes nobody here knows.
#[test]
fn two_sources_stating_one_element_identifier_are_refused_by_name() {
    let first = tagged_document("Chapter1", "H1", "Start");
    let second = tagged_document("Chapter1", "H1", "Start");
    let refusal = merge(&[(&first, "1"), (&second, "1")], false).expect_err("it refuses");
    let Refusal::StructureConflict { clause, keys } = &refusal else {
        panic!("§14.7 refuses by its own name: {refusal:?}");
    };
    assert!(
        clause.contains("unique among all elements"),
        "the refusal names Table 355's sentence: {clause}"
    );
    assert!(
        keys.contains("Chapter1"),
        "and every colliding identifier: {keys}"
    );
    assert_eq!(refusal.exit(), pdf_transform::Exit::Refused);
    // Two sources whose identifiers differ merge, which is what makes the refusal about the
    // collision rather than about tagging.
    let other = tagged_document("Chapter2", "H1", "Start");
    merge(&[(&first, "1"), (&other, "1")], false).expect("distinct identifiers merge");
}

/// [`tagged_document`], with its class's `/TextAlign` written as object `number`, which is 2 to 9:
/// the object that had the number is object 9 instead.
fn tagged_with_an_indirect_attribute(identifier: &str, align: &str, number: usize) -> Vec<u8> {
    let whole = String::from_utf8(tagged_document(identifier, "H1", "Start")).expect("ASCII");
    let body = whole
        .strip_prefix("%PDF-1.7\n")
        .and_then(|rest| rest.split_once("xref\n"))
        .map(|(body, _)| body.replace("/TextAlign /Start", "/TextAlign 9 0 R"))
        .expect("the fixture's own shape");
    let mut swapped = format!("{body}9 0 obj\n/{align}\nendobj\n");
    for keyword in ["R", "obj"] {
        swapped = swapped
            .replace(&format!("{number} 0 {keyword}"), &format!("N 0 {keyword}"))
            .replace(&format!("9 0 {keyword}"), &format!("{number} 0 {keyword}"))
            .replace(&format!("N 0 {keyword}"), &format!("9 0 {keyword}"));
    }
    // One digit begins each object, so the order of the text is the order of the numbers.
    let mut objects: Vec<&str> = swapped.split_inclusive("endobj\n").collect();
    objects.sort_unstable();
    with_cross_reference(&objects.concat())
}

/// §7.3.10 makes a reference stand for the object it names, and one number names another object in
/// each source and in the output: two classes that are written alike and differ in what they refer
/// to are two, whichever number the second source gives its attribute. One of these is the number
/// the first one's has in the output.
#[test]
fn a_class_two_sources_write_alike_over_different_objects_is_renamed() {
    for number in 2..=9 {
        let first = tagged_with_an_indirect_attribute("A", "Start", 9);
        let second = tagged_with_an_indirect_attribute("B", "End", number);
        let (_, merged) = merge(&[(&first, "1"), (&second, "1")], false).expect("it merges");
        let read = Document::open_with_limits(merged, Limits::DEFAULT).expect("re-read");
        let catalog = read.catalog().expect("a catalog");
        let root = read.get_key(&catalog, "StructTreeRoot");
        let root = root.as_dict().expect("a structure tree root");
        let classes = read.get_key(root, "ClassMap");
        let classes = classes.as_dict().expect("Table 354's /ClassMap");
        let align = |class: &str| {
            let class = read.get_key(classes, class);
            let class = class.as_dict()?;
            let align = read.get_key(class, "TextAlign");
            align.as_name().map(|name| name.as_bytes().to_vec())
        };
        assert_eq!(align("Pa1"), Some(b"Start".to_vec()), "object {number}");
        assert_eq!(align("Pa1 (2)"), Some(b"End".to_vec()), "object {number}");
    }
}

/// §7.3.10: an element's `/S` and `/C` may each be an object of its own, and a renamed type or class
/// is followed there as where it is written directly. Object 9 is another object in the output.
#[test]
fn a_type_and_a_class_written_as_objects_follow_the_renames() {
    let first = tagged_document("A", "H1", "Start");
    let whole = String::from_utf8(tagged_document("B", "H2", "End")).expect("ASCII");
    let body = whole
        .strip_prefix("%PDF-1.7\n")
        .and_then(|rest| rest.split_once("xref\n"))
        .map(|(body, _)| {
            body.replace("/S /Title", "/S 10 0 R")
                .replace("/C /Pa1", "/C 9 0 R")
        })
        .expect("the fixture's own shape");
    let second = with_cross_reference(&format!(
        "{body}9 0 obj\n[/Pa1 0]\nendobj\n10 0 obj\n/Title\nendobj\n"
    ));
    let (_, merged) = merge(&[(&first, "1"), (&second, "1")], false).expect("it merges");
    let read = Document::open_with_limits(merged, Limits::DEFAULT).expect("re-read");
    let found = read
        .xref()
        .object_numbers()
        .filter_map(|number| match read.get(ObjectId::new(number, 0)) {
            Object::Dictionary(dict) => Some(dict),
            _ => None,
        })
        .find(|dict| matches!(dict.get("ID"), Some(Object::String(id)) if id.as_ref() == b"B"))
        .expect("the second source's element");
    assert_eq!(
        read.get_key(&found, "S")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Title (2)".to_vec())
    );
    let classes = read.get_key(&found, "C");
    let classes = classes.as_array().expect("the class and its revision");
    assert_eq!(
        classes
            .first()
            .and_then(Object::as_name)
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Pa1 (2)".to_vec())
    );
}

/// §14.7.2 puts no bound on the hierarchy's height and this carry does, so what stands below the
/// bound is lost and is said to be.
#[test]
fn an_element_past_the_depth_a_carry_reads_is_said_to_be_lost() {
    const LEVELS: usize = 300;
    let whole = String::from_utf8(tagged_document("A", "H1", "Start")).expect("ASCII");
    let mut body = whole
        .strip_prefix("%PDF-1.7\n")
        .and_then(|rest| rest.split_once("xref\n"))
        .map(|(body, _)| {
            body.replace("/P 5 0 R /K [7 0 R]", "/P 5 0 R /Pg 3 0 R /K [0 9 0 R]")
                .replace("/P 6 0 R /Pg", "/P 308 0 R /Pg")
        })
        .expect("the fixture's own shape");
    for number in 9..9 + LEVELS {
        let (above, below) = (
            if number == 9 { 6 } else { number - 1 },
            if number == 8 + LEVELS { 7 } else { number + 1 },
        );
        let _ = write!(
            body,
            "{number} 0 obj\n<< /Type /StructElem /S /Div /P {above} 0 R /K [{below} 0 R] >>\n\
             endobj\n"
        );
    }
    let deep = with_cross_reference(&body);
    let (report, _) = merge(&[(&deep, "1")], false).expect("it merges");
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("levels below the root")),
        "{:?}",
        report.warnings
    );
}

/// §14.7.6.2 attaches a class's attributes to the element that names it, so a class two sources
/// define differently is renamed and every carried element's `/C` follows.
#[test]
fn an_attribute_class_two_sources_disagree_on_is_renamed_and_the_elements_follow() {
    let first = tagged_document("A", "H1", "Start");
    let second = tagged_document("B", "H1", "End");
    let (report, merged) = merge(&[(&first, "1"), (&second, "1")], false).expect("it merges");
    let said: String = report
        .warnings
        .iter()
        .map(|warning| warning.detail.clone())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        said.contains("§14.7.6.2") && said.contains("/Pa1"),
        "the rename is reported by name: {said:?}"
    );
    let read = Document::open_with_limits(merged, Limits::DEFAULT).expect("re-read");
    let catalog = read.catalog().expect("a catalog");
    let root = read.get_key(&catalog, "StructTreeRoot");
    let root = root.as_dict().expect("a structure tree root");
    let classes = read.get_key(root, "ClassMap");
    let classes = classes.as_dict().expect("Table 354's /ClassMap");
    assert!(
        classes.get("Pa1").is_some() && classes.get("Pa1 (2)").is_some(),
        "both definitions survive under distinct names: {classes:?}"
    );
    // Every element's `/C` names a class the merged map defines, and the two elements name
    // different ones — which is the property the rename exists for.
    let named: BTreeSet<Vec<u8>> = read
        .xref()
        .object_numbers()
        .filter_map(|number| match read.get(ObjectId::new(number, 0)) {
            Object::Dictionary(dict) => dict
                .get("C")
                .and_then(Object::as_name)
                .map(|name| name.as_bytes().to_vec()),
            _ => None,
        })
        .collect();
    assert_eq!(
        named,
        BTreeSet::from([b"Pa1".to_vec(), b"Pa1 (2)".to_vec()]),
        "each source's element names its own source's class"
    );
}

/// §14.7.3: "\[a] structure type shall always be mapped to its corresponding name in the role
/// map, if there is one". A name two sources map differently is renamed for the second, whose
/// elements follow the rename, so each source's element is still read as its own producer mapped
/// it — and the rename is said by name (ADR 7864).
#[test]
fn a_role_map_the_sources_disagree_on_is_renamed_for_the_second() {
    let first = tagged_document("A", "H1", "Start");
    let second = tagged_document("B", "P", "Start");
    let (report, merged) = merge(&[(&first, "1"), (&second, "1")], false).expect("it merges");
    let said: String = report
        .warnings
        .iter()
        .map(|warning| warning.detail.clone())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        said.contains("§14.7.3") && said.contains("/Title (2)"),
        "the rename is reported by name: {said:?}"
    );
    let read = Document::open_with_limits(merged, Limits::DEFAULT).expect("re-read");
    let catalog = read.catalog().expect("a catalog");
    let root = read.get_key(&catalog, "StructTreeRoot");
    let root = root.as_dict().expect("a structure tree root");
    let roles = read.get_key(root, "RoleMap");
    let roles = roles.as_dict().expect("Table 354's /RoleMap");
    let mapped = |key: &str| {
        read.get_key(roles, key)
            .as_name()
            .map(|name| name.as_bytes().to_vec())
    };
    assert_eq!(
        mapped("Title"),
        Some(b"H1".to_vec()),
        "the first source's mapping"
    );
    assert_eq!(
        mapped("Title (2)"),
        Some(b"P".to_vec()),
        "the second's, renamed"
    );
    let ids = read.get_key(root, "IDTree");
    let ids = ids.as_dict().expect("Table 354's /IDTree");
    for (identifier, structure_type) in [("A", &b"Title"[..]), ("B", &b"Title (2)"[..])] {
        let element = pdf_syntax::tree::lookup_unresolved(
            ids,
            &pdf_syntax::tree::TreeKey::Name(identifier.as_bytes()),
            &|value| read.resolve(value),
        )
        .expect("each source's element is in the identifier tree");
        let element = read.resolve(&element);
        let element = element.as_dict().expect("a structure element");
        assert_eq!(
            read.get_key(element, "S")
                .as_name()
                .map(|name| name.as_bytes().to_vec()),
            Some(structure_type.to_vec()),
            "source {identifier}'s element names its own source's mapping"
        );
    }
}

/// The marked-content identifiers in a carried content stream are **not** rewritten, and this is
/// the assertion that says why they need not be.
///
/// §14.7.5.2 makes an `/MCID` unique "within its content stream" and §14.7.5.4 makes it "a
/// zero-based index into the array" the stream's parent-tree key names. The stream crosses byte
/// for byte, so the property that has to hold is that the array is carried at its own length and
/// in its own order — index 0 still names the element it named. Both ends move together, and the
/// key itself is the only thing renumbered.
#[test]
fn the_marked_content_identifiers_are_not_rewritten_and_the_array_still_indexes_them() {
    let first = tagged_document("A", "H1", "Start");
    let second = tagged_document("B", "H1", "Start");
    let (_, merged) = merge(&[(&first, "1"), (&second, "1")], false).expect("it merges");
    let read = Document::open_with_limits(merged, Limits::DEFAULT).expect("re-read");
    let catalog = read.catalog().expect("a catalog");
    let root = read.get_key(&catalog, "StructTreeRoot");
    let root = root.as_dict().expect("a structure tree root");
    let tree = read.get_key(root, "ParentTree");
    let tree = tree.as_dict().expect("§14.7.5.4's parent tree");

    for (index, page) in support::page_dictionaries(&read).iter().enumerate() {
        // The source stated 7 and the output states its own key, which is the whole renumbering.
        let key = read
            .get_key(page, "StructParents")
            .as_integer()
            .expect("the carried page states a key");
        assert_eq!(
            key,
            i64::try_from(index).expect("two pages"),
            "the keys are the output's, assigned in page order"
        );
        let entry = pdf_syntax::tree::lookup_unresolved(
            tree,
            &pdf_syntax::tree::TreeKey::Number(key),
            &|value| read.resolve(value),
        )
        .expect("the key resolves");
        let Object::Array(items) = entry else {
            panic!("a content stream's parent-tree value is an array: {entry:?}");
        };
        assert_eq!(
            items.len(),
            1,
            "the source's array was one element long and the index is preserved"
        );
        // The stream's own `/MCID 0` therefore still selects a structure element, and it is the
        // one whose `/Pg` is this page.
        let element = items
            .first()
            .and_then(Object::as_reference)
            .expect("index 0");
        let Object::Dictionary(element) = read.get(element) else {
            panic!("index 0 names a structure element");
        };
        assert_eq!(
            element.get("Pg").and_then(Object::as_reference),
            page_id(&read, index),
            "and the element it names is on this page"
        );
    }
    // The identifier in the stream is untouched, which is what the two assertions above rest on.
    for page in support::page_dictionaries(&read) {
        let stream = read.get_key(&page, "Contents");
        let Object::Stream(stream) = stream else {
            panic!("a page states one content stream");
        };
        let bytes = read.decoded_stream_data(&stream).expect("it decodes");
        assert!(
            bytes.windows(6).any(|window| window == b"/MCID "),
            "the marked-content identifier crossed with the stream"
        );
    }
}

/// A parent-tree value the source states out of line is carried as the array it names, not as a
/// one-long array of nothing.
///
/// §7.3.10: "[e]xcept where documented to the contrary, any object value may be a direct or an
/// indirect reference; the semantics are equivalent". So §14.7.5.4's "array of indirect
/// references to the sequences' parent structure elements" is that array whether the number tree
/// holds it or names it, and a carry that reads only the direct form writes a value indexing
/// nothing — which is what an assistive processor, and nothing else, would have found (ADR
/// 0838). Most of the corpus's tagged documents state it this way, and `mutool show` on a
/// carried piece is where it was seen.
#[test]
fn a_parent_tree_value_stated_out_of_line_is_carried_as_the_array_it_names() {
    let first = tagged_document_with("A", "H1", "Start", ParentTreeValue::OutOfLine);
    let second = tagged_document_with("B", "H1", "Start", ParentTreeValue::OutOfLine);
    let (_, merged) = merge(&[(&first, "1"), (&second, "1")], false).expect("it merges");
    let read = Document::open_with_limits(merged, Limits::DEFAULT).expect("re-read");
    let catalog = read.catalog().expect("a catalog");
    let root = read.get_key(&catalog, "StructTreeRoot");
    let root = root.as_dict().expect("a structure tree root");
    let tree = read.get_key(root, "ParentTree");
    let tree = tree.as_dict().expect("§14.7.5.4's parent tree");

    for (index, page) in support::page_dictionaries(&read).iter().enumerate() {
        let key = read
            .get_key(page, "StructParents")
            .as_integer()
            .expect("the carried page states a key");
        let entry = pdf_syntax::tree::lookup_unresolved(
            tree,
            &pdf_syntax::tree::TreeKey::Number(key),
            &|value| read.resolve(value),
        )
        .expect("the key resolves");
        let Object::Array(items) = read.resolve(&entry) else {
            panic!("a content stream's parent-tree value is an array: {entry:?}");
        };
        assert_eq!(
            items.len(),
            1,
            "the source's array was one element long and the index is preserved"
        );
        let element = items
            .first()
            .and_then(Object::as_reference)
            .expect("index 0 is an indirect reference rather than §7.3.10's null");
        let Object::Dictionary(element) = read.get(element) else {
            panic!("index 0 names a structure element");
        };
        assert_eq!(
            element.get("Pg").and_then(Object::as_reference),
            page_id(&read, index),
            "and the element it names is on this page"
        );
    }
}

/// The object number of the page at this index, for the `/Pg` comparison above.
fn page_id(document: &Document, index: usize) -> Option<ObjectId> {
    Pages::new(document).get(index).and_then(|page| page.id)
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

/// A null key in a source's name tree does not reach the merged document's.
///
/// Errata Collection 3's Issue #307 adds *Keys shall not be the null object.* to Table 36's
/// `/Names` row — a prohibition on whoever writes the file. This tree meets it by construction:
/// `pdf_syntax::tree`'s reader drops a null key's pair, and `filing::tree_root`, the one place a
/// §7.9.6 node is written, takes its keys as bytes. The end-to-end assertion is here because
/// neither half alone says a null cannot *cross* (ADR 1211).
#[test]
fn a_sources_null_name_tree_key_does_not_cross_into_the_merge() {
    let source = null_key_document();
    let second = std::fs::read(committed(FIRST)).expect("a committed document");
    let (_, merged) = merge(&[(&source, "1"), (&second, "1")], false).expect("merged");
    let document = Document::open(merged).expect("the merge opens");

    let keys = tree_keys(&document);
    assert!(
        !keys.iter().any(|key| matches!(key, Object::Null)),
        "no key of a written tree is the null object: {keys:?}"
    );
    let strings: BTreeSet<Vec<u8>> = keys
        .iter()
        .filter_map(|key| key.as_string().map(<[u8]>::to_vec))
        .collect();
    assert!(
        strings.contains(&b"aa"[..]) && strings.contains(&b"ac"[..]),
        "the pairs either side of the null keep their own keys: {strings:?}"
    );
}

/// A merge states no `/Info` unless the caller states one, and states exactly what they state.
///
/// §14.3.3's entries are claims about *the document*, and the merged document was made by no
/// source's producer at no source's creation time — so carrying a source's would write a false
/// claim, and deriving one would invent a producer. `doc/questions/A55`'s rule, that a
/// derivation is never a default, is what the empty half asserts (ADR 1212, ADR 0821 section 9).
#[test]
fn a_merge_states_only_the_information_the_caller_states() {
    let first = std::fs::read(committed(FIRST)).expect("a committed document");
    let second = std::fs::read(committed(SECOND)).expect("a committed document");

    let (_, bare) = merge(&[(&first, "1"), (&second, "1")], false).expect("merged");
    let bare = Document::open(bare).expect("the merge opens");
    assert!(
        bare.trailer().get("Info").is_none(),
        "with nothing stated the merged document states no /Info, whatever its sources state"
    );

    let (_, stated) = merge_stating(
        &[(&first, "1"), (&second, "1")],
        false,
        &[
            InfoEntry {
                key: "Title".to_owned(),
                value: Some("a merged document".to_owned()),
            },
            InfoEntry {
                key: "Trapped".to_owned(),
                value: Some("Unknown".to_owned()),
            },
        ],
    )
    .expect("merged");
    let stated = Document::open(stated).expect("the merge opens");
    let info = stated.trailer().get("Info").cloned().expect("an /Info");
    let info = stated.resolve(&info);
    let info = info.as_dict().expect("a document information dictionary");
    assert_eq!(
        info.get("Title")
            .and_then(Object::as_string)
            .map(<[u8]>::to_vec),
        Some(pdf_syntax::text_string::encode_text_string(
            "a merged document"
        )),
        "§14.3.3: \"the value associated with any such key shall be a text string\""
    );
    assert_eq!(
        info.get("Trapped")
            .and_then(Object::as_name)
            .and_then(pdf_syntax::object::Name::as_str),
        Some("Unknown"),
        "Table 349: \"This shall be the name True , not the boolean value true .\""
    );
    assert_eq!(info.len(), 2, "and nothing was derived from the sources");
}

/// A key outside Table 349, or a value outside its type, is refused by name.
#[test]
fn a_merge_refuses_an_information_entry_table_349_does_not_define() {
    let first = std::fs::read(committed(FIRST)).expect("a committed document");
    let error = merge_stating(
        &[(&first, "1")],
        false,
        &[InfoEntry {
            key: "Producer ".to_owned(),
            value: Some("nobody".to_owned()),
        }],
    )
    .expect_err("a key Table 349 does not define");
    assert!(
        matches!(&error, Refusal::Pattern(detail) if detail.contains("Table 349")),
        "{error:?}"
    );
}

/// A merged document stating a date states §14.3.2's packet beside it, saying the same instant.
///
/// §14.3.4's first rule binds a processor creating a new document: "[w]hen writing the time and
/// date of creation for the first time, typically when a new document is created, a PDF
/// processor shall ensure that the data in the document information dictionary and the document
/// level metadata stream -if both are written -are fully equivalent." The two texts spell an
/// instant differently, so what is asserted is that they name the same one (ADR 1212).
#[test]
fn a_stated_date_is_written_into_both_of_the_clauses_two_sources() {
    let first = std::fs::read(committed(FIRST)).expect("a committed document");
    let (_, merged) = merge_stating(
        &[(&first, "1")],
        false,
        &[
            InfoEntry {
                key: "CreationDate".to_owned(),
                value: Some("D:20260922114500+02'00".to_owned()),
            },
            InfoEntry {
                key: "ModDate".to_owned(),
                value: Some("D:20260922114500Z".to_owned()),
            },
        ],
    )
    .expect("merged");
    let document = Document::open(merged).expect("the merge opens");

    let catalog = document.catalog().expect("a catalog");
    let metadata = document.get_key(&catalog, "Metadata");
    let metadata = metadata.as_stream().expect("§14.3.2's stream");
    let packet = String::from_utf8(metadata.data.to_vec()).expect("an XMP packet is XML text");
    assert!(
        packet.contains("<xmp:CreateDate>2026-09-22T11:45:00+02:00</xmp:CreateDate>"),
        "the same instant the /CreationDate states: {packet}"
    );
    assert!(
        packet.contains("<xmp:ModifyDate>2026-09-22T11:45:00Z</xmp:ModifyDate>"),
        "the same instant the /ModDate states: {packet}"
    );
    assert_eq!(
        metadata
            .dict
            .get("Subtype")
            .and_then(Object::as_name)
            .and_then(pdf_syntax::object::Name::as_str),
        Some("XML"),
        "Table 347's /Subtype: \"( Required ) The type of metadata stream that this dictionary \
         describes; shall be XML .\""
    );
}

/// §14.12's hierarchy does not cross a merge, and neither does the back-pointer to it.
///
/// `tests/split.rs`'s reasoning at the other writer: Table 31 permits a page's `/DPart` only
/// where the page is in some `DPart`'s range — "( Required, if this page is within the range of a
/// `DPart`, not permitted otherwise; PDF 2.0 )" — and the merged catalog states no `/DPartRoot`.
/// The warning names what was left behind (ADR 1461).
#[test]
fn a_merged_page_states_no_document_part_the_merge_does_not_carry() {
    let parts = support::document_parts();
    let first = std::fs::read(committed(FIRST)).expect("a committed document");
    let (report, bytes) = merge(&[(&parts, "1-end"), (&first, "1")], false).expect("it merges");
    let merged = Document::open(bytes).expect("the merged file opens");
    assert_eq!(Pages::new(&merged).len(), 3);
    assert!(
        !support::states_document_parts(&merged),
        "a merged page states a /DPart, or the catalog a /DPartRoot"
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("DPartRoot")),
        "the report names the hierarchy it left behind: {:?}",
        report.warnings
    );
}

/// Web capture's content database does not cross a merge, and the report says so.
///
/// `tests/split.rs`'s reasoning at the other writer: §14.10.1 records the database beside a
/// `/SpiderInfo` the merged catalog does not carry (ADR 1461). These PDF 1.7 inputs check the
/// product's deliberate omission/reporting policy, not a PDF 2.0 writer requirement.
/// A colliding digital identifier would otherwise be renamed `key (2)`, which is no longer
/// §14.10.3.3's MD5 of anything.
#[test]
fn a_merge_carries_no_web_capture_database() {
    let capture = support::web_capture();
    let first = std::fs::read(committed(FIRST)).expect("a committed document");
    let (report, bytes) =
        merge(&[(&capture, "1"), (&capture, "1"), (&first, "1")], false).expect("it merges");
    let merged = Document::open(bytes).expect("the merged file opens");
    assert_eq!(support::web_capture_trees(&merged), [] as [&str; 0]);
    let named = report
        .warnings
        .iter()
        .filter(|warning| warning.detail.contains("§14.10.3.1"))
        .count();
    assert_eq!(
        named, 4,
        "each of the two sources stating both trees is named once per tree: {:?}",
        report.warnings
    );
}

/// A source's name tree past the walk's bound is carried as far as the walk read it, and the
/// report says the rest is not: a shorter tree written as though it were the whole is the silent
/// stop review 2497's D05 names (ADR 5689).
#[test]
fn a_merge_names_a_name_tree_cut_at_the_walks_bound() {
    let cut = support::cut_name_tree();
    let first = std::fs::read(committed(FIRST)).expect("a committed document");
    let (report, _) = merge(&[(&cut, "1"), (&first, "1")], false).expect("it merges");
    let named: Vec<&str> = report
        .warnings
        .iter()
        .map(|warning| warning.detail.as_str())
        .filter(|detail| detail.contains("/Names /Dests was read only as far as"))
        .collect();
    assert_eq!(named.len(), 1, "{:?}", report.warnings);
    assert!(named[0].contains("syntax/tree-key-bytes"), "{named:?}");
}

/// Entries every metadata test below states: one of each of Table 349's shapes.
fn stated_entries() -> Vec<InfoEntry> {
    [
        ("Title", "A merged document"),
        ("Author", "An operator"),
        ("Producer", "This suite"),
        ("CreationDate", "D:20261001120000+02'00"),
    ]
    .into_iter()
    .map(|(key, value)| InfoEntry {
        key: key.to_owned(),
        value: Some(value.to_owned()),
    })
    .collect()
}

/// A merged file of an earlier version states each entry in both sources, and they agree.
///
/// The dictionary is not deprecated before PDF 2.0, so it carries every entry; §14.3.2's packet
/// beside it states each one's Table 349 counterpart — NOTE 1's `dc:title`, NOTE 2's
/// `dc:creator`, NOTE 6's `pdf:Producer`, NOTE 7's `xmp:CreateDate` — and §14.3.4's first rule
/// makes the date "fully equivalent" in the two (ADR 1473).
#[test]
fn a_merged_files_information_dictionary_and_packet_agree() {
    let one = support::with_metadata("1.7", None, None);
    let (_, bytes) =
        merge_stating(&[(&one, "1"), (&one, "1")], false, &stated_entries()).expect("merged");
    let merged = Document::open(bytes.clone()).expect("the merge opens");
    let packet = support::document_packet(&merged).expect("the catalog names a packet");
    for (key, namespace, local) in [
        ("Title", pdf_model::xmp::DC, "title"),
        ("Author", pdf_model::xmp::DC, "creator"),
        ("Producer", pdf_model::xmp::PDF, "Producer"),
    ] {
        let stated = support::info_text(&merged, key);
        assert!(stated.is_some(), "/{key} is in the dictionary");
        assert_eq!(stated.as_deref(), packet.text(namespace, local), "/{key}");
    }
    assert_eq!(
        support::info_text(&merged, "CreationDate").as_deref(),
        Some("D:20261001120000+02'00")
    );
    assert_eq!(
        packet.text(pdf_model::xmp::XMP, "CreateDate"),
        Some("2026-10-01T12:00:00+02:00")
    );
    support::assert_file_structure(&bytes, "the merged file");
}

/// A merged PDF 2.0 file states the deprecated entries in §14.3.2's packet alone.
///
/// §14.3.1: "Except for the `CreationDate` and `ModDate` entries, the use of the document
/// information dictionary for document metadata is deprecated in PDF 2.0." The output states the
/// highest version a source claims, so one 2.0 source makes it a 2.0 file, and the dictionary
/// keeps the date alone.
#[test]
fn a_merged_pdf_2_0_file_states_the_deprecated_entries_in_the_packet_alone() {
    let earlier = support::with_metadata("1.7", None, None);
    let later = support::with_metadata("2.0", None, None);
    let (_, bytes) =
        merge_stating(&[(&earlier, "1"), (&later, "1")], false, &stated_entries()).expect("merged");
    let merged = Document::open(bytes.clone()).expect("the merge opens");
    assert_eq!(
        merged.version(),
        Some(pdf_syntax::Version { major: 2, minor: 0 })
    );
    for key in ["Title", "Author", "Producer"] {
        assert_eq!(
            support::info_text(&merged, key),
            None,
            "/{key} left the dictionary"
        );
    }
    assert_eq!(
        support::info_text(&merged, "CreationDate").as_deref(),
        Some("D:20261001120000+02'00")
    );
    let packet = support::document_packet(&merged).expect("the catalog names a packet");
    assert_eq!(
        packet.text(pdf_model::xmp::DC, "title"),
        Some("A merged document")
    );
    assert_eq!(
        packet.text(pdf_model::xmp::DC, "creator"),
        Some("An operator")
    );
    assert_eq!(
        packet.text(pdf_model::xmp::PDF, "Producer"),
        Some("This suite")
    );
    assert_eq!(
        packet.text(pdf_model::xmp::XMP, "CreateDate"),
        Some("2026-10-01T12:00:00+02:00")
    );
    support::assert_file_structure(&bytes, "the merged file");
}

/// A one-page tagged document in the standard structure namespace for PDF 2.0: a root listing
/// the namespace, one `Document` and one `P` under it, each naming it through `/NS`.
fn tagged_pdf_2_0(identifier: &str) -> Vec<u8> {
    let content = "/P << /MCID 0 >> BDC\nEMC\n";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R /MarkInfo << /Marked true \
         >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 4 0 R /StructParents 0 >>\nendobj\n\
         4 0 obj\n<< /Length {len} >>\nstream\n{content}endstream\nendobj\n\
         5 0 obj\n<< /Type /StructTreeRoot /K [6 0 R] /ParentTree << /Nums [0 [7 0 R]] >> \
         /ParentTreeNextKey 1 /Namespaces [8 0 R] >>\nendobj\n\
         6 0 obj\n<< /Type /StructElem /S /Document /NS 8 0 R /P 5 0 R /K [7 0 R] >>\nendobj\n\
         7 0 obj\n<< /Type /StructElem /S /P /NS 8 0 R /P 6 0 R /Pg 3 0 R /K [0] \
         /ID ({identifier}) >>\nendobj\n\
         8 0 obj\n<< /Type /Namespace /NS (http://iso.org/pdf2/ssn) >>\nendobj\n",
        len = content.len(),
    );
    let mut out = String::from("%PDF-2.0\n");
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

/// The structure tree root's children, resolved, with each one's `/S`.
fn root_children(document: &Document) -> Vec<pdf_syntax::Dictionary> {
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "StructTreeRoot");
    let root = root.as_dict().expect("a structure tree root");
    match document.get_key(root, "K") {
        Object::Array(items) => items
            .iter()
            .filter_map(|item| document.resolve(item).as_dict().cloned())
            .collect(),
        Object::Dictionary(one) => vec![one],
        _ => Vec::new(),
    }
}

/// Two sources each holding a PDF 2.0 `Document` merge into a root holding exactly one.
///
/// Annex L: "Elements in the standard structure namespace for PDF 2.0 shall not have child or
/// parent elements in the standard structure namespace for PDF 2.0 that are not explicitly listed
/// in Table L.2", and Table L.2's first row gives `StructTreeRoot` the child `Document` at `1`. The
/// same table lists `Document` among a `Document`'s children at `0..n`, and Table 364's EXAMPLE 2
/// is the shape — "the PDF at the top level is one document containing several documents" — so
/// the two cross as the producers typed them, inside one `Document` of their namespace whose
/// `/P` is the root and which is theirs (ADR 1474).
#[test]
fn two_pdf_2_0_documents_are_written_inside_one() {
    let first = tagged_pdf_2_0("A");
    let second = tagged_pdf_2_0("B");
    let (report, bytes) = merge(&[(&first, "1"), (&second, "1")], false).expect("it merges");
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("Annex L")),
        "the wrapping is said: {:?}",
        report.warnings
    );
    let merged = Document::open(bytes.clone()).expect("the merge opens");
    let tops = root_children(&merged);
    assert_eq!(tops.len(), 1, "Table L.2: the root holds one Document");
    let wrapper = &tops[0];
    let tree = pdf_model::structure::Tree::of(&merged).expect("a structure tree");
    assert_eq!(
        tree.standard_role(&merged, wrapper),
        Some(pdf_model::structure::StandardType::Document)
    );
    assert!(tree.in_pdf_2_0_namespace(&merged, wrapper));
    let Object::Array(children) = merged.get_key(wrapper, "K") else {
        panic!("the wrapper states its children");
    };
    assert_eq!(children.len(), 2);
    let catalog = merged.catalog().expect("a catalog");
    let root_ref = catalog.get("StructTreeRoot").cloned();
    assert_eq!(wrapper.get("P").cloned(), root_ref, "its /P is the root");
    for child in children.iter() {
        let element = merged.resolve(child);
        let element = element.as_dict().expect("an element");
        assert!(tree.in_pdf_2_0_namespace(&merged, element));
        assert_eq!(
            tree.standard_role(&merged, element),
            Some(pdf_model::structure::StandardType::Document),
            "a source's Document crosses as its producer typed it"
        );
        let parent = merged.resolve(element.get("P").expect("Table 355's /P"));
        assert_eq!(parent.as_dict(), Some(wrapper), "and names the wrapper");
    }
    let check = support::check_structure(&merged);
    assert!(check.faults.is_empty(), "{:?}", check.faults);
    assert_eq!(check.resolved_pages, 2);

    let judged = pdf_archive::check(&merged, pdf_archive::Target::Two(pdf_archive::Level::A));
    for judgement in &judged.judgements {
        if matches!(
            judgement.id,
            "logical-structure/structure-tree-root"
                | "logical-structure/role-map-terminates-at-a-standard-type"
        ) {
            assert_eq!(
                judgement.outcome,
                pdf_archive::Outcome::Met,
                "{}",
                judgement.id
            );
        }
    }
    support::assert_file_structure(&bytes, "the merged file");
}

/// The pages a depth-first walk of the structure tree meets, by index, in the order it meets
/// them — §14.8.2.5.1: "Logical content order ... shall be defined by a depth-first traversal of
/// the document's logical structure hierarchy." Each element's `/Pg` stands for the content
/// items under it, which in these fixtures are one marked-content sequence each.
fn pages_in_logical_order(document: &Document) -> Vec<usize> {
    fn walk(
        document: &Document,
        element: &pdf_syntax::Dictionary,
        pages: &[ObjectId],
        out: &mut Vec<usize>,
    ) {
        if let Some(page) = element.get("Pg").and_then(Object::as_reference)
            && let Some(index) = pages.iter().position(|id| *id == page)
        {
            out.push(index);
        }
        let kids = match document.get_key(element, "K") {
            Object::Array(items) => items.iter().cloned().collect(),
            other => vec![other],
        };
        for kid in &kids {
            if kid.as_reference().is_some()
                && let Some(child) = document.resolve(kid).as_dict()
                && child
                    .get("Type")
                    .and_then(Object::as_name)
                    .is_none_or(|name| name.as_bytes() == b"StructElem")
            {
                walk(document, child, pages, out);
            }
        }
    }
    let pages: Vec<ObjectId> = (0..Pages::new(document).len())
        .filter_map(|index| page_id(document, index))
        .collect();
    let mut out = Vec::new();
    for top in root_children(document) {
        walk(document, &top, &pages, &mut out);
    }
    out
}

/// A PDF 2.0 `Document` from one source beside another source's PDF 1.7 elements is one child of
/// the root, a PDF 2.0 `Document` holding both (review 2370 T03 (a), ADR 9095).
///
/// Table L.2's first row gives `StructTreeRoot` one child, `Document`, and ISO 14289-2 section
/// 8.2.5.2 reads it as "a single Document structure element as its only child". The PDF 1.7
/// source's `Document` is in the default namespace, outside the annex's rules, which bind
/// elements "in the standard structure namespace for PDF 2.0", so it may be a child of the
/// wrapper as written.
#[test]
fn a_pdf_2_0_document_beside_pdf_1_7_elements_is_written_with_them_inside_one() {
    let first = tagged_pdf_2_0("A");
    let second = tagged_document("B", "H1", "Start");
    let (report, bytes) = merge(&[(&first, "1"), (&second, "1")], false).expect("it merges");
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("Annex L")
                && warning.detail.contains("1 of them PDF 2.0 Document")),
        "the wrapping, and that it holds the other source's element, are said: {:?}",
        report.warnings
    );
    let merged = Document::open(bytes.clone()).expect("the merge opens");
    let tops = root_children(&merged);
    assert_eq!(tops.len(), 1, "Table L.2: the root holds one Document");
    let tree = pdf_model::structure::Tree::of(&merged).expect("a structure tree");
    assert!(tree.in_pdf_2_0_namespace(&merged, &tops[0]));
    assert_eq!(
        tree.standard_role(&merged, &tops[0]),
        Some(pdf_model::structure::StandardType::Document)
    );
    let Object::Array(children) = merged.get_key(&tops[0], "K") else {
        panic!("the wrapper states its children");
    };
    let in_pdf_2_0: Vec<bool> = children
        .iter()
        .filter_map(|child| merged.resolve(child).as_dict().cloned())
        .map(|child| tree.in_pdf_2_0_namespace(&merged, &child))
        .collect();
    assert_eq!(
        in_pdf_2_0,
        [true, false],
        "the first source's Document, then the second's, each crossing in its own namespace"
    );
    assert_eq!(pages_in_logical_order(&merged), [0, 1]);
    let check = support::check_structure(&merged);
    assert!(check.faults.is_empty(), "{:?}", check.faults);
    support::assert_file_structure(&bytes, "the merged file");
}

/// Sources A and C hold PDF 2.0 `Document`s and B, between them, PDF 1.7 elements: the root holds
/// one `Document`, and a depth-first walk of it meets A's content, then B's, then C's — the page
/// order the merge was asked for (review 2370 T03 (b), ADR 9095). §14.8.2.5.1 makes that walk the
/// logical content order, so a wrapper holding A and C with B after it would read the merge as
/// A, C, B.
#[test]
fn a_merge_of_a_c_and_b_between_them_reads_in_the_order_it_was_merged() {
    let first = tagged_pdf_2_0("A");
    let between = tagged_document("B", "H1", "Start");
    let last = tagged_pdf_2_0("C");
    let (_, bytes) =
        merge(&[(&first, "1"), (&between, "1"), (&last, "1")], false).expect("it merges");
    let merged = Document::open(bytes.clone()).expect("the merge opens");
    assert_eq!(root_children(&merged).len(), 1, "Table L.2: one Document");
    assert_eq!(pages_in_logical_order(&merged), [0, 1, 2]);
    let check = support::check_structure(&merged);
    assert!(check.faults.is_empty(), "{:?}", check.faults);
    assert_eq!(check.resolved_pages, 3);
    support::assert_file_structure(&bytes, "the merged file");
}

/// Elements in PDF 1.7's namespace are outside Annex L, and a merge of two such roots is
/// left as the sources wrote them: one top-level element each.
#[test]
fn documents_outside_the_pdf_2_0_namespace_are_not_wrapped() {
    let first = tagged_document("A", "H1", "Start");
    let second = tagged_document("B", "H1", "Start");
    let (_, bytes) = merge(&[(&first, "1"), (&second, "1")], false).expect("it merges");
    let merged = Document::open(bytes).expect("the merge opens");
    assert_eq!(root_children(&merged).len(), 2);
}

/// ADR 8672: §12.4.2's ranges are carried as the producer stated them — Table 161's `/S` and `/St`
/// — and not as this reader's spelling of them. `/S /R /St 4000` passes ADR 3967's bound on Roman
/// numerals, which this reader spells in decimal; written as `/P (4000)`, that bound would be
/// frozen into the merged file for every later reader. The twin `/St 4` is within the bound and is
/// written the same way (trap 8).
#[test]
fn a_label_past_this_reader_s_bound_is_merged_as_its_producer_stated_it() {
    for start in [4000_i64, 4] {
        let source = support::labelled_pages(2, &format!("<< /S /R /St {start} >>"));
        let (_, merged) = merge(&[(&source, "1-2")], false).expect("it merges");
        let read = Document::open_with_limits(merged, Limits::DEFAULT).expect("it opens");
        assert_eq!(
            support::stated_label_ranges(&read),
            vec![
                (Some(b"R".to_vec()), Some(start), None),
                (Some(b"R".to_vec()), Some(start + 1), None),
            ],
            "/S /R /St {start}: each page restates its range's style and its own value"
        );
    }
}

/// Two sources whose one field states the same value, an array of thirty objects each naming the
/// next twice (ISO 32000-2 §7.3.10): the comparison §12.7.4.2 asks for reads each pair of objects
/// once and not once for each of the 2^30 paths to the last, and finds them the same.
#[test]
fn a_value_whose_arrays_name_one_another_is_compared_once() {
    let document = |last: &str| {
        let mut body = String::from(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 0 Tf 0 g) >> >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
             4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
             5 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Ch /T (Name) /V 6 0 R /Rect [10 10 190 40] /F 4 /P 3 0 R >>\nendobj\n",
        );
        for id in 6..35 {
            let next = id + 1;
            let _ = write!(body, "{id} 0 obj\n[{next} 0 R {next} 0 R]\nendobj\n");
        }
        let _ = write!(body, "35 0 obj\n{last}\nendobj\n");
        with_cross_reference(&body)
    };
    let (report, _) = merge(&[(&document("(a)"), "1"), (&document("(a)"), "1")], false)
        .expect("one value in two sources is one field");
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("§12.7.4.2")),
        "{:?}",
        report.warnings
    );
    assert!(matches!(
        merge(&[(&document("(a)"), "1"), (&document("(b)"), "1")], false),
        Err(Refusal::FieldCollision { .. })
    ));
}

/// Two forms whose equal values are nested arrays with the references on alternate levels, so
/// that no two of them meet: the comparison is held to a count and the values are then not shown
/// to be the same, which §12.7.4.2's `shall` refuses.
#[test]
fn a_value_whose_references_never_meet_is_compared_to_a_bound() {
    let document = |offset: usize| {
        let mut body = String::from(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
             4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n",
        );
        let value = if offset == 0 {
            "6 0 R"
        } else {
            "[6 0 R 6 0 R]"
        };
        let _ = write!(
            body,
            "5 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Ch /T (Name) /V {value} /Rect [10 10 190 40] /F 4 /P 3 0 R >>\nendobj\n"
        );
        // Each object is two levels of the thirty, less the one the second document wrote above.
        for id in 6..20 {
            let next = id + 1;
            let _ = write!(
                body,
                "{id} 0 obj\n[[{next} 0 R {next} 0 R] [{next} 0 R {next} 0 R]]\nendobj\n"
            );
        }
        let last = if offset == 0 {
            "[[(a) (a)] [(a) (a)]]"
        } else {
            "[(a) (a)]"
        };
        let _ = write!(body, "20 0 obj\n{last}\nendobj\n");
        with_cross_reference(&body)
    };
    assert!(matches!(
        merge(&[(&document(0), "1"), (&document(1), "1")], false),
        Err(Refusal::FieldCollision { .. })
    ));
}

/// A one-page document whose catalog states `catalog` and whose page has one link annotation
/// stating `link`, with `more` the objects from number 6 on.
fn linking_document(catalog: &str, link: &str, more: &[&str]) -> Vec<u8> {
    let mut body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R {catalog} >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Link /Rect [10 10 190 40] {link} >>\nendobj\n"
    );
    for (index, object) in more.iter().enumerate() {
        let _ = write!(
            body,
            "{} 0 obj\n{object}\nendobj\n",
            index.saturating_add(6)
        );
    }
    with_cross_reference(&body)
}

/// §7.3.10 lets any value be an indirect reference, a destination's name and an action's type
/// among them, so the second source's link still lands on its own page after its name was given
/// up to the first's; the string's own object is left as it was for whatever else names it.
#[test]
fn a_destination_named_through_a_reference_is_renamed_with_the_rest() {
    let catalog = "/Names << /Dests << /Names [(chap1) [3 0 R /Fit]] >> >>";
    let direct = linking_document(catalog, "/Dest (chap1)", &[]);
    for link in [
        "/Dest 6 0 R",
        "/A << /S /GoTo /D 6 0 R >>",
        "/A << /S 7 0 R /D (chap1) >>",
    ] {
        let through = linking_document(catalog, link, &["(chap1)", "/GoTo"]);
        let (_, merged) = merge(&[(&direct, "1"), (&through, "1")], false).expect("it merges");
        let read = Document::open_with_limits(merged, Limits::DEFAULT).expect("it opens");
        let pages = Pages::new(&read);
        for index in 0..2 {
            let page = pages.get(index).expect("a page");
            let annotations = read.get_key(&page.dict, "Annots");
            let link = read.resolve(&annotations.as_array().expect("annotations")[0]);
            let link = link.as_dict().expect("a link");
            let target = if link.get("Dest").is_some() {
                pdf_model::destination::Destination::read(
                    &read,
                    link.get("Dest").expect("just asked"),
                )
            } else {
                let action = read.get_key(link, "A");
                pdf_model::destination::Destination::of_go_to(
                    &read,
                    action.as_dict().expect("an action"),
                )
            };
            assert_eq!(
                target.and_then(|target| target.page_index(&read, &pages)),
                Some(index),
                "page {index}'s link"
            );
        }
    }
}

/// §8.11.4.3's Table 99 gives an absent `/Intent` the value `View`. Under the first source's
/// `/Design` the second's hidden `View` layer has "no effect on visibility" (§8.11.2.3), so a
/// source that said nothing is told; and one that says nothing first has decided `View`.
#[test]
fn a_source_silent_on_an_intent_has_said_view() {
    let layers = |intent: &str| {
        linking_document(
            &format!("/OCProperties << /OCGs [6 0 R] /D << /OFF [6 0 R] {intent} >> >>"),
            "",
            &[&format!("<< /Type /OCG /Name (layer {intent}) >>")],
        )
    };
    let (silent, view, design) = (
        layers(""),
        layers("/Intent /View"),
        layers("/Intent /Design"),
    );
    let told = |inputs: [&[u8]; 2]| {
        let (report, _) = merge(&[(inputs[0], "1"), (inputs[1], "1")], false).expect("it merges");
        report
            .warnings
            .iter()
            .filter(|warning| warning.detail.contains("/Intent is one value"))
            .map(|warning| warning.source)
            .collect::<Vec<_>>()
    };
    assert_eq!(told([&design, &silent]), [1]);
    assert_eq!(told([&silent, &design]), [1]);
    assert_eq!(told([&silent, &view]), [] as [usize; 0]);
}

/// §12.6.4.8: without a `/Base` a partial URI is relative "to the location of the document
/// itself", so a source that states no `/URI` is told that another's `/Base` now answers for it,
/// whichever of the two comes first.
#[test]
fn a_source_with_no_base_uri_is_told_of_the_one_kept() {
    let link = "/A << /S /URI /URI (a.html) >>";
    let based = linking_document("/URI << /Base (http://example.com/) >>", link, &[]);
    let silent = linking_document("", link, &[]);
    for (inputs, told) in [([&based, &silent], 1), ([&silent, &based], 0)] {
        let (report, _) = merge(&[(inputs[0], "1"), (inputs[1], "1")], false).expect("it merges");
        let said: Vec<usize> = report
            .warnings
            .iter()
            .filter(|warning| warning.detail.contains("§12.6.4.8"))
            .map(|warning| warning.source)
            .collect();
        assert_eq!(said, [told]);
    }
}

/// Table 224's `/DA` and `/Q` are each document's default for its own fields, and Table 228 has a
/// field inherit them. After a merge each field still comes under the values it came under: the
/// second form's own are on its root fields, an unstated `/Q` being 0, and a field that states
/// one keeps it.
#[test]
fn each_source_s_fields_keep_the_defaults_they_inherited() {
    let form = |name: &str, defaults: &str, own: &str| {
        linking_document(
            &format!("/AcroForm << /Fields [6 0 R] {defaults} >>"),
            "",
            &[
                &format!("<< /FT /Tx /T ({name}) {own} /Kids [7 0 R] >>"),
                "<< /Type /Annot /Subtype /Widget /Rect [10 50 190 80] /P 3 0 R /Parent 6 0 R >>",
            ],
        )
    };
    let shown = |bytes: Vec<u8>| {
        String::from_utf8(bytes)
            .expect("text")
            .replace("/Annots [5 0 R]", "/Annots [7 0 R]")
            .into_bytes()
    };
    let first = shown(form("one", "/Q 2 /DA (/F 9 Tf)", ""));
    for (defaults, own, alignment, appearance) in [
        ("/DA (/G 7 Tf)", "", 0, "/G 7 Tf"),
        ("/Q 1 /DA (/F 9 Tf)", "", 1, "/F 9 Tf"),
        ("/DA (/G 7 Tf)", "/Q 1", 1, "/G 7 Tf"),
        ("/Q 2 /DA (/G 7 Tf)", "/DA (/H 5 Tf)", 2, "/H 5 Tf"),
    ] {
        let second = shown(form("two", defaults, own));
        let (report, merged) = merge(&[(&first, "1"), (&second, "1")], false).expect("it merges");
        let read = Document::open_with_limits(merged, Limits::DEFAULT).expect("it opens");
        let catalog = read.catalog().expect("a catalog");
        let form = read.get_key(&catalog, "AcroForm");
        let form = form.as_dict().expect("a form");
        let fields = read.get_key(form, "Fields");
        let under = |index: usize, key: &str| {
            let field = read.resolve(&fields.as_array().expect("fields")[index]);
            let own = read.get_key(field.as_dict().expect("a field"), key);
            if own.is_null() {
                read.get_key(form, key)
            } else {
                own
            }
        };
        let text = |value: Object| value.as_string().map(<[u8]>::to_vec);
        assert_eq!(under(0, "Q").as_integer(), Some(2));
        assert_eq!(text(under(0, "DA")), Some(b"/F 9 Tf".to_vec()));
        assert_eq!(
            under(1, "Q").as_integer(),
            Some(alignment),
            "{defaults} {own}"
        );
        assert_eq!(text(under(1, "DA")), Some(appearance.as_bytes().to_vec()));
        assert!(
            report
                .warnings
                .iter()
                .any(|warning| warning.source == 1 && warning.detail.contains("Table 224")),
            "{:?}",
            report.warnings
        );
    }
}
