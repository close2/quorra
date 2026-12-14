//! What a k-wide DAG of references makes this crate's reference walks do, each case run alone in a
//! child process under a processor-time bound (review 2498's harness C8, ADR 4325; the walk is
//! its construction C2, ADR 4395).
//!
//! Every fixture is [`hostile_shapes::wide_dag`]: `levels` levels of `width` objects, each naming
//! every object of the level below. A walk that remembers nothing takes `width^levels` paths
//! through `width × levels` objects, and each finding below was one such walk. Every fixture is a
//! few kilobytes.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not open is a broken test, and saying so is its failure"
)]

use std::time::Duration;

use pdf_model::destination::Destination;
use pdf_model::optional_content::{self, OptionalContent, Presented, Visibility};
use pdf_model::page::Pages;
use pdf_syntax::{Document, Object, ObjectId};

use crate::hostile_shapes::{self, Bounds};

/// Five seconds of processor time: each walk below is a few hundred entries once ported.
fn bounds() -> Bounds {
    Bounds::new(Duration::from_secs(5), usize::MAX)
}

/// `n 0 R` for each of `numbers`, space-separated.
fn references(numbers: &[u32]) -> String {
    numbers
        .iter()
        .map(|number| format!("{number} 0 R"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A file: catalog 1 holding `catalog`, page tree 2 with one page 3 holding `page`, the optional
/// content group 4, and `rest` from object 5.
fn document(catalog: &str, page: &str, rest: Vec<Vec<u8>>) -> Document {
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>").into_bytes(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 1 1] {page} >>").into_bytes(),
        b"<< /Type /OCG /Name (A) >>".to_vec(),
    ];
    objects.extend(rest);
    Document::open(hostile_shapes::file(&objects, 1, "")).expect("the file opens")
}

/// The optional content properties every fixture here states: group 4, on.
const PROPERTIES: &str = "/OCProperties << /OCGs [4 0 R] /D << /Order [5 0 R] >> >>";

/// How many entries a presentation shows, nested ones included.
fn count(items: &[Presented]) -> usize {
    items
        .iter()
        .map(|item| match item {
            Presented::Group(_) => 1,
            Presented::Collection { children, .. } => count(children).saturating_add(1),
        })
        .sum()
}

/// Review 2491's Q05: `/Order` names a DAG of nested arrays, four wide and sixteen deep, read at
/// open. Each array is presented once, so the tree is at most the 64 arrays' worth.
#[test]
fn an_order_dag_is_presented_once_per_array() {
    let outcome = hostile_shapes::in_a_child(bounds(), || {
        let dag = hostile_shapes::wide_dag(5, 16, 4, |_, next| {
            if next.is_empty() {
                b"[4 0 R]".to_vec()
            } else {
                format!("[{}]", references(next)).into_bytes()
            }
        });
        let document = document(PROPERTIES, "", dag);
        let content = OptionalContent::read(&document).expect("the properties are read");
        let nodes = count(content.presentation());
        assert!(
            nodes <= 320,
            "{nodes} nodes presented: at most 64 arrays and their groups"
        );
        assert!(nodes > 0, "the first path is presented");
    });
    outcome.assert_within_bounds();
}

/// Review 2491's Q06: a membership dictionary whose `/VE` is a DAG of `/Or` arrays, two wide and
/// thirty deep, gathered for the layer panel. Group 4 is found, once.
#[test]
fn a_visibility_expression_dag_is_gathered_once_per_array() {
    let outcome = hostile_shapes::in_a_child(bounds(), || {
        let mut rest = vec![b"[]".to_vec(), b"<< /Type /OCMD /VE 7 0 R >>".to_vec()];
        rest.extend(hostile_shapes::wide_dag(7, 30, 2, |_, next| {
            if next.is_empty() {
                b"[/Or 4 0 R]".to_vec()
            } else {
                format!("[/Or {}]", references(next)).into_bytes()
            }
        }));
        let document = document(
            PROPERTIES,
            "/Resources << /Properties << /M 6 0 R >> >>",
            rest,
        );
        let page = Pages::new(&document).get(0).expect("one page");
        let groups = optional_content::groups_referenced_by(&document, &page);
        assert!(groups.contains(&ObjectId::new(4, 0)), "{groups:?}");
    });
    outcome.assert_within_bounds();
}

/// Review 2491's Q07: the same DAG of `/And` arrays, evaluated for one `BDC /OC`. Every operand is
/// group 4, on, so the content is drawn; each array is evaluated once.
#[test]
fn a_visibility_expression_dag_is_evaluated_once_per_array() {
    let outcome = hostile_shapes::in_a_child(bounds(), || {
        let mut rest = vec![b"[]".to_vec(), b"<< /Type /OCMD /VE 7 0 R >>".to_vec()];
        rest.extend(hostile_shapes::wide_dag(7, 30, 2, |_, next| {
            if next.is_empty() {
                b"[/And 4 0 R]".to_vec()
            } else {
                format!("[/And {}]", references(next)).into_bytes()
            }
        }));
        let document = document(PROPERTIES, "", rest);
        let content = OptionalContent::read(&document).expect("the properties are read");
        let visibility = content.visibility(&document, &Object::Reference(ObjectId::new(6, 0)));
        assert_eq!(visibility, Visibility::Visible);
    });
    outcome.assert_within_bounds();
}

/// A `/VE` that names itself as its operand is malformed, said once, not walked to the depth
/// bound.
#[test]
fn a_visibility_expression_naming_itself_is_malformed() {
    let document = document(
        PROPERTIES,
        "",
        vec![
            b"[]".to_vec(),
            b"<< /Type /OCMD /VE 7 0 R >>".to_vec(),
            b"[/Or 4 0 R 7 0 R]".to_vec(),
        ],
    );
    let content = OptionalContent::read(&document).expect("the properties are read");
    let visibility = content.visibility(&document, &Object::Reference(ObjectId::new(6, 0)));
    assert!(
        matches!(visibility, Visibility::Malformed(_)),
        "{visibility:?}"
    );
    assert_eq!(document.cuts(), Vec::new());
}

/// Review 2497's D01: an `/OpenAction` naming a structure element, under a DAG of elements sixteen
/// wide and eight deep, none of them on a page. The search for its page enters each element once.
#[test]
fn a_structure_destination_dag_is_searched_once_per_element() {
    let outcome = hostile_shapes::in_a_child(bounds(), || {
        let dag = hostile_shapes::wide_dag(5, 8, 16, |_, next| {
            format!("<< /S /P /K [{}] >>", references(next)).into_bytes()
        });
        let document = document("/OpenAction [5 0 R /Fit]", "", dag);
        let pages = Pages::new(&document);
        let destination = Destination::open_action(&document).expect("an /OpenAction");
        // §12.3.2.3: no page content identified, so the first page.
        assert_eq!(destination.page_index(&document, &pages), Some(0));
    });
    outcome.assert_within_bounds();
}

/// Review 2497's D07 (ADR 6118): a page-open chain of 255 `SetOCGState` actions, each naming one
/// shared `/State` array of 2^17 entries, a name and its references. Table 217 makes each action change the groups its
/// array names, so the chain states 2^17 changes 255 times over; read per action, that is 3.3×10^7
/// changes built from a file of about a mebibyte. The walk holds one allowance of array entries
/// (`model/action-array-entries`, 2^20): eight actions are read whole, the ninth is not performed
/// in part, and the cut is named.
#[test]
fn a_shared_array_named_by_every_action_of_a_chain_is_read_under_one_allowance() {
    let bounds = Bounds::new(Duration::from_secs(20), 256 << 20).counted_by(
        crate::counting_allocator::count_from_here,
        crate::counting_allocator::peak,
    );
    let outcome = hostile_shapes::in_a_child(bounds, || {
        let state = format!("[/OFF {}]", hostile_shapes::references(4, (1 << 17) - 1)).into_bytes();
        let next = hostile_shapes::references(7, 254);
        let document = document(
            "",
            "/AA << /O 5 0 R >>",
            vec![
                format!("<< /S /SetOCGState /State 6 0 R /Next [{next}] >>").into_bytes(),
                state,
                b"<< /S /SetOCGState /State 6 0 R >>".to_vec(),
            ],
        );
        let page = document.resolve(&Object::Reference(ObjectId::new(3, 0)));
        let page = page.as_dict().expect("page one");
        let actions =
            pdf_model::action::for_page(&document, page, pdf_model::action::PageTrigger::Open);
        assert_eq!(
            actions.len(),
            8,
            "eight arrays of 2^17 entries are the allowance's 2^20"
        );
        assert!(
            document
                .cuts()
                .iter()
                .any(|cut| cut.bound.name == "model/action-array-entries"),
            "the cut is named"
        );
    });
    outcome.assert_within_bounds();
}

/// Review 2497's D07, its field names (ADR 7133): a page-open chain of 255 `ResetForm` actions,
/// each naming one shared `/Fields` array whose one entry is a text string of a mebibyte. Tables
/// 239 and 241 make each action name that field, so the chain decodes the string 255 times; the
/// entries allowance counts one entry per action and never measures it, so read per action that is
/// 255 MiB of names held from a file of about a mebibyte. The walk holds one allowance of the names'
/// stored bytes (`model/action-name-bytes`, ADR 4455's 2^24): sixteen actions are read whole, the
/// seventeenth is not performed, and the cut is named.
#[test]
fn a_shared_field_name_named_by_every_action_of_a_chain_is_read_under_one_allowance() {
    let bounds = Bounds::new(Duration::from_secs(20), 64 << 20).counted_by(
        crate::counting_allocator::count_from_here,
        crate::counting_allocator::peak,
    );
    let outcome = hostile_shapes::in_a_child(bounds, || {
        let mut fields = b"[(".to_vec();
        fields.resize(fields.len() + (1 << 20), b'a');
        fields.extend_from_slice(b")]");
        let next = hostile_shapes::references(7, 254);
        let document = document(
            "",
            "/AA << /O 5 0 R >>",
            vec![
                format!("<< /S /ResetForm /Fields 6 0 R /Next [{next}] >>").into_bytes(),
                fields,
                b"<< /S /ResetForm /Fields 6 0 R >>".to_vec(),
            ],
        );
        let page = document.resolve(&Object::Reference(ObjectId::new(3, 0)));
        let page = page.as_dict().expect("page one");
        let actions =
            pdf_model::action::for_page(&document, page, pdf_model::action::PageTrigger::Open);
        assert_eq!(
            actions.len(),
            16,
            "sixteen names of a mebibyte are the allowance's 2^24 bytes"
        );
        assert!(
            document
                .cuts()
                .iter()
                .any(|cut| cut.bound.name == "model/action-name-bytes"),
            "the cut is named"
        );
    });
    outcome.assert_within_bounds();
}
