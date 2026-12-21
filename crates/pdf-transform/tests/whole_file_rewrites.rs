//! What the whole-file verbs do with a document's signatures, its catalog and its identifier
//! (review 2335's J02, J03, J08, J10 and J11).
//!
//! Every assertion reads the written file back: a verb's own account of what it did is what is
//! under test, so it cannot also be the evidence.
//!
//! - **Signatures (J02, J10).** ISO 32000-2 §12.8.1: "The digest shall be recomputed and compared
//!   with the one stored in the document. Differences between the two indicates that
//!   modifications have been made since the document was signed and thus the signature shall be
//!   considered invalid." A file the serializer wrote is not the file any signature was computed
//!   over, so no output may state a signature `/V`, and each removal is named in a warning. Table
//!   225's bit 2 says the document "contains signatures that may be invalidated", which is false
//!   once none is left.
//! - **The catalog (J03).** Table 29 is the closed list of a catalog's entries, and each one a
//!   source states is either in the output's catalog or named in a warning.
//! - **The identifier (J08).** §14.4: the first element "shall not change when the PDF file is
//!   updated", and "\[w]hen a PDF file is first written, both identifiers shall be set to the same
//!   value". A verb that rewrites one document keeps the first; a verb that makes a new one writes
//!   two equal new ones (ADR 3971).

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::fmt::Write as _;

use pdf_syntax::object::Dictionary;
use pdf_syntax::{Document, Object};
use pdf_transform::merge::{Input, MergePlan};
use pdf_transform::optimize::OptimizePlan;
use pdf_transform::pages::{Angle, Edit, PagesPlan};
use pdf_transform::range::Selection;
use pdf_transform::split::{Pieces, SplitPlan};
use pdf_transform::{Budget, MemorySinks, Plan, Policy, Report, Source, apply};

/// ISO 32000-2 Table 29, every key, in the table's order.
const TABLE_29: [&str; 32] = [
    "Type",
    "Version",
    "Extensions",
    "Pages",
    "PageLabels",
    "Names",
    "Dests",
    "ViewerPreferences",
    "PageLayout",
    "PageMode",
    "Outlines",
    "Threads",
    "OpenAction",
    "AA",
    "URI",
    "AcroForm",
    "Metadata",
    "StructTreeRoot",
    "MarkInfo",
    "Lang",
    "SpiderInfo",
    "OutputIntents",
    "PieceInfo",
    "OCProperties",
    "Perms",
    "Legal",
    "Requirements",
    "Collection",
    "NeedsRendering",
    "DSS",
    "AF",
    "DPartRoot",
];

/// The source's permanent identifier, which no digest of any output can equal.
const SOURCE_FIRST: [u8; 4] = [0xAA, 0xAA, 0xAA, 0xAA];

/// A file of these object bodies, numbered from 1, with a classic table and this `/ID`.
fn file_of(bodies: &[String]) -> Vec<u8> {
    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<AAAAAAAA> <BBBBBBBB>] >>\nstartxref\n\
         {xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Two pages, the first carrying a signed signature field whose widget is merged into it, the
/// catalog stating `/SigFlags 3`, a §12.8.2.2 certification through `/Perms` and §12.8.4.3's
/// validation data in `/DSS`.
///
/// Objects: 1 catalog, 2 pages, 3 and 4 the pages, 5 the content, 6 the field, 7 the signature.
fn signed() -> Vec<u8> {
    let signature = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                     /ByteRange [0 10 20 10] /Contents <00112233> \
                     /Reference [<< /Type /SigRef /TransformMethod /DocMDP \
                     /TransformParams << /Type /TransformParams /P 2 /V /1.2 >> >>] >>";
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R] /SigFlags 3 >> \
         /Perms << /DocMDP 7 0 R >> /DSS << /Certs [] >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 5 0 R /Annots [6 0 R] >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 5 0 R >>"
            .to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
        "<< /FT /Sig /T (Approval) /V 7 0 R /Type /Annot /Subtype /Widget \
         /Rect [0 0 0 0] /F 132 /P 3 0 R >>"
            .to_owned(),
        signature.to_owned(),
    ])
}

/// One page and a catalog stating every Table 29 entry, each with a value that means something:
/// a destination that lands, an outline item that lands, a structure element on the page, an
/// associated file, a base URI, document actions.
fn every_catalog_entry() -> Vec<u8> {
    every_catalog_entry_and("")
}

/// [`every_catalog_entry`] with `more` stated in its catalog too.
fn every_catalog_entry_and(more: &str) -> Vec<u8> {
    file_of(&[
        // 1
        format!(
            "<< /Type /Catalog {more} /Pages 2 0 R /Version /2.0 \
         /Extensions << /ADBE << /BaseVersion /1.7 /ExtensionLevel 3 >> >> \
         /PageLabels << /Nums [0 << /S /r >>] >> \
         /Names << /Dests << /Names [(here) [3 0 R /Fit]] >> >> \
         /Dests << /there [3 0 R /Fit] >> \
         /ViewerPreferences << /HideToolbar true >> /PageLayout /SinglePage /PageMode /UseNone \
         /Outlines 6 0 R /Threads [8 0 R] /OpenAction [3 0 R /Fit] \
         /AA << /WC << /S /JavaScript /JS (1;) >> >> /URI << /Base (http://example.org/) >> \
         /AcroForm << /Fields [5 0 R] >> /Metadata 10 0 R /StructTreeRoot 11 0 R \
         /MarkInfo << /Marked true >> /Lang (en) /SpiderInfo << /V 1.0 >> \
         /OutputIntents [] /PieceInfo << /Example << /LastModified (D:20200101000000Z) \
         /Private 1 >> >> /OCProperties << /OCGs [] /D << >> >> /Perms << >> /Legal << >> \
         /Requirements [] /Collection << /Type /Collection >> /NeedsRendering false \
         /DSS << /Certs [] >> /AF [13 0 R] /DPartRoot 14 0 R >>"
        ),
        // 2
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        // 3
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 4 0 R /StructParents 0 /B [9 0 R] /Annots [5 0 R] >>"
            .to_owned(),
        // 4
        "<< /Length 27 >>\nstream\n/P << /MCID 0 >> BDC EMC \nendstream".to_owned(),
        // 5
        "<< /FT /Tx /T (Name) /V (x) /Type /Annot /Subtype /Widget /Rect [0 0 10 10] \
         /P 3 0 R >>"
            .to_owned(),
        // 6
        "<< /Type /Outlines /First 7 0 R /Last 7 0 R /Count 1 >>".to_owned(),
        // 7
        "<< /Title (One) /Parent 6 0 R /Dest [3 0 R /Fit] >>".to_owned(),
        // 8
        "<< /Type /Thread /F 9 0 R >>".to_owned(),
        // 9
        "<< /Type /Bead /T 8 0 R /N 9 0 R /V 9 0 R /P 3 0 R /R [0 0 10 10] >>".to_owned(),
        // 10
        "<< /Type /Metadata /Subtype /XML /Length 0 >>\nstream\n\nendstream".to_owned(),
        // 11
        "<< /Type /StructTreeRoot /K [12 0 R] /ParentTree << /Nums [0 [12 0 R]] >> \
         /ParentTreeNextKey 1 >>"
            .to_owned(),
        // 12
        "<< /Type /StructElem /S /P /P 11 0 R /Pg 3 0 R /K 0 >>".to_owned(),
        // 13
        "<< /Type /Filespec /F (data.xml) /UF (data.xml) /AFRelationship /Data \
         /EF << /F 15 0 R >> >>"
            .to_owned(),
        // 14
        "<< /Type /DPartRoot /DPartRootNode 16 0 R >>".to_owned(),
        // 15
        "<< /Type /EmbeddedFile /Length 3 >>\nstream\nabc\nendstream".to_owned(),
        // 16
        "<< /Type /DPart /Parent 14 0 R /Start 3 0 R >>".to_owned(),
    ])
}

/// One plan over these sources, its report and its outputs.
fn run(plan: &Plan, sources: &[&[u8]]) -> (Report, Vec<(String, Vec<u8>)>) {
    let sinks = MemorySinks::new();
    let sources: Vec<Source> = sources
        .iter()
        .map(|bytes| Source::new(bytes.to_vec()))
        .collect();
    let report = apply(
        plan,
        &sources,
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the plan applies");
    (report, sinks.into_outputs())
}

fn split_plan(pages: &str) -> Plan {
    Plan::Split(SplitPlan {
        source: 0,
        pages: pages.parse::<Selection>().expect("a selection"),
        pieces: Pieces::Groups,
        names: "piece-%d.pdf".parse().expect("a pattern"),
    })
}

fn optimize_plan(linearize: bool) -> Plan {
    Plan::Optimize(OptimizePlan {
        source: 0,
        names: "out.pdf".parse().expect("a pattern"),
        prune: true,
        object_streams: pdf_syntax::serialize::ObjectStreams::DEFAULT,
        streams: pdf_syntax::serialize::Streams::DEFAULT,
        linearize,
        images: None,
    })
}

fn merge_plan(count: usize) -> Plan {
    Plan::Merge(MergePlan {
        inputs: (0..count)
            .map(|source| Input {
                source,
                pages: "1-end".parse::<Selection>().expect("a selection"),
            })
            .collect(),
        collate: false,
        information: Vec::new(),
        names: "merged.pdf".parse().expect("a pattern"),
    })
}

fn rotate_plan() -> Plan {
    Plan::Pages(PagesPlan {
        source: 0,
        edits: vec![Edit::Rotate {
            angle: Angle::Absolute(90),
            pages: "1".parse::<Selection>().expect("a selection"),
        }],
        names: "edited.pdf".parse().expect("a pattern"),
    })
}

fn open(bytes: &[u8]) -> Document {
    Document::open(bytes.to_vec()).expect("the output opens")
}

/// The one output of a plan that writes one.
fn only(outputs: Vec<(String, Vec<u8>)>) -> Document {
    assert_eq!(outputs.len(), 1, "one output");
    let (_, bytes) = outputs.into_iter().next().expect("one output");
    open(&bytes)
}

/// Every signature field's `/V` the output states, by field name.
fn signed_fields(document: &Document) -> Vec<String> {
    let catalog = document.catalog().expect("a catalog");
    let form = document.get_key(&catalog, "AcroForm");
    let Some(form) = form.as_dict() else {
        return Vec::new();
    };
    let fields = document.get_key(form, "Fields");
    let mut signed = Vec::new();
    for field in fields.as_array().unwrap_or(&[]) {
        let field = document.resolve(field);
        let Some(field) = field.as_dict() else {
            continue;
        };
        if field.get("V").is_some() {
            signed.push(
                String::from_utf8_lossy(field.get("T").and_then(Object::as_string).unwrap_or(b""))
                    .into_owned(),
            );
        }
    }
    signed
}

/// Table 225's `/SigFlags`, as the output states it.
fn signature_flags(document: &Document) -> Option<i64> {
    let catalog = document.catalog().expect("a catalog");
    let form = document.get_key(&catalog, "AcroForm");
    form.as_dict()
        .and_then(|form| document.get_key(form, "SigFlags").as_integer())
}

/// Whether a warning names the signature field `Approval`.
fn warns_of_the_signature(report: &Report) -> bool {
    report
        .warnings
        .iter()
        .any(|warning| warning.detail.contains("§12.8.1") && warning.detail.contains("Approval"))
}

/// Every signature check of one written file.
fn assert_unsigned(report: &Report, document: &Document, verb: &str) {
    assert_eq!(
        signed_fields(document),
        Vec::<String>::new(),
        "{verb}: §12.8.1 — no output states a signature computed over another file's bytes"
    );
    assert!(
        warns_of_the_signature(report),
        "{verb}: the removal is named in a warning: {:?}",
        report.warnings
    );
    assert_eq!(
        signature_flags(document),
        Some(1),
        "{verb}: Table 225 — bit 1 stays (the field crosses) and bit 2 goes (no signature does)"
    );
    let catalog = document.catalog().expect("a catalog");
    assert!(
        catalog.get("Perms").is_none(),
        "{verb}: §12.8.2.2's certification signature does not cross either"
    );
    assert!(
        catalog.get("DSS").is_none(),
        "{verb}: §12.8.4.3's validation data of the source's signatures does not cross"
    );
    assert!(
        names_entry(report, "DSS"),
        "{verb}: and its absence is named: {:?}",
        report.warnings
    );
}

#[test]
fn a_split_piece_states_no_signature_and_says_so() {
    let (report, outputs) = run(&split_plan("1"), &[&signed()]);
    assert_unsigned(&report, &only(outputs), "split");
}

#[test]
fn an_optimised_file_states_no_signature_and_says_so() {
    for linearize in [false, true] {
        let (report, outputs) = run(&optimize_plan(linearize), &[&signed()]);
        assert_unsigned(&report, &only(outputs), "optimize");
    }
}

#[test]
fn a_merge_that_removed_every_signature_clears_the_append_only_flag() {
    let (report, outputs) = run(&merge_plan(2), &[&signed(), &signed_free()]);
    let document = only(outputs);
    assert_eq!(signed_fields(&document), Vec::<String>::new());
    assert!(warns_of_the_signature(&report));
    assert_eq!(
        signature_flags(&document),
        Some(1),
        "Table 225: bit 2 is a claim about signatures, and none crossed"
    );
}

#[test]
fn a_page_edit_states_no_signature_and_clears_the_append_only_flag() {
    let (report, outputs) = run(&rotate_plan(), &[&signed()]);
    assert_unsigned(&report, &only(outputs), "pages");
}

/// A one-page document with nothing in its catalog but the page tree.
fn signed_free() -> Vec<u8> {
    one_page("")
}

/// A one-page document whose catalog states these entries besides its page tree.
fn one_page(catalog: &str) -> Vec<u8> {
    file_of(&[
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 4 0 R >>"
            .to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
    ])
}

/// Whether a warning names this catalog entry as a whole name — `/AA` and not `/AAx`.
fn names_entry(report: &Report, key: &str) -> bool {
    let needle = format!("/{key}");
    report.warnings.iter().any(|warning| {
        warning.detail.match_indices(&needle).any(|(at, _)| {
            !warning
                .detail
                .get(at.saturating_add(needle.len())..)
                .and_then(|rest| rest.chars().next())
                .is_some_and(char::is_alphanumeric)
        })
    })
}

/// Every Table 29 entry the source states is in the output's catalog or named in a warning.
fn assert_every_entry_has_a_fate(report: &Report, document: &Document, verb: &str) {
    let catalog = document.catalog().expect("a catalog");
    // §7.7.2's `/Version` may be stated by the header instead, which a merge does: the output's
    // version is the highest of the two (`Document::version`).
    let version_kept = document.version() == Some(pdf_syntax::Version { major: 2, minor: 0 });
    let silent: Vec<&str> = TABLE_29
        .into_iter()
        .filter(|key| !(*key == "Version" && version_kept))
        .filter(|key| catalog.get(key).is_none() && !names_entry(report, key))
        .collect();
    assert_eq!(
        silent,
        Vec::<&str>::new(),
        "{verb}: Table 29 entries the source states that left without a word; warnings: {:#?}",
        report.warnings
    );
}

#[test]
fn every_catalog_entry_a_split_does_not_carry_is_named() {
    let (report, outputs) = run(&split_plan("1"), &[&every_catalog_entry()]);
    assert_every_entry_has_a_fate(&report, &only(outputs), "split");
}

#[test]
fn every_catalog_entry_a_merge_does_not_carry_is_named() {
    let (report, outputs) = run(&merge_plan(1), &[&every_catalog_entry()]);
    assert_every_entry_has_a_fate(&report, &only(outputs), "merge");
}

/// A catalog entry Table 29 does not list — a producer's private key — is named by difference
/// when split and merge leave it out, which is what makes each verb's catalog fate exhaustive
/// rather than a closed list of the table's 32 keys (ADR 3970).
#[test]
fn a_catalog_entry_table_29_does_not_list_is_named_when_it_is_left() {
    let source = every_catalog_entry_and("/ExamplePrivate 1");
    for (verb, plan) in [("split", split_plan("1")), ("merge", merge_plan(1))] {
        let (report, outputs) = run(&plan, &[&source]);
        let document = only(outputs);
        let catalog = document.catalog().expect("a catalog");
        assert!(
            catalog.get("ExamplePrivate").is_some() || names_entry(&report, "ExamplePrivate"),
            "{verb}: an entry no table lists left without a word: {:#?}",
            report.warnings
        );
        assert!(
            catalog.get("ExamplePrivate").is_none(),
            "{verb}: the by-difference branch is the one under test"
        );
    }
}

#[test]
fn a_split_carries_the_base_uri_its_links_resolve_against() {
    let (_, outputs) = run(&split_plan("1"), &[&every_catalog_entry()]);
    let document = only(outputs);
    let catalog = document.catalog().expect("a catalog");
    let uri = document.get_key(&catalog, "URI");
    let base = uri
        .as_dict()
        .and_then(|uri| uri.get("Base"))
        .and_then(Object::as_string);
    assert_eq!(
        base,
        Some(&b"http://example.org/"[..]),
        "Table 210: relative URI actions resolve against /Base, and the links cross"
    );
}

/// §14.4's pair, as the output's trailer states it.
fn identifiers(document: &Document) -> (Vec<u8>, Vec<u8>) {
    let ids = document
        .trailer()
        .get("ID")
        .and_then(Object::as_array)
        .expect("an /ID array");
    let half = |at: usize| {
        ids.get(at)
            .and_then(Object::as_string)
            .expect("a byte string")
            .to_vec()
    };
    (half(0), half(1))
}

#[test]
fn a_verb_that_rewrites_one_document_keeps_its_permanent_identifier() {
    for (verb, plan) in [
        ("optimize", optimize_plan(false)),
        ("optimize --linearize", optimize_plan(true)),
        ("pages", rotate_plan()),
    ] {
        let (_, outputs) = run(&plan, &[&signed_free()]);
        let (first, second) = identifiers(&only(outputs));
        assert_eq!(
            first, SOURCE_FIRST,
            "{verb}: §14.4 — the permanent identifier shall not change when the file is updated"
        );
        assert_ne!(
            second, first,
            "{verb}: §14.4 — the changing identifier is this file's own"
        );
        assert_ne!(second, [0xBB_u8; 4], "{verb}: and not the source's either");
    }
}

#[test]
fn a_verb_that_makes_a_new_document_writes_two_equal_new_identifiers() {
    for (verb, plan) in [("split", split_plan("1")), ("merge", merge_plan(1))] {
        let (_, outputs) = run(&plan, &[&signed_free()]);
        let (first, second) = identifiers(&only(outputs));
        assert_eq!(
            first, second,
            "{verb}: §14.4 — a file first written has one value twice"
        );
        assert_ne!(first, SOURCE_FIRST, "{verb}: and it is not the source's");
    }
}

#[test]
fn a_merge_names_a_first_wins_entry_a_later_source_states_differently() {
    let (report, _) = run(
        &merge_plan(2),
        &[&one_page("/Lang (en)"), &one_page("/Lang (de)")],
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("(en)") && warning.detail.contains("(de)")),
        "the warning names both values: {:?}",
        report.warnings
    );
    assert!(
        names_entry(&report, "Lang"),
        "Table 29's /Lang is one value, and the second source's is not the merged one: {:?}",
        report.warnings
    );
}

/// J12: §7.9.6's `/EmbeddedFiles` entry no page of the piece reaches is named with its key, not
/// counted among the dropped destinations.
#[test]
fn a_split_names_the_attachment_it_leaves_behind() {
    let source = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(invoice.xml) 5 0 R] \
         >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 4 0 R >>"
            .to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
        "<< /Type /Filespec /F (invoice.xml) /UF (invoice.xml) /EF << /F 6 0 R >> >>".to_owned(),
        "<< /Type /EmbeddedFile /Length 3 >>\nstream\nabc\nendstream".to_owned(),
    ]);
    let (report, _) = run(&split_plan("1"), &[&source]);
    assert!(
        report.warnings.iter().any(|warning| {
            warning.detail.contains("/EmbeddedFiles") && warning.detail.contains("invoice.xml")
        }),
        "the attachment is named by category and key: {:?}",
        report.warnings
    );
}

/// A source whose producer drew its field's appearance: a red rectangle.
fn drawn_source() -> Vec<u8> {
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 4 0 R /Annots [5 0 R] >>"
            .to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
        "<< /FT /Tx /T (Drawn) /V (x) /Type /Annot /Subtype /Widget /Rect [0 0 10 10] \
         /P 3 0 R /AP << /N 6 0 R >> >>"
            .to_owned(),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length 23 >>\nstream\n\
         1 0 0 rg 0 0 10 10 re f\nendstream"
            .to_owned(),
    ])
}

/// A source stating `/NeedAppearances true` over one widget of field `field`, whose entries
/// `widget` adds to.
fn asking_source(field: &str, widget: &str) -> Vec<u8> {
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /NeedAppearances true \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 6 0 R >> >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 4 0 R /Annots [5 0 R] >>"
            .to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
        format!(
            "<< /T ({field}) {widget} /Type /Annot /Subtype /Widget /Rect [0 0 100 20] /P 3 0 R >>"
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ])
}

/// The merged document's root field named `name`, as a dictionary.
fn merged_field(document: &Document, name: &[u8]) -> Dictionary {
    let catalog = document.catalog().expect("a catalog");
    let form = document.get_key(&catalog, "AcroForm");
    let fields = document.get_key(form.as_dict().expect("a form"), "Fields");
    fields
        .as_array()
        .expect("fields")
        .iter()
        .map(|field| document.resolve(field))
        .find_map(|field| {
            field
                .as_dict()
                .filter(|dict| dict.get("T").and_then(Object::as_string) == Some(name))
                .cloned()
        })
        .expect("the field crossed")
}

/// J04: Table 224's `/NeedAppearances` — "\[a] PDF writer shall include this key, with a value
/// of true, if it has not provided appearance streams for all visible widget annotations present
/// in the document" — is met by providing them: the asking source's text field is given an
/// appearance constructed by §12.7.4.3, the merged document states no flag, and the other
/// source's red rectangle is still what its widget's appearance draws (ADR 7470).
#[test]
fn a_merge_constructs_what_a_source_asked_for_and_states_no_flag() {
    let asking = asking_source("Asked", "/FT /Tx /V (hello)");
    let (report, outputs) = run(&merge_plan(2), &[&drawn_source(), &asking]);
    let (_, bytes) = outputs.first().expect("one output");
    let merged = Document::open(bytes.clone()).expect("the merge reads back");
    let catalog = merged.catalog().expect("a catalog");
    let form = merged.get_key(&catalog, "AcroForm");
    assert!(
        form.as_dict()
            .expect("a form")
            .get("NeedAppearances")
            .is_none(),
        "every widget's appearance is provided, so Table 224 asks for no flag"
    );
    let asked = merged_field(&merged, b"Asked");
    let appearance = merged.get_key(&asked, "AP");
    let normal = merged.get_key(appearance.as_dict().expect("an /AP"), "N");
    let stream = normal.as_stream().expect("a constructed normal appearance");
    let resources = merged.get_key(&stream.dict, "Resources");
    let fonts = merged.get_key(resources.as_dict().expect("resources"), "Font");
    let fonts = fonts.as_dict().expect("the value is set in a font");
    assert!(
        fonts
            .iter()
            .all(|(_, font)| merged.resolve(font).as_dict().is_some()),
        "every font the constructed stream names is in the merged file: {fonts:?}"
    );
    let shown = merged.decoded_stream_data(stream).expect("decoded");
    assert!(
        shown
            .windows(2)
            .any(|window| window == b"Tj" || window == b"TJ"),
        "the value is shown"
    );
    let drawn = merged_field(&merged, b"Drawn");
    let appearance = merged.get_key(&drawn, "AP");
    let normal = merged.get_key(appearance.as_dict().expect("an /AP"), "N");
    let data = merged
        .decoded_stream_data(normal.as_stream().expect("a stream"))
        .expect("decoded");
    assert!(
        data.windows(8).any(|window| window == b"1 0 0 rg"),
        "the producer's red rectangle crosses as it was drawn"
    );
    assert!(
        report.warnings.iter().any(|warning| warning.source == 1
            && warning
                .detail
                .contains("constructed the appearance of its 1 widget(s)")),
        "the construction is said: {:?}",
        report.warnings
    );
    assert!(
        !report.warnings.iter().any(|warning| warning.source == 0),
        "nothing asks a reader to redraw the first source's field: {:?}",
        report.warnings
    );
}

/// J04: a widget that already holds a normal appearance is given what a reader of its source
/// draws under the flag — the stored stream with the value laid out again inside it — and not a
/// construction drawn from `/MK`, so the producer's own background crosses (§12.7.4.3, ADR 7470).
#[test]
fn a_stored_appearance_keeps_its_marks_and_has_its_value_laid_out_again() {
    let asking = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /NeedAppearances true \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 6 0 R >> >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 4 0 R /Annots [5 0 R] >>"
            .to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
        "<< /T (Kept) /FT /Tx /V (hello) /Type /Annot /Subtype /Widget /Rect [0 0 100 20] \
         /P 3 0 R /MK << /BG [0 1 0] >> /AP << /N 7 0 R >> >>"
            .to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 100 20] /Resources << /Font << /Helv 6 0 R >> >> \
         /Length 59 >>\nstream\n0 0 1 rg 0 0 100 20 re f /Tx BMC q BT /Helv 12 Tf ET Q EMC \nendstream"
            .to_owned(),
    ]);
    let (_, outputs) = run(&merge_plan(2), &[&drawn_source(), &asking]);
    let (_, bytes) = outputs.first().expect("one output");
    let merged = Document::open(bytes.clone()).expect("the merge reads back");
    let kept = merged_field(&merged, b"Kept");
    let appearance = merged.get_key(&kept, "AP");
    let normal = merged.get_key(appearance.as_dict().expect("an /AP"), "N");
    let data = merged
        .decoded_stream_data(normal.as_stream().expect("a stream"))
        .expect("decoded");
    assert!(
        data.windows(8).any(|window| window == b"0 0 1 rg"),
        "the producer's blue background is the stream's own mark and crosses: {}",
        String::from_utf8_lossy(&data)
    );
    assert!(
        !data.windows(8).any(|window| window == b"0 1 0 rg"),
        "a construction from /MK's green is not what a reader of the source draws"
    );
    assert!(
        data.windows(2)
            .any(|window| window == b"Tj" || window == b"TJ"),
        "the value is laid out again inside the stream"
    );
}

/// Where a construction is refused — a check box's states are not built here — the merged
/// document has not provided every appearance, so Table 224 still requires the flag; the field
/// is named, and the source whose producer drew its appearances is told the flag reaches it.
#[test]
fn a_refused_construction_keeps_the_flag_and_names_the_field_and_the_drawn_source() {
    let asking = asking_source("Box", "/FT /Btn");
    let (report, outputs) = run(&merge_plan(2), &[&drawn_source(), &asking]);
    let (_, bytes) = outputs.first().expect("one output");
    let merged = Document::open(bytes.clone()).expect("the merge reads back");
    let catalog = merged.catalog().expect("a catalog");
    let form = merged.get_key(&catalog, "AcroForm");
    assert_eq!(
        form.as_dict().expect("a form").get("NeedAppearances"),
        Some(&Object::Boolean(true))
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.source == 1 && warning.detail.contains("Box")),
        "the field whose appearance is still asked for is named: {:?}",
        report.warnings
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.source == 0 && warning.detail.contains("/NeedAppearances")),
        "the first source's drawn appearances are named: {:?}",
        report.warnings
    );
}
