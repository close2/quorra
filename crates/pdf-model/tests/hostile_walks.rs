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

/// A page-open chain of 255 actions under the walk's string allowance (ADR 7166): action 5 is
/// `first` and names the chain's other 254 occurrences, each of action 7, `repeated`; object 6 is
/// `shared`. Answers how many actions the walk performs and whether the allowance's cut is named,
/// read in a child under a 64 MiB counted ceiling.
fn string_chain(first: &str, shared: Vec<u8>, repeated: &str) -> (usize, bool) {
    let next = hostile_shapes::references(7, 254);
    let document = document(
        "",
        "/AA << /O 5 0 R >>",
        vec![
            format!("<< {first} /Next [{next}] >>").into_bytes(),
            shared,
            format!("<< {repeated} >>").into_bytes(),
        ],
    );
    let page = document.resolve(&Object::Reference(ObjectId::new(3, 0)));
    let page = page.as_dict().expect("page one");
    let actions =
        pdf_model::action::for_page(&document, page, pdf_model::action::PageTrigger::Open);
    let named = document
        .cuts()
        .iter()
        .any(|cut| cut.bound.name == "model/action-name-bytes");
    (actions.len(), named)
}

/// A string of a mebibyte, written as a PDF literal string.
fn mebibyte_string() -> Vec<u8> {
    let mut string = b"(".to_vec();
    string.extend(std::iter::repeat_n(b'a', 1 << 20));
    string.push(b')');
    string
}

/// The bounds every string chain below is read under.
fn string_bounds() -> Bounds {
    Bounds::new(Duration::from_secs(20), 64 << 20).counted_by(
        crate::counting_allocator::count_from_here,
        crate::counting_allocator::peak,
    )
}

/// Table 210's `/URI` (ADR 7166, after ADR 7133): 255 `URI` actions each naming object 6, one
/// string of a mebibyte, which `uri` reads through the reference and copies once per action.
/// Sixteen are performed under the allowance's 2^24 bytes and the cut is named; with the URI
/// uncharged, the child passed its 64 MiB ceiling.
#[test]
fn a_shared_uri_named_by_every_action_of_a_chain_is_read_under_one_allowance() {
    let outcome = hostile_shapes::in_a_child(string_bounds(), || {
        let (performed, named) = string_chain(
            "/S /URI /URI 6 0 R",
            mebibyte_string(),
            "/S /URI /URI 6 0 R",
        );
        assert_eq!(
            performed, 16,
            "sixteen URIs of a mebibyte are the allowance"
        );
        assert!(named, "the cut is named");
    });
    outcome.assert_within_bounds();
}

/// Table 209's `/D` as a thread's title: one `Thread` action with a direct title of a mebibyte,
/// performed by each of the chain's 254 occurrences of it, each decoding the title again. Object 6
/// is unused. Sixteen are performed and the cut is named.
#[test]
fn a_thread_title_read_by_every_occurrence_of_one_action_is_read_under_one_allowance() {
    let outcome = hostile_shapes::in_a_child(string_bounds(), || {
        let mut title = b"/S /Thread /D ".to_vec();
        title.extend_from_slice(&mebibyte_string());
        let title = String::from_utf8(title).expect("ASCII");
        let (performed, named) = string_chain("/S /Thread /D 0", b"null".to_vec(), &title);
        assert_eq!(
            performed, 17,
            "the first action's index and sixteen titles of a mebibyte"
        );
        assert!(named, "the cut is named");
    });
    outcome.assert_within_bounds();
}

/// §7.11.1's string form, as the `/F` of a `GoToR` (Table 205): 255 actions each naming object 6,
/// one file specification string of a mebibyte that `FileSpec::parse` copies once per action.
/// Sixteen are performed and the cut is named.
#[test]
fn a_shared_file_specification_named_by_every_action_of_a_chain_is_read_under_one_allowance() {
    let outcome = hostile_shapes::in_a_child(string_bounds(), || {
        let (performed, named) = string_chain(
            "/S /GoToR /F 6 0 R /D [0 /Fit]",
            mebibyte_string(),
            "/S /GoToR /F 6 0 R /D [0 /Fit]",
        );
        assert_eq!(
            performed, 16,
            "sixteen file specifications of a mebibyte are the allowance"
        );
        assert!(named, "the cut is named");
    });
    outcome.assert_within_bounds();
}

/// Table 205's `/N` along a `GoToE`'s `/T` chain (ADR 7205): 255 actions each nesting four `/R /C`
/// steps, every step naming object 6, one string of a mebibyte that `child_step` decodes into the
/// path the action keeps — four mebibytes an action. The chain is measured to its end, so four
/// actions are performed under the allowance's 2^24 bytes and the cut is named; with the chain
/// uncharged, the child passed its 64 MiB ceiling.
#[test]
fn a_target_chain_named_by_every_action_of_a_chain_is_read_under_one_allowance() {
    let outcome = hostile_shapes::in_a_child(string_bounds(), || {
        let step = "/R /C /N 6 0 R";
        let chain = format!(
            "/S /GoToE /D (d) /T << {step} /T << {step} /T << {step} /T << {step} >> >> >> >>"
        );
        let (performed, named) = string_chain(&chain, mebibyte_string(), &chain);
        assert_eq!(
            performed, 4,
            "four chains of four mebibyte names are the allowance"
        );
        assert!(named, "the cut is named");
    });
    outcome.assert_within_bounds();
}

/// The identifier a `GoToR`'s Table 203 `/SD` opens with (ADR 7205): 255 actions each naming
/// object 6, a string of a mebibyte that `remote_go_to` copies into the action. Each action is
/// also charged its five-byte `/F`, so fifteen fit the allowance's 2^24 bytes and the sixteenth
/// does not; the cut is named. With the identifier uncharged, the child passed its 64 MiB ceiling.
#[test]
fn a_shared_structure_identifier_named_by_every_action_of_a_chain_is_read_under_one_allowance() {
    let outcome = hostile_shapes::in_a_child(string_bounds(), || {
        let action = "/S /GoToR /F (a.pdf) /D [0 /Fit] /SD [6 0 R /Fit]";
        let (performed, named) = string_chain(action, mebibyte_string(), action);
        assert_eq!(
            performed, 15,
            "fifteen identifiers of a mebibyte and their file names are the allowance"
        );
        assert!(named, "the cut is named");
    });
    outcome.assert_within_bounds();
}

/// §12.3.2.4's string form, as a `GoTo`'s `/D` (ADR 7205): 255 actions each naming object 6, a
/// key of a mebibyte that the catalog's name tree holds. The lookup compares the key where it
/// lies and keeps nothing of it, so the walk charges nothing: every action is performed, no cut
/// is recorded, and the child stays under its 64 MiB ceiling.
#[test]
fn a_destination_named_by_every_action_of_a_chain_is_looked_up_and_not_charged() {
    let outcome = hostile_shapes::in_a_child(string_bounds(), || {
        let next = hostile_shapes::references(7, 254);
        let mut tree = b"<< /Names [".to_vec();
        tree.extend_from_slice(&mebibyte_string());
        tree.extend_from_slice(b" [3 0 R /Fit]] >>");
        let document = document(
            "/Names << /Dests 8 0 R >>",
            "/AA << /O 5 0 R >>",
            vec![
                format!("<< /S /GoTo /D 6 0 R /Next [{next}] >>").into_bytes(),
                mebibyte_string(),
                b"<< /S /GoTo /D 6 0 R >>".to_vec(),
                tree,
            ],
        );
        let page = document.resolve(&Object::Reference(ObjectId::new(3, 0)));
        let page = page.as_dict().expect("page one");
        let actions =
            pdf_model::action::for_page(&document, page, pdf_model::action::PageTrigger::Open);
        assert_eq!(actions.len(), 255, "every go-to is performed");
        assert!(
            matches!(actions.first(), Some(pdf_model::action::Action::GoTo(_))),
            "the key names the tree's destination"
        );
        assert!(
            document
                .cuts()
                .iter()
                .all(|cut| cut.bound.name != "model/action-name-bytes"),
            "no cut is recorded"
        );
    });
    outcome.assert_within_bounds();
}
