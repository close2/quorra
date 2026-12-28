//! `split`, `merge` and `pages` carry the form fields their pages show, and only those.
//!
//! `doc/questions/A1227`: a field crosses where at least one of its widgets sits on a page the
//! output holds; its non-terminal ancestors cross with it, Table 224's `/CO` keeps only the
//! fields that crossed, §12.7.4.2's collision test reads only those, and every field that did
//! not cross is named in the report (ADR 4023). Each test reads the written file back.
//!
//! The fixture is built rather than found: no committed document has a filled form spread over
//! ten pages with a field whose widgets sit on two of them, which is the case the rule has to
//! get right. Its shape is ISO 32000-2 §12.7.4.1's hierarchy — Table 226's `/Kids`, `/Parent`
//! and `/T` — with ten terminal fields each merged with its one widget, as §12.7.2 permits.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly, and its \
              object numbers are sums of small constants"
)]

use std::collections::BTreeSet;
use std::fmt::Write as _;

use pdf_model::Pages;
use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Limits, Object};
use pdf_transform::merge::{Input, MergePlan};
use pdf_transform::pages::{Edit, PagesPlan};
use pdf_transform::range::Selection;
use pdf_transform::split::{Pieces, SplitPlan};
use pdf_transform::{Budget, MemorySinks, Plan, Policy, Refusal, Report, Source, apply};

/// The object number of page `page`, counted from 1.
const fn page_object(page: usize) -> usize {
    2 + page
}

/// The object number of the terminal field `f{page}`, which is merged with its widget on `page`.
const fn field_object(page: usize) -> usize {
    13 + page
}

/// A ten-page form.
///
/// - `f1` … `f10`: one text field per page, each merged with its widget, each filled with
///   `(value-N)`.
/// - `group`, non-terminal, with two kids: `group.a`, one field whose two widgets sit on pages 1
///   and 5, and `group.b`, merged with its one widget on page 7.
/// - `/CO [f1 f3]`.
fn ten_page_form() -> Vec<u8> {
    let annotations = |page: usize| {
        let mut list = format!("{} 0 R", field_object(page));
        match page {
            1 => list.push_str(" 26 0 R"),
            5 => list.push_str(" 27 0 R"),
            7 => list.push_str(" 28 0 R"),
            _ => {}
        }
        list
    };
    let roots = (1..=10)
        .map(|page| format!("{} 0 R", field_object(page)))
        .collect::<Vec<_>>()
        .join(" ");
    let kids = (1..=10)
        .map(|page| format!("{} 0 R", page_object(page)))
        .collect::<Vec<_>>()
        .join(" ");
    let mut body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{roots} 24 0 R] \
         /CO [{} 0 R {} 0 R] /DA (/Helv 0 Tf 0 g) >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [{kids}] /Count 10 >>\nendobj\n",
        field_object(1),
        field_object(3)
    );
    for page in 1..=10 {
        let _ = write!(
            body,
            "{} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
             /Contents 13 0 R /Annots [{}] >>\nendobj\n",
            page_object(page),
            annotations(page)
        );
    }
    body.push_str("13 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n");
    for page in 1..=10 {
        let _ = write!(
            body,
            "{} 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (f{page}) /V (value-{page}) \
             /Rect [10 10 190 40] /F 4 /P {} 0 R >>\nendobj\n",
            field_object(page),
            page_object(page)
        );
    }
    let _ = write!(
        body,
        "24 0 obj\n<< /T (group) /Kids [25 0 R 28 0 R] >>\nendobj\n\
         25 0 obj\n<< /FT /Tx /T (a) /V (spanning) /Parent 24 0 R /Kids [26 0 R 27 0 R] >>\nendobj\n\
         26 0 obj\n<< /Type /Annot /Subtype /Widget /Parent 25 0 R /Rect [10 50 190 80] /F 4 \
         /P {} 0 R >>\nendobj\n\
         27 0 obj\n<< /Type /Annot /Subtype /Widget /Parent 25 0 R /Rect [10 50 190 80] /F 4 \
         /P {} 0 R >>\nendobj\n\
         28 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (b) /V (other) /Parent 24 0 R \
         /Rect [10 50 190 80] /F 4 /P {} 0 R >>\nendobj\n",
        page_object(1),
        page_object(5),
        page_object(7)
    );
    with_cross_reference(&body)
}

/// `pages` one-page documents, each with one filled text field called `Name` on page `on`
/// holding `value`; the other pages carry nothing.
fn named_field_on(pages: usize, on: usize, value: &str) -> Vec<u8> {
    form_on(pages, on, value, "")
}

/// [`named_field_on`], its `/AcroForm` also holding `form_entries`.
fn form_on(pages: usize, on: usize, value: &str, form_entries: &str) -> Vec<u8> {
    let first_field = 3 + pages + 1;
    let kids = (1..=pages)
        .map(|page| format!("{} 0 R", 2 + page))
        .collect::<Vec<_>>()
        .join(" ");
    let mut body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{first_field} 0 R] \
         /DA (/Helv 0 Tf 0 g){form_entries} >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [{kids}] /Count {pages} >>\nendobj\n"
    );
    for page in 1..=pages {
        let annotations = if page == on {
            format!(" /Annots [{first_field} 0 R]")
        } else {
            String::new()
        };
        let _ = write!(
            body,
            "{} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
             /Contents {} 0 R{annotations} >>\nendobj\n",
            2 + page,
            3 + pages
        );
    }
    let _ = write!(
        body,
        "{} 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         {first_field} 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /V {value} \
         /Rect [10 10 190 40] /F 4 /P {} 0 R >>\nendobj\n",
        3 + pages,
        2 + on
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

/// A selection out of its written form.
fn selection(text: &str) -> Selection {
    text.parse::<Selection>().expect("a selection")
}

/// Splits `bytes` into one piece holding `pages`.
fn split(bytes: &[u8], pages: &str) -> (Report, Vec<u8>) {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Split(SplitPlan {
            source: 0,
            pages: selection(pages),
            pieces: Pieces::Groups,
            names: "piece-%d.pdf".parse().expect("a pattern"),
        }),
        &[Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the split applies");
    let mut outputs = sinks.into_outputs();
    assert_eq!(outputs.len(), 1, "one group, one piece");
    (report, outputs.remove(0).1)
}

/// Merges these inputs in order.
fn merge(inputs: &[(&[u8], &str)]) -> Result<(Report, Vec<u8>), Refusal> {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Merge(MergePlan {
            inputs: inputs
                .iter()
                .enumerate()
                .map(|(source, (_, pages))| Input {
                    source,
                    pages: selection(pages),
                })
                .collect(),
            collate: false,
            information: Vec::new(),
            names: "merged.pdf".parse().expect("a pattern"),
        }),
        &inputs
            .iter()
            .map(|(bytes, _)| Source::new(bytes.to_vec()))
            .collect::<Vec<_>>(),
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )?;
    let mut outputs = sinks.into_outputs();
    assert_eq!(outputs.len(), 1, "a merge writes one file");
    Ok((report, outputs.remove(0).1))
}

/// A written file, read back.
fn open(bytes: Vec<u8>) -> Document {
    Document::open_with_limits(bytes, Limits::DEFAULT).expect("the output parses")
}

/// One field as the written file states it: its fully qualified name, its object, and its
/// `/Kids` that are widgets rather than fields.
struct Field {
    name: String,
    id: Option<ObjectId>,
    widgets: Vec<ObjectId>,
}

/// Every field the written file's `/AcroForm /Fields` reaches, in walk order.
fn fields(document: &Document) -> Vec<Field> {
    fn walk(document: &Document, entry: &Object, prefix: &str, out: &mut Vec<Field>) {
        let dict = document.resolve(entry);
        let dict = dict.as_dict().expect("a field is a dictionary");
        let partial = document.get_key(dict, "T");
        let partial = partial.as_string().expect("a /T");
        let name = if prefix.is_empty() {
            String::from_utf8_lossy(partial).into_owned()
        } else {
            format!("{prefix}.{}", String::from_utf8_lossy(partial))
        };
        let mut widgets = Vec::new();
        let kids = document.get_key(dict, "Kids");
        let mut children = Vec::new();
        for kid in kids.as_array().unwrap_or_default() {
            let resolved = document.resolve(kid);
            let kid_dict = resolved.as_dict().expect("a kid is a dictionary");
            if kid_dict.get("T").is_some() {
                children.push(kid.clone());
            } else {
                widgets.push(kid.as_reference().expect("a widget kid is indirect"));
            }
        }
        out.push(Field {
            name: name.clone(),
            id: entry.as_reference(),
            widgets,
        });
        for child in &children {
            walk(document, child, &name, out);
        }
    }
    let catalog = document.catalog().expect("a catalog");
    let form = document.get_key(&catalog, "AcroForm");
    let Some(form) = form.as_dict() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for root in document
        .get_key(form, "Fields")
        .as_array()
        .unwrap_or_default()
    {
        walk(document, root, "", &mut out);
    }
    out
}

/// The names of [`fields`].
fn names(document: &Document) -> Vec<String> {
    fields(document)
        .into_iter()
        .map(|field| field.name)
        .collect()
}

/// The object each `/CO` entry names, as the field's fully qualified name.
fn calculation_order(document: &Document) -> Vec<String> {
    let catalog = document.catalog().expect("a catalog");
    let form = document.get_key(&catalog, "AcroForm");
    let form = form.as_dict().expect("an /AcroForm");
    let known = fields(document);
    document
        .get_key(form, "CO")
        .as_array()
        .unwrap_or_default()
        .iter()
        .map(|entry| {
            known
                .iter()
                .find(|field| field.id.is_some() && field.id == entry.as_reference())
                .map_or_else(|| format!("{entry:?}"), |field| field.name.clone())
        })
        .collect()
}

/// The annotations page `index` (from 0) lists.
fn annotations(document: &Document, index: usize) -> BTreeSet<ObjectId> {
    let page = Pages::new(document).get(index).expect("the page");
    document
        .get_key(&page.dict, "Annots")
        .as_array()
        .unwrap_or_default()
        .iter()
        .filter_map(Object::as_reference)
        .collect()
}

/// Every `/V` string any object of the written file states, read object by object up to the
/// trailer's `/Size`.
fn values_written(document: &Document) -> Vec<Vec<u8>> {
    let size = document
        .trailer()
        .get("Size")
        .and_then(Object::as_integer)
        .expect("a /Size");
    (1..u32::try_from(size).expect("a small file"))
        .filter_map(|number| {
            let object = document.get(ObjectId {
                number,
                generation: 0,
            });
            let value = object.as_dict()?.get("V")?.as_string()?.to_vec();
            Some(value)
        })
        .collect()
}

/// The one warning that names the fields left behind.
fn pruned_warning(report: &Report) -> String {
    let found: Vec<&str> = report
        .warnings
        .iter()
        .map(|warning| warning.detail.as_str())
        .filter(|detail| detail.contains("no widget on a page"))
        .collect();
    assert_eq!(
        found.len(),
        1,
        "one warning names them: {:?}",
        report.warnings
    );
    found[0].to_owned()
}

/// Page 1 of a ten-page form carries page 1's fields and no other: `f1`, and `group.a` under its
/// ancestor `group` with only its page-1 widget.
#[test]
fn a_piece_of_page_one_carries_only_the_fields_page_one_shows() {
    let (report, bytes) = split(&ten_page_form(), "1");
    let piece = open(bytes);
    assert_eq!(names(&piece), ["f1", "group", "group.a"]);
    // The values of the fields left behind are in no object of the file.
    let values = values_written(&piece);
    assert!(values.contains(&b"value-1".to_vec()), "{values:?}");
    for absent in [&b"value-2"[..], b"value-10", b"other"] {
        assert!(!values.contains(&absent.to_vec()), "{values:?}");
    }

    let carried = fields(&piece);
    let spanning = carried
        .iter()
        .find(|field| field.name == "group.a")
        .expect("group.a crosses");
    assert_eq!(spanning.widgets.len(), 1, "only the page-1 widget crosses");
    let on_page = annotations(&piece, 0);
    assert!(
        spanning
            .widgets
            .iter()
            .all(|widget| on_page.contains(widget))
    );

    let warning = pruned_warning(&report);
    for left in [
        "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "group.b",
    ] {
        assert!(
            warning.contains(&format!("\"{left}\"")),
            "{left} is named: {warning}"
        );
    }
    assert!(!warning.contains("\"f1\""), "{warning}");
    assert!(!warning.contains("\"group.a\""), "{warning}");
}

/// A field whose widgets span pages 1 and 5 crosses into a piece of page 5 with its page-5
/// widget alone.
#[test]
fn a_field_spanning_two_pages_crosses_with_the_widget_on_the_carried_one() {
    let (_, bytes) = split(&ten_page_form(), "5");
    let piece = open(bytes);
    assert_eq!(names(&piece), ["f5", "group", "group.a"]);
    let spanning = fields(&piece)
        .into_iter()
        .find(|field| field.name == "group.a")
        .expect("group.a crosses");
    assert_eq!(spanning.widgets.len(), 1);
    assert!(annotations(&piece, 0).contains(&spanning.widgets[0]));
}

/// ISO 32000-2 §7.3.10: "[a]ny object in a PDF file may be labelled as an indirect object", and
/// Table 226 asks a direct `/T` of nobody, so a non-terminal field whose name is one crosses with
/// the kids the page shows rather than being taken for a widget no page lists.
#[test]
fn a_field_whose_name_is_an_indirect_object_crosses_with_its_kids() {
    let form = String::from_utf8(ten_page_form()).expect("the fixture is ASCII");
    let body = form
        .strip_prefix("%PDF-1.7\n")
        .and_then(|rest| rest.split_once("xref\n"))
        .map(|(body, _)| body.replace("/T (group)", "/T 29 0 R"))
        .expect("the fixture's own header and table");
    let bytes = with_cross_reference(&format!("{body}29 0 obj\n(group)\nendobj\n"));
    let (_, bytes) = split(&bytes, "7");
    assert_eq!(names(&open(bytes)), ["f7", "group", "group.b"]);
}

/// Table 224's `/CO` names only fields that crossed.
#[test]
fn the_calculation_order_keeps_only_the_fields_that_crossed() {
    let (_, bytes) = split(&ten_page_form(), "1");
    assert_eq!(calculation_order(&open(bytes)), ["f1"]);
    let (_, bytes) = split(&ten_page_form(), "1-3");
    assert_eq!(calculation_order(&open(bytes)), ["f1", "f3"]);
}

/// `pages` deleting nine pages of ten carries the fields of the one left.
#[test]
fn pages_carries_only_the_fields_of_the_pages_kept() {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Pages(PagesPlan {
            source: 0,
            edits: vec![Edit::Delete(selection("2-6,8-10"))],
            names: "edited.pdf".parse().expect("a pattern"),
        }),
        &[Source::new(ten_page_form())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the edit applies");
    let mut outputs = sinks.into_outputs();
    let edited = open(outputs.remove(0).1);
    assert_eq!(names(&edited), ["f1", "f7", "group", "group.a", "group.b"]);
    assert_eq!(calculation_order(&edited), ["f1"]);
    let warning = pruned_warning(&report);
    assert!(warning.contains("\"f3\""), "{warning}");
}

/// Two sources state a field `Name` with different values, and the second's sits on a page the
/// merge does not take: §12.7.4.2's collision is about fields the merged document holds, so the
/// merge is written, with the first source's field and the second's named as left behind.
#[test]
fn a_collision_on_a_field_no_output_page_shows_does_not_refuse() {
    let first = named_field_on(1, 1, "(one)");
    let second = named_field_on(2, 2, "(two)");
    let (report, bytes) = merge(&[(&first, "1"), (&second, "1")]).expect("the merge is written");
    let merged = open(bytes);
    assert_eq!(names(&merged), ["Name"]);
    let warning = pruned_warning(&report);
    assert!(warning.contains("\"Name\""), "{warning}");

    // Where both fields are on pages the merge takes, the collision still refuses.
    let refused = merge(&[(&first, "1"), (&second, "2")]);
    assert!(
        matches!(refused, Err(Refusal::FieldCollision { .. })),
        "{refused:?}"
    );
}

/// Table 224: a writer states `/NeedAppearances true` "if it has not provided appearance streams
/// for all visible widget annotations present in the document". A second source that asks, but
/// whose only field sits on a page the merge does not take, brings no widget into the merged
/// document, so the merged document does not ask, and no warning names that source as asking.
#[test]
fn a_source_whose_fields_all_stay_behind_does_not_ask_for_appearances() {
    let first = named_field_on(1, 1, "(one)");
    let second = form_on(2, 2, "(two)", " /NeedAppearances true");
    let (report, bytes) = merge(&[(&first, "1"), (&second, "1")]).expect("the merge is written");
    let merged = open(bytes);
    let catalog = merged.catalog().expect("a catalog");
    let form = merged.get_key(&catalog, "AcroForm");
    let form = form.as_dict().expect("the first source's form crosses");
    assert!(
        !matches!(
            merged.get_key(form, "NeedAppearances"),
            Object::Boolean(true)
        ),
        "{form:?}"
    );
    let asking: Vec<&str> = report
        .warnings
        .iter()
        .filter(|warning| warning.detail.contains("Table 224"))
        .map(|warning| warning.detail.as_str())
        .collect();
    assert!(asking.is_empty(), "{asking:?}");
}

/// A two-page hybrid form: `f1` on page 1 holding `one` and `f2` on page 2 holding `secret`, with
/// Annex K's `/XFA` packet beside the `AcroForm`, whose `datasets` holds both values, and the
/// catalog's `/NeedsRendering false` about it.
fn hybrid_form() -> Vec<u8> {
    let datasets = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\">\
                    <xfa:data><form1><f1>one</f1><f2>secret</f2></form1></xfa:data>\
                    </xfa:datasets>";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /NeedsRendering false /AcroForm << \
         /Fields [5 0 R 6 0 R] /XFA [(datasets) 8 0 R] /DA (/Helv 0 Tf 0 g) >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 7 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents 7 0 R /Annots [6 0 R] >>\nendobj\n\
         5 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (f1) /V (one) \
         /Rect [10 10 190 40] /F 4 /P 3 0 R >>\nendobj\n\
         6 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (f2) /V (secret) \
         /Rect [10 10 190 40] /F 4 /P 4 0 R >>\nendobj\n\
         7 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         8 0 obj\n<< /Length {} >>\nstream\n{datasets}\nendstream\nendobj\n",
        datasets.len()
    );
    with_cross_reference(&body)
}

/// **A piece of a hybrid form carries no `/XFA` packet holding the fields it left behind**
/// (review 2388, Y16; ADR 8104): A1227 keeps the values of unselected pages' fields out of a
/// piece, and the `datasets` packet holds every field's value, so where a field is left the packet
/// is left with it — and `/NeedsRendering`, a claim about the packet — with §K.1's warning that
/// the `AcroForm` is the copy that stands. A piece that keeps every field keeps the packet.
#[test]
fn a_piece_of_a_hybrid_form_carries_no_packet_holding_the_fields_it_left() {
    let (report, bytes) = split(&hybrid_form(), "1");
    let piece = open(bytes);
    assert_eq!(names(&piece), ["f1"]);
    let catalog = piece.catalog().expect("a catalog");
    assert!(catalog.get("NeedsRendering").is_none(), "{catalog:?}");
    let form = piece.get_key(&catalog, "AcroForm");
    let form = form.as_dict().expect("the form crosses");
    assert!(form.get("XFA").is_none(), "{form:?}");
    let size = piece
        .trailer()
        .get("Size")
        .and_then(Object::as_integer)
        .and_then(|size| u32::try_from(size).ok())
        .expect("a /Size");
    for number in 1..size {
        let object = piece.get(ObjectId {
            number,
            generation: 0,
        });
        let held = match &object {
            Object::Stream(stream) => piece
                .decoded_stream_data(stream)
                .expect("every stream decodes")
                .to_vec(),
            other => format!("{other:?}").into_bytes(),
        };
        assert!(
            !held.windows(6).any(|window| window == b"secret"),
            "object {number} holds page 2's value"
        );
    }
    let warned: Vec<&str> = report
        .warnings
        .iter()
        .map(|warning| warning.detail.as_str())
        .filter(|detail| detail.contains("§K.1"))
        .collect();
    assert_eq!(warned.len(), 1, "{:?}", report.warnings);
    assert!(warned[0].contains("no /NeedsRendering"), "{}", warned[0]);
    assert!(
        !report
            .warnings
            .iter()
            .any(|warning| !warning.detail.contains("§K.1")
                && warning.detail.contains("NeedsRendering")),
        "{:?}",
        report.warnings
    );

    let (_, bytes) = split(&hybrid_form(), "1-2");
    let whole = open(bytes);
    let catalog = whole.catalog().expect("a catalog");
    let form = whole.get_key(&catalog, "AcroForm");
    assert!(
        form.as_dict().is_some_and(|form| form.get("XFA").is_some()),
        "every field kept keeps the packet"
    );
}

/// Three pages under a form whose `/DR` holds three fonts, each with a program of
/// [`PROGRAM`] bytes. Page 1 shows nothing; page 2 has the form's one field, a widget with
/// `widget` among its entries; page 3 has a free text note with `note` among its.
fn form_with_fonts(widget: &str, note: &str) -> Vec<u8> {
    let program = "x".repeat(PROGRAM);
    let page = |annotations: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << >>{annotations} >>"
        )
    };
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R] /DR << /Font << /Fa 8 0 R \
         /Fb 9 0 R /Fc 10 0 R >> /Encoding << /E 14 0 R >> >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_owned(),
        page(""),
        page(" /Annots [6 0 R]"),
        page(" /Annots [7 0 R]"),
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /V (x) /Rect [10 10 190 40] \
             /F 4 {widget} >>"
        ),
        format!("<< /Type /Annot /Subtype /FreeText /Contents (x) /Rect [10 10 190 40] {note} >>"),
    ];
    for (at, name) in ["AAAA", "BBBB", "CCCC"].into_iter().enumerate() {
        objects.push(format!(
            "<< /Type /Font /Subtype /TrueType /BaseFont /{name} /Program {} 0 R >>",
            at + 11
        ));
    }
    for _ in 0..3 {
        objects.push(format!(
            "<< /Length {PROGRAM} >>\nstream\n{program}\nendstream"
        ));
    }
    objects.push("<< /Type /Encoding /Differences [32 /space] >>".to_owned());
    let body = objects
        .iter()
        .enumerate()
        .fold(String::new(), |mut body, (at, object)| {
            let _ = write!(body, "{} 0 obj\n{object}\nendobj\n", at + 1);
            body
        });
    with_cross_reference(&body)
}

/// The length of each font program of [`form_with_fonts`].
const PROGRAM: usize = 20_000;

/// The names under the written form's `/DR /Font`, or `None` where it states no form.
fn default_fonts(document: &Document) -> Option<Vec<String>> {
    let catalog = document.catalog().expect("a catalog");
    let form = document.get_key(&catalog, "AcroForm");
    let resources = document.get_key(form.as_dict()?, "DR");
    let fonts = document.get_key(resources.as_dict().expect("a /DR"), "Font");
    Some(fonts.as_dict().map_or_else(Vec::new, |fonts| {
        fonts
            .iter()
            .map(|(name, _)| String::from_utf8_lossy(name.as_bytes()).into_owned())
            .collect()
    }))
}

/// ADR 11059, counted: a piece holds as many font programs as its page's annotations ask for,
/// and a page that shows no field and no such note states no form at all (§12.7.3's Table 224
/// makes the rest of the dictionary defaults for the fields).
#[test]
fn a_piece_carries_the_default_fonts_its_annotations_name_and_no_other() {
    let bytes = form_with_fonts("/DA (/Fb 10 Tf 0 g)", "/DA (/Fc 10 Tf 0 g)");
    for (page, fonts, programs) in [
        ("1", None, 0),
        ("2", Some(vec!["Fb".to_owned()]), 1),
        ("3", Some(vec!["Fc".to_owned()]), 1),
        ("2-3", Some(vec!["Fb".to_owned(), "Fc".to_owned()]), 2),
        // Every page crosses, and the producer's dictionary with them.
        ("1-3", Some(vec!["Fa".into(), "Fb".into(), "Fc".into()]), 3),
    ] {
        let (_, piece) = split(&bytes, page);
        assert_eq!(piece.len() / PROGRAM, programs, "page {page}");
        assert_eq!(default_fonts(&open(piece)), fonts, "page {page}");
    }
}

/// `pages` and `merge` write through the same subset: the pages kept decide the fonts.
#[test]
fn a_merge_of_some_pages_carries_the_default_fonts_they_name() {
    let bytes = form_with_fonts("/DA (/Fb 10 Tf 0 g)", "/DA (/Fc 10 Tf 0 g)");
    let (_, merged) = merge(&[(&bytes, "2")]).expect("one input merges");
    assert_eq!(merged.len() / PROGRAM, 1);
    assert_eq!(default_fonts(&open(merged)), Some(vec!["Fb".to_owned()]));
}

/// Where the names are not to be had from a default appearance string, they are had from the
/// other places §12.7.4.3 and §12.7.4.4 look, and where those cannot be followed all of `/DR`
/// crosses.
#[test]
fn a_font_asked_for_by_another_way_crosses() {
    let whole = || Some(vec!["Fa".to_owned(), "Fb".to_owned(), "Fc".to_owned()]);
    for (page, widget, note, fonts) in [
        // §12.7.4.4: a rich text string names a face by its family.
        ("2", "/DA (/Fb 1 Tf) /RV (<p>x</p>)", "", whole()),
        ("3", "", "/DA (/Fb 1 Tf) /RC (<p>x</p>)", whole()),
        // A script that chooses the field's font, and one that does not.
        (
            "2",
            "/DA (/Fb 1 Tf) /A << /S /JavaScript /JS (f.textFont = 'AAAA') >>",
            "",
            whole(),
        ),
        (
            "2",
            "/DA (/Fb 1 Tf) /A << /S /JavaScript /JS (f.value = 1) >>",
            "",
            Some(vec!["Fb".to_owned()]),
        ),
        // §12.5.5: a note with an appearance is drawn from that stream's own resources.
        ("3", "", "/DA (/Fb 1 Tf) /AP << /N 14 0 R >>", None),
    ] {
        let (_, piece) = split(&form_with_fonts(widget, note), page);
        assert_eq!(default_fonts(&open(piece)), fonts, "{widget}{note}");
    }
}
