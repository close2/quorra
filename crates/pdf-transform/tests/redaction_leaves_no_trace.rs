//! A redaction leaves no trace of what the region held, wherever in the file a copy of it sits.
//!
//! ISO 32000-2 §12.5.6.23 binds the processor that applies a redaction: it "shall remove all
//! traces of the specified content", and it "shall also be diligent in their consideration of all
//! content that can exist in a PDF document"; the owner's `doc/questions/A834` makes the removal
//! physical. So the fixture here puts one string in every place a PDF can carry text that
//! describes, repeats or draws the content of a region, redacts the region, and opens the output:
//! every object, every stream decoded (an object stream included, which is how a compressed
//! object's strings are reached), every string read both as its bytes and as a §7.9.2.2 text
//! string, so a UTF-16 copy is found as surely as a `PDFDocEncoding` one.
//!
//! The places divide by what the clause binds (ADR 3725):
//!
//! - **in the region**, removed: the page's content, the `/ActualText` of a marked-content
//!   sequence the removal took, the `/ActualText`, `/Alt`, `/E` and `/T` of the structure element
//!   that sequence belongs to and of its ancestors, with the `/Summary` and `/Desc` of their
//!   attribute objects (§14.8.5.7), the page's own `/Metadata` packet, every
//!   annotation whose rectangle meets the region with its `/Contents`, `/RC` and appearance, a
//!   field whose widget is there with its `/V`, the same field's value in the XFA resource — its
//!   `datasets` data value, its `form` packet value and its template default (§K.2, ADR 3789) —
//!   and the `/Redact` annotation itself, which a popup's `/Parent` would otherwise carry back in;
//! - **elsewhere**, carried and named in a [`pdf_transform::Warning`]: an outline item's title, a
//!   named destination, an embedded file, an optional content group's name, the document's own
//!   XMP packet, its information dictionary and an annotation outside the region. None of these
//!   is content *in* the region; each is the reader's to redact by its own route, and the warning
//!   is what makes that a decision rather than an accident.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot be built must fail loudly"
)]

use std::collections::HashSet;
use std::fmt::Write as _;

use pdf_syntax::{Document, Limits, Object, ObjectId};
use pdf_transform::redact::RedactPlan;
use pdf_transform::{Budget, MemorySinks, Plan, Policy, Report, Source, apply};

/// The string every place of the fixture carries.
const SECRET: &str = "SECRETX";

/// Writes `objects` (numbered from one) into a §7.5.4 cross-referenced file, `trailer` added to
/// the trailer dictionary.
fn assemble(objects: &[String], trailer: &str) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = writeln!(out, "{} 0 obj\n{object}\nendobj", index.saturating_add(1));
    }
    let at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}\n0000000000 65535 f ");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R {trailer} >>\nstartxref\n{at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A stream object's text with its `/Length` stated.
fn stream(entries: &str, data: &str) -> String {
    format!(
        "<< {entries} /Length {} >>\nstream\n{data}\nendstream",
        data.len()
    )
}

/// `text` as a §7.9.2.2 UTF-16BE text string, written in hexadecimal with its byte order mark.
fn utf16(text: &str) -> String {
    text.encode_utf16()
        .fold(String::from("<FEFF"), |mut hex, unit| {
            let _ = write!(hex, "{unit:04X}");
            hex
        })
        + ">"
}

/// A one-page tagged form document that carries [`SECRET`] in every place the module comment
/// names, with a `/Redact` annotation over the line that shows it. Each place's copy is preceded
/// by a label, so a hit says which place it is.
fn fixture() -> Vec<u8> {
    fixture_with("name")
}

/// [`fixture`], its XFA template's field named `template_field`: the PDF field is `name`, so any
/// other name is a template that does not name the field, whose places cannot be found.
fn fixture_with(template_field: &str) -> Vec<u8> {
    assemble(&fixture_objects(template_field), "/Info 27 0 R")
}

/// The objects of [`fixture_with`], numbered from one.
fn fixture_objects(template_field: &str) -> Vec<String> {
    let content = format!(
        "/P <</MCID 0>> BDC BT /F1 12 Tf 20 150 Td (KEEP) Tj ET EMC\n\
         /Span <</MCID 1 /ActualText (bdc-actual {SECRET})>> BDC \
         BT /F1 12 Tf 20 100 Td ({SECRET}) Tj ET EMC\n\
         BT /F1 12 Tf 20 92 Td ({SECRET}) Tj ET"
    );
    let mut objects = vec![
        // 1
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 9 0 R /MarkInfo << /Marked true >> \
         /Metadata 12 0 R /Outlines 13 0 R /Names << /Dests 15 0 R /EmbeddedFiles 16 0 R >> \
         /OCProperties << /OCGs [18 0 R] /D << /Order [18 0 R] >> >> /AcroForm << /Fields \
         [20 0 R] /XFA [(xdp:xdp) 28 0 R (template) 29 0 R (datasets) 30 0 R (form) 31 0 R \
         (</xdp:xdp>) 32 0 R] >> >>"
            .to_owned(),
        // 2
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        // 3
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 5 0 R \
         >> /Properties << /oc1 18 0 R >> >> /Contents 4 0 R /Annots [7 0 R 8 0 R 19 0 R 20 0 R \
         21 0 R 22 0 R] /StructParents 0 /Metadata 11 0 R >>"
            .to_owned(),
        // 4
        stream("", &content),
        // 5
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        // 6: the element whose content the region does not reach.
        "<< /Type /StructElem /S /P /P 24 0 R /Pg 3 0 R /K 0 /Alt (KEEP-ALT) >>".to_owned(),
        // 7
        format!(
            "<< /Type /Annot /Subtype /Redact /Rect [10 90 150 120] /Contents (redact-note \
             {SECRET}) /Popup 8 0 R >>"
        ),
        // 8: a popup outside the region, whose /Parent is the redaction.
        "<< /Type /Annot /Subtype /Popup /Rect [160 160 200 200] /Parent 7 0 R >>".to_owned(),
        // 9
        "<< /Type /StructTreeRoot /K [24 0 R] /ParentTree 23 0 R /ParentTreeNextKey 1 >>"
            .to_owned(),
        // 10: the element whose marked content the region takes, every alternate in UTF-16.
        format!(
            "<< /Type /StructElem /S /Span /P 24 0 R /Pg 3 0 R /K 1 /ActualText {} /Alt {} /E {} \
             /T {} >>",
            utf16(&format!("elem-actual {SECRET}")),
            utf16(&format!("elem-alt {SECRET}")),
            utf16(&format!("elem-e {SECRET}")),
            utf16(&format!("elem-t {SECRET}")),
        ),
        // 11
        stream(
            "/Type /Metadata /Subtype /XML",
            &format!("<x:xmpmeta><dc:description>page-xmp {SECRET}</dc:description></x:xmpmeta>"),
        ),
        // 12
        stream(
            "/Type /Metadata /Subtype /XML",
            &format!("<x:xmpmeta><dc:title>doc-xmp {SECRET}</dc:title></x:xmpmeta>"),
        ),
        // 13
        "<< /Type /Outlines /First 14 0 R /Last 14 0 R /Count 1 >>".to_owned(),
        // 14
        format!("<< /Title (outline {SECRET}) /Parent 13 0 R /Dest [3 0 R /XYZ 20 100 0] >>"),
        // 15
        format!("<< /Names [(dest-{SECRET}) [3 0 R /Fit]] >>"),
        // 16
        "<< /Names [(file.txt) 17 0 R] >>".to_owned(),
        // 17
        format!(
            "<< /Type /Filespec /F (file.txt) /UF (file.txt) /EF << /F 25 0 R >> /Desc \
             (file-desc {SECRET}) >>"
        ),
        // 18
        format!("<< /Type /OCG /Name (ocg {SECRET}) >>"),
        // 19: a text annotation inside the region.
        format!(
            "<< /Type /Annot /Subtype /Text /Rect [30 95 50 115] /Contents (note {SECRET}) /RC \
             (<p>rich {SECRET}</p>) >>"
        ),
        // 20: a text field merged with its widget, inside the region.
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (field-v {SECRET}) /Rect [100 \
             95 140 115] /P 3 0 R /AP << /N 26 0 R >> >>"
        ),
        // 21: a square annotation outside the region.
        format!(
            "<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] /Contents {} >>",
            utf16(&format!("outside {SECRET}"))
        ),
        // 22: a reply, outside the region, to the text annotation inside it.
        "<< /Type /Annot /Subtype /Text /Rect [160 10 180 30] /IRT 19 0 R /Contents (re: ok) >>"
            .to_owned(),
        // 23
        "<< /Nums [0 [6 0 R 10 0 R]] >>".to_owned(),
        // 24: the document element, whose subtree holds both; its attribute objects describe
        // the subtree in words (§14.8.5.6, §14.8.5.7).
        format!(
            "<< /Type /StructElem /S /Document /P 9 0 R /K [6 0 R 10 0 R] /ActualText \
             (doc-actual KEEP {SECRET}) /A [<< /O /Table /Summary (doc-summary {SECRET}) >> 0 \
             << /O /PrintField /Desc (doc-desc {SECRET}) >>] >>"
        ),
        // 25
        stream("/Type /EmbeddedFile", &format!("embedded {SECRET}")),
        // 26
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 40 20] /Resources << /Font << /F1 5 0 R \
             >> >>",
            &format!("BT /F1 10 Tf 2 5 Td (ap {SECRET}) Tj ET"),
        ),
        // 27
        format!("<< /Subject (info {SECRET}) >>"),
    ];
    objects.extend(xfa_objects(template_field));
    objects
}

/// Objects 28 to 32: §K.2's array form of the XFA resource, the field's value in three packets —
/// the template's default, the `datasets` data value and the `form` packet's value.
fn xfa_objects(template_field: &str) -> Vec<String> {
    vec![
        stream("", "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\">"),
        stream(
            "",
            &format!(
                "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\"><subform>\
                 <field name=\"{template_field}\"><ui><textEdit/></ui><value><text>xfa-default \
                 {SECRET}</text></value></field></subform></template>"
            ),
        ),
        stream(
            "",
            &format!(
                "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data>\
                 <form1><name>xfa-data {SECRET}</name></form1></xfa:data></xfa:datasets>"
            ),
        ),
        stream(
            "",
            &format!(
                "<form xmlns=\"http://www.xfa.org/schema/xfa-form/2.8/\"><subform><field \
                 name=\"name\"><value><text>xfa-form {SECRET}</text></value></field></subform>\
                 </form>"
            ),
        ),
        stream("", "</xdp:xdp>"),
    ]
}

/// The report and the bytes of the one output.
fn redact(bytes: Vec<u8>) -> (Report, Vec<u8>) {
    let sinks = MemorySinks::new();
    let report = apply(
        &Plan::Redact(RedactPlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            image_samples: None,
            on_refusal: pdf_transform::redact::OnRefusal::WriteNothing,
        }),
        &[Source::new(bytes)],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the redaction applies");
    // A sentence joined from two source lines without its continuation carries the indentation.
    let said = report.warnings.iter().map(|warning| &warning.detail);
    for sentence in said.chain(report.departures.iter().map(|departure| &departure.detail)) {
        assert!(!sentence.contains("  "), "a run of spaces in {sentence:?}");
    }
    let mut outputs = sinks.into_outputs();
    assert_eq!(outputs.len(), 1, "one source, one output");
    (report, outputs.remove(0).1)
}

/// The label in front of each [`SECRET`] in `text`: the word before it, or the key path where the
/// string stands alone.
fn labels_in(text: &str, path: &str, hits: &mut Vec<String>) {
    for (at, _) in text.match_indices(SECRET) {
        let before = text.get(..at).unwrap_or_default().trim_end();
        let label = before
            .rsplit(|c: char| c.is_whitespace() || c == '>' || c == '(')
            .next()
            .unwrap_or_default();
        hits.push(format!("{path}: {label}"));
    }
}

/// `bytes` read as Latin-1, and as UTF-16 of either byte order from either of the first two
/// bytes, so a copy in any of them is found.
fn readings(bytes: &[u8]) -> Vec<String> {
    let units = |bytes: &[u8], big: bool| -> String {
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| {
                if big {
                    u16::from_be_bytes(*pair)
                } else {
                    u16::from_le_bytes(*pair)
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    let odd = bytes.get(1..).unwrap_or_default();
    vec![
        bytes.iter().copied().map(char::from).collect(),
        units(bytes, true),
        units(bytes, false),
        units(odd, true),
        units(odd, false),
    ]
}

/// Every string an object holds, at any depth, with the key path that reaches it.
fn strings(object: &Object, path: &str, hits: &mut Vec<String>, depth: usize) {
    if depth > 32 {
        return;
    }
    match object {
        Object::String(bytes) => {
            let mut found = Vec::new();
            for reading in readings(bytes) {
                labels_in(&reading, path, &mut found);
            }
            labels_in(&pdf_syntax::text_string(bytes), path, &mut found);
            found.dedup();
            hits.extend(found.into_iter().take(1));
        }
        Object::Array(items) => {
            for item in items.iter() {
                strings(item, &format!("{path}[]"), hits, depth.saturating_add(1));
            }
        }
        Object::Dictionary(dict) => {
            for (key, value) in dict.iter() {
                let key = String::from_utf8_lossy(key.as_bytes());
                strings(
                    value,
                    &format!("{path}/{key}"),
                    hits,
                    depth.saturating_add(1),
                );
            }
        }
        Object::Stream(stream) => {
            for (key, value) in stream.dict.iter() {
                let key = String::from_utf8_lossy(key.as_bytes());
                strings(
                    value,
                    &format!("{path}/{key}"),
                    hits,
                    depth.saturating_add(1),
                );
            }
        }
        _ => {}
    }
}

/// Every place the written file still holds [`SECRET`]: its raw bytes, every object's strings,
/// every stream decoded, and the text a reader extracts from its page.
fn hits(bytes: &[u8]) -> Vec<String> {
    let mut hits = Vec::new();
    for reading in readings(bytes) {
        labels_in(&reading, "raw", &mut hits);
    }
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let size = document
        .trailer()
        .get("Size")
        .and_then(Object::as_integer)
        .and_then(|size| u32::try_from(size).ok())
        .expect("a /Size");
    for number in 1..size {
        let object = document.get(ObjectId {
            number,
            generation: 0,
        });
        strings(&object, "object", &mut hits, 0);
        if let Some(stream) = object.as_stream() {
            let data = document
                .decoded_stream_data(stream)
                .expect("every stream decodes");
            let mut found = Vec::new();
            for reading in readings(&data) {
                labels_in(&reading, "stream", &mut found);
            }
            found.sort();
            found.dedup();
            hits.extend(found);
        }
    }
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    labels_in(
        &pdf_model::interpret(&document, &page).text,
        "extracted",
        &mut hits,
    );
    hits.sort();
    hits.dedup();
    hits
}

/// The labels of the places the module comment says the clause does not bind.
const ELSEWHERE: [&str; 8] = [
    "outline",
    "dest-",
    "file-desc",
    "embedded",
    "ocg",
    "doc-xmp",
    "info",
    "outside",
];

fn elsewhere(hit: &str) -> bool {
    ELSEWHERE.iter().any(|label| hit.ends_with(label))
}

#[test]
fn no_place_the_region_binds_keeps_what_it_held() {
    let (_, out) = redact(fixture());
    let found = hits(&out);
    let bound: Vec<&String> = found.iter().filter(|hit| !elsewhere(hit)).collect();
    assert!(bound.is_empty(), "the output still holds {bound:#?}");
}

#[test]
fn every_place_elsewhere_is_carried_and_named() {
    let (report, out) = redact(fixture());
    let found = hits(&out);
    let labels: HashSet<&str> = ELSEWHERE
        .iter()
        .copied()
        .filter(|label| found.iter().any(|hit| hit.ends_with(label)))
        .collect();
    assert_eq!(labels.len(), ELSEWHERE.len(), "carried: {found:#?}");
    let warned: Vec<&str> = report
        .warnings
        .iter()
        .map(|warning| warning.detail.as_str())
        .collect();
    // A warning names the place and never repeats the text: the report is read on a terminal and
    // kept in logs, and a warning that quoted the removed words would be one more copy of them.
    assert!(
        warned.iter().all(|detail| !detail.contains(SECRET)),
        "a warning repeats the removed text: {warned:#?}"
    );
    for place in [
        "/Outlines",
        "/Dests",
        "/EmbeddedFiles",
        "/OCProperties",
        "/Metadata",
        "/Info",
        "/Annots",
    ] {
        assert!(
            warned.iter().any(|detail| detail.contains(place)),
            "no warning names {place}: {warned:#?}"
        );
    }
}

#[test]
fn what_the_removal_took_is_reported() {
    let (report, _) = redact(fixture());
    let details: Vec<&str> = report
        .departures
        .iter()
        .map(|departure| departure.detail.as_str())
        .collect();
    for phrase in [
        "/Metadata",
        "structure element",
        "marked-content",
        "annotation",
        "field",
        "XFA packet",
    ] {
        assert!(
            details.iter().any(|detail| detail.contains(phrase)),
            "no departure names {phrase}: {details:#?}"
        );
    }
}

/// The XFA packets of the written file's interactive form dictionary, each decoded, by name.
fn xfa_packets(bytes: &[u8]) -> Option<Vec<(String, String)>> {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let form = document.get_key(&catalog, "AcroForm");
    let Object::Array(packets) = document.get_key(form.as_dict()?, "XFA") else {
        return None;
    };
    Some(
        packets
            .chunks(2)
            .filter_map(|pair| {
                let [Object::String(name), value] = pair else {
                    return None;
                };
                let stream = match value {
                    Object::Reference(id) => document.get(*id),
                    other => other.clone(),
                };
                let data = document
                    .decoded_stream_data(stream.as_stream()?)
                    .expect("a packet decodes");
                Some((
                    String::from_utf8_lossy(name).into_owned(),
                    String::from_utf8_lossy(&data).into_owned(),
                ))
            })
            .collect(),
    )
}

/// §K.2's consistency kept, not only the value gone: every packet stays, each value's element
/// stays with its content emptied, so a later field of the same name still binds by its index
/// (ADR 3789).
#[test]
fn the_xfa_packets_stay_with_the_value_emptied() {
    let (_, out) = redact(fixture());
    let packets = xfa_packets(&out).expect("the XFA resource is carried");
    let packet = |wanted: &str| {
        packets
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, text)| text.as_str())
            .expect("the packet is carried")
    };
    assert!(packet("datasets").contains("<name></name>"), "{packets:#?}");
    assert!(
        packet("form").contains("<value><text></text></value>"),
        "{packets:#?}"
    );
    assert!(
        packet("template").contains("<value><text></text></value>"),
        "{packets:#?}"
    );
}

/// Where the template does not name the field, the places of its value cannot be found with
/// certainty, and `/XFA` goes whole and is said (ADR 3789): never left with the value in it.
#[test]
fn an_xfa_resource_whose_places_cannot_be_found_goes_whole() {
    let (report, out) = redact(fixture_with("other"));
    assert!(xfa_packets(&out).is_none(), "the /XFA entry is carried");
    let found = hits(&out);
    assert!(
        !found.iter().any(|hit| hit.contains("xfa-")),
        "the output still holds {found:#?}"
    );
    assert!(
        report
            .departures
            .iter()
            .any(|departure| departure.detail.contains("/XFA not written")),
        "no departure names the /XFA: {:#?}",
        report.departures
    );
}

/// An XFA template whose initialize event assigns the removed field's value writes it back when a
/// reader that runs scripts opens the form, though the splice emptied every place the value is
/// bound (§12.5.6.23's "remove all traces"; 2324-D10): `/XFA` goes whole, the script with it, and
/// the departure names the script without quoting the value.
#[test]
fn an_xfa_script_that_restates_the_value_goes_with_the_resource() {
    let mut objects = fixture_objects("name");
    // Object 29: the template, its field given an initialize event that assigns the `/V`.
    objects[28] = stream(
        "",
        &format!(
            "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\"><subform>\
             <field name=\"name\"><ui><textEdit/></ui><event activity=\"initialize\"><script \
             contentType=\"application/x-javascript\">this.rawValue = \"field-v {SECRET}\";\
             </script></event></field></subform></template>"
        ),
    );
    let (report, out) = redact(assemble(&objects, "/Info 27 0 R"));
    assert!(xfa_packets(&out).is_none(), "the /XFA entry is carried");
    let found = hits(&out);
    assert!(
        !found
            .iter()
            .any(|hit| hit.contains("field-v") || hit.contains("xfa-")),
        "the output still holds {found:#?}"
    );
    let named = report.departures.iter().find(|departure| {
        departure.detail.contains("/XFA not written") && departure.detail.contains("script")
    });
    let named = named.unwrap_or_else(|| panic!("no departure names the script: {report:#?}"));
    assert!(!named.detail.contains(SECRET), "{}", named.detail);
}

/// An interactive form calculation script of another field that assigns the removed field's value writes
/// it back into the field when a reader runs it (§12.7.5.3's calculation order; 2324-D10), so the
/// redaction is refused before anything is written, the script named by its path.
#[test]
fn an_acroform_script_that_restates_the_value_refuses_the_redaction() {
    let mut objects = fixture_objects("name");
    objects[0] = objects[0].replace("/Fields [20 0 R]", "/Fields [20 0 R 33 0 R]");
    objects[2] = objects[2].replace("22 0 R]", "22 0 R 33 0 R]");
    assert!(objects[0].contains("33 0 R") && objects[2].contains("33 0 R"));
    // 33: a field outside the region whose /AA /C calculates the removed one's value.
    objects.push(
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (total) /Rect [160 160 190 190] /P 3 0 R \
         /AA << /C << /S /JavaScript /JS 34 0 R >> >> >>"
            .to_owned(),
    );
    // 34
    objects.push(stream(
        "",
        &format!("this.getField(\"name\").value = \"field-v {SECRET}\";"),
    ));
    let sinks = MemorySinks::new();
    let refused = apply(
        &Plan::Redact(RedactPlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            image_samples: None,
            on_refusal: pdf_transform::redact::OnRefusal::WriteNothing,
        }),
        &[Source::new(assemble(&objects, "/Info 27 0 R"))],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    );
    match refused {
        Err(pdf_transform::Refusal::Assembly(detail)) => {
            assert!(
                detail.contains("§12.5.6.23") && detail.contains("/AA /C"),
                "the refusal names the clause and the script: {detail}"
            );
            assert!(!detail.contains(SECRET), "{detail}");
        }
        other => panic!("the redaction is refused: {other:?}"),
    }
    assert!(sinks.into_outputs().is_empty(), "nothing is written");
}

/// §14.7.2 Table 355 lets a structure element's `/K` hold a kid written directly as a dictionary,
/// which has no object of its own; the element marking the removed sequence is written that way
/// inside the document element here, and is restated inside it. It states an `/ID`, so the
/// element stays though the removal took all it marked (ADR 4429: the `/IDTree` names it).
#[test]
fn a_structure_element_written_directly_in_its_parent_is_restated_there() {
    let mut objects = fixture_objects("name");
    let span = objects[9].replace("/S /Span ", "/S /Span /ID (kept) ");
    objects[23] = objects[23].replace("10 0 R", &span);
    objects[9] = "null".to_owned();
    objects[22] = "<< /Nums [0 [6 0 R null]] >>".to_owned();
    let (report, out) = redact(assemble(&objects, "/Info 27 0 R"));
    let found = hits(&out);
    let bound: Vec<&String> = found.iter().filter(|hit| !elsewhere(hit)).collect();
    assert!(bound.is_empty(), "the output still holds {bound:#?}");
    assert!(
        report.departures.iter().any(|departure| departure
            .detail
            .contains("structure element written directly in object 24")),
        "no departure names the direct element: {:#?}",
        report.departures
    );
    // The element itself stays, with what does not describe the removed content: its type.
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "StructTreeRoot");
    let top = document.get_key(root.as_dict().expect("a root"), "K");
    let top = match top {
        Object::Array(items) => document.resolve(&items[0]),
        other => other,
    };
    let Object::Array(kids) = document.get_key(top.as_dict().expect("the document"), "K") else {
        panic!("the document element's /K is an array");
    };
    let span = kids[1].as_dict().expect("the direct element is carried");
    assert_eq!(
        document
            .get_key(span, "S")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Span".to_vec())
    );
}

/// Table 29 does not require the catalog's `/StructTreeRoot` to be indirect, and Table 355 lets
/// `/K` hold a kid written directly. Here the catalog states the root directly, the document
/// element is written directly in the root's `/K`, and the element marking the removed sequence
/// directly in the document element's: both are restated inside the root, which the catalog is
/// written with (ADR 3845). The span states an `/ID`, so it stays though the removal took all it
/// marked (ADR 4429).
#[test]
fn a_structure_tree_root_the_catalog_states_directly_is_restated_there() {
    let mut objects = fixture_objects("name");
    let span = objects[9]
        .replace("/P 24 0 R ", "")
        .replace("/S /Span ", "/S /Span /ID (kept) ");
    let document = objects[23]
        .replace("/P 9 0 R ", "")
        .replace("10 0 R", &span);
    let root = format!(
        "<< /Type /StructTreeRoot /K [{document}] /ParentTree 23 0 R /ParentTreeNextKey 1 >>"
    );
    objects[0] = objects[0].replace("/StructTreeRoot 9 0 R", &format!("/StructTreeRoot {root}"));
    objects[8] = "null".to_owned();
    objects[9] = "null".to_owned();
    objects[23] = "null".to_owned();
    objects[22] = "<< /Nums [0 [6 0 R null]] >>".to_owned();
    let (report, out) = redact(assemble(&objects, "/Info 27 0 R"));
    let found = hits(&out);
    let bound: Vec<&String> = found.iter().filter(|hit| !elsewhere(hit)).collect();
    assert!(bound.is_empty(), "the output still holds {bound:#?}");
    assert!(
        report.departures.iter().any(|departure| departure
            .detail
            .contains("structure tree root the catalog (object 1) states directly (at 0, 1)")),
        "no departure names the element in the root: {:#?}",
        report.departures
    );
    // The tree keeps its shape: the root still direct, the document element and the span in it.
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let Some(Object::Dictionary(root)) = catalog.get("StructTreeRoot") else {
        panic!("the catalog still states the root directly");
    };
    let Object::Array(top) = document.get_key(root, "K") else {
        panic!("the root's /K is an array");
    };
    let top = top[0].as_dict().expect("the document element is carried");
    assert!(
        top.get("ActualText").is_none(),
        "the ancestor's description goes"
    );
    let Object::Array(kids) = document.get_key(top, "K") else {
        panic!("the document element's /K is an array");
    };
    let span = kids[1].as_dict().expect("the direct element is carried");
    assert_eq!(
        document
            .get_key(span, "S")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Span".to_vec())
    );
}

/// §14.9.4 makes `/ActualText` a character substitution for the whole content its sequence
/// encloses, and nothing maps a part of the value to a part of the content. So a region that
/// takes part of such a sequence took part of what the whole value stands for (ADR 3810): the
/// value is written nowhere on the page, the codes the region left read back as themselves, and
/// the whole value is what is looked for elsewhere.
#[test]
fn a_replacement_part_of_whose_content_was_removed_is_written_nowhere() {
    let content = "/Span <</ActualText (PHRASEX)>> BDC BT /F1 12 Tf 20 100 Td (AAAA) Tj 100 0 Td \
                   (BBBB) Tj ET EMC";
    let objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /Outlines 6 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 5 0 R \
         >> >> /Contents 4 0 R /Annots [8 0 R] >>"
            .to_owned(),
        stream("", content),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Outlines /First 7 0 R /Last 7 0 R /Count 1 >>".to_owned(),
        "<< /Title (PHRASEX) /Parent 6 0 R /Dest [3 0 R /Fit] >>".to_owned(),
        "<< /Type /Annot /Subtype /Redact /Rect [15 95 60 115] >>".to_owned(),
    ];
    let (report, out) = redact(assemble(&objects, ""));
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let text = pdf_model::interpret(&document, &page).text;
    assert!(
        text.contains("BBBB") && !text.contains("AAAA") && !text.contains("PHRASEX"),
        "the kept codes read back as themselves alone: {text:?}"
    );
    let content = document
        .decoded_stream_data(
            document
                .get_key(&page.dict, "Contents")
                .as_stream()
                .expect("a stream"),
        )
        .expect("it decodes");
    assert!(
        !String::from_utf8_lossy(&content).contains("PHRASEX"),
        "the replacement is still in the page's content"
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("/Outlines")),
        "the outline that repeats the whole replacement is not named: {:#?}",
        report.warnings
    );
}

/// One document gives one file: the elements the removal emptied and the images it cleared are
/// numbered in the order the document holds them, and not in an order that changes with the run.
/// §14.4's `/ID` is a digest of the bytes written, so the whole file is compared.
#[test]
fn the_same_redaction_writes_the_same_objects_under_the_same_numbers() {
    const COUNT: usize = 12;
    let (image, element) = (9, 9 + COUNT);
    let mut content = String::new();
    for index in 0..COUNT {
        let x = 20 + index * 10;
        let _ = writeln!(
            content,
            "/P <</MCID {index}>> BDC q 8 0 0 8 {x} 100 cm /I{index} Do Q BT /F1 6 Tf {x} 100 Td \
             (A) Tj ET EMC"
        );
    }
    let listed = |first: usize| {
        (0..COUNT).fold(String::new(), |mut out, index| {
            let _ = write!(out, "{} 0 R ", first + index);
            out
        })
    };
    let named = (0..COUNT).fold(String::new(), |mut out, index| {
        let _ = write!(out, "/I{index} {} 0 R ", image + index);
        out
    });
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /MarkInfo << /Marked true >> /StructTreeRoot 7 0 R >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /StructParents 0 /Resources << \
             /Font << /F1 5 0 R >> /XObject << {named}>> >> /Contents 4 0 R /Annots [6 0 R] >>"
        ),
        stream("", &content),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Annot /Subtype /Redact /Rect [10 90 190 120] >>".to_owned(),
        format!(
            "<< /Type /StructTreeRoot /K [{}] /ParentTree 8 0 R >>",
            listed(element)
        ),
        format!("<< /Nums [0 [{}]] >>", listed(element)),
    ];
    objects.extend((0..COUNT).map(|_| {
        stream(
            "/Type /XObject /Subtype /Image /Width 2 /Height 2 /BitsPerComponent 8 /ColorSpace \
             /DeviceGray",
            "abcd",
        )
    }));
    objects.extend(
        (0..COUNT)
            .map(|index| format!("<< /Type /StructElem /S /P /P 7 0 R /Pg 3 0 R /K {index} >>")),
    );
    let written = || redact(assemble(&objects, "")).1;
    let first = written();
    assert!(
        !first.windows(4).any(|bytes| bytes == b"abcd"),
        "the images were cleared"
    );
    for _ in 0..3 {
        assert!(written() == first, "another run wrote another file");
    }
}

/// The same of the shadings whose samples a region destroys: each is written afresh as objects of
/// its own (ADR 1363), numbered in the order of the entries they replace (ADR 10264).
#[test]
fn redacted_shadings_are_written_under_the_same_numbers_each_time() {
    const COUNT: usize = 12;
    let shading = 6;
    let mut content = String::new();
    let mut named = String::new();
    for index in 0..COUNT {
        let x = 20 + index * 10;
        let _ = writeln!(content, "q {x} 100 8 40 re W n /S{index} sh Q");
        let _ = write!(named, "/S{index} {} 0 R ", shading + index);
    }
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Shading << \
             {named}>> >> /Contents 4 0 R /Annots [5 0 R] >>"
        ),
        stream("", &content),
        "<< /Type /Annot /Subtype /Redact /Rect [10 90 190 122] >>".to_owned(),
    ];
    objects.extend((0..COUNT).map(|index| {
        format!(
            "<< /ShadingType 1 /ColorSpace /DeviceGray /Matrix [8 0 0 40 {} 100] /Function {} 0 R \
             >>",
            20 + index * 10,
            shading + COUNT + index
        )
    }));
    objects.extend((0..COUNT).map(|_| {
        stream(
            "/FunctionType 0 /Domain [0 1 0 1] /Range [0 1] /Size [2 5] /BitsPerSample 8",
            "abcdefghij",
        )
    }));
    let written = || redact(assemble(&objects, "")).1;
    let first = written();
    assert!(
        !first.windows(4).any(|bytes| bytes == b"abcd"),
        "the samples were cleared"
    );
    for _ in 0..3 {
        assert!(written() == first, "another run wrote another file");
    }
}

/// ADR 4429: an element written directly in its parent's `/K` whose every content item the
/// removal took, and which states no `/ID`, is taken out of that `/K`; its sequence is written as
/// an artifact, so no `/MCID` 1 is left on the page for anything to name.
#[test]
fn a_direct_element_the_removal_emptied_is_taken_out_of_its_parent() {
    let mut objects = fixture_objects("name");
    let span = objects[9].clone();
    objects[23] = objects[23].replace("10 0 R", &span);
    objects[9] = "null".to_owned();
    objects[22] = "<< /Nums [0 [6 0 R null]] >>".to_owned();
    let (report, out) = redact(assemble(&objects, "/Info 27 0 R"));
    assert!(
        report.departures.iter().any(|departure| departure
            .detail
            .contains("structure element 24 written without 1 kid(s) of its /K")),
        "no departure names the pruning: {:#?}",
        report.departures
    );
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "StructTreeRoot");
    let top = document.get_key(root.as_dict().expect("a root"), "K");
    let top = match top {
        Object::Array(items) => document.resolve(&items[0]),
        other => other,
    };
    let Object::Array(kids) = document.get_key(top.as_dict().expect("the document"), "K") else {
        panic!("the document element's /K is an array");
    };
    assert_eq!(kids.len(), 1, "only the P is left: {kids:?}");
}

/// §14.7.5.3 Table 358's `/Obj` is "( Required; shall be an indirect reference ) The referenced
/// object": a `Link` element holds its text and an `OBJR` to a link annotation, and the region
/// takes the annotation and not the text. The removed annotation is written as the null object,
/// so an `OBJR` left in the element would name nothing; the element keeps its marked content and
/// loses the object reference (ADR 4429). The parent-tree entry under the annotation's
/// `/StructParent` is left as the producer wrote it, a key no object states (ADR 7866).
#[test]
fn an_object_reference_to_a_removed_annotation_leaves_its_element() {
    let content = "/Link <</MCID 0>> BDC BT /F1 12 Tf 20 150 Td (KEEP) Tj ET EMC";
    let objects = vec![
        // 1
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>"
            .to_owned(),
        // 2
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        // 3
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 5 0 R \
         >> >> /Contents 4 0 R /Annots [8 0 R 9 0 R] /StructParents 0 >>"
            .to_owned(),
        // 4
        stream("", content),
        // 5
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        // 6
        "<< /Type /StructTreeRoot /K [7 0 R] /ParentTree << /Nums [0 [7 0 R] 1 7 0 R] >> \
         /ParentTreeNextKey 2 >>"
            .to_owned(),
        // 7: the element, its text on the page outside the region and its link inside it.
        "<< /Type /StructElem /S /Link /P 6 0 R /Pg 3 0 R /K [0 << /Type /OBJR /Obj 9 0 R >>] >>"
            .to_owned(),
        // 8
        "<< /Type /Annot /Subtype /Redact /Rect [10 40 150 80] >>".to_owned(),
        // 9
        "<< /Type /Annot /Subtype /Link /Rect [20 50 100 70] /StructParent 1 \
         /A << /S /URI /URI (https://example.invalid/) >> >>"
            .to_owned(),
    ];
    let (_, out) = redact(assemble(&objects, ""));
    let document = Document::open_with_limits(out, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let root = document.get_key(&catalog, "StructTreeRoot");
    let top = document.get_key(root.as_dict().expect("a root"), "K");
    let element = match top {
        Object::Array(items) => document.resolve(&items[0]),
        other => other,
    };
    let element = element.as_dict().expect("the Link element").clone();
    let kids = match document.get_key(&element, "K") {
        Object::Array(items) => items.to_vec(),
        other => vec![other],
    };
    for kid in &kids {
        if let Object::Dictionary(item) = document.resolve(kid) {
            let named = document.get_key(&item, "Obj");
            assert!(
                !named.is_null(),
                "an OBJR names an object that is now null: {kids:?}"
            );
        }
    }
    assert_eq!(
        kids.iter()
            .map(|kid| document.resolve(kid).as_integer())
            .collect::<Vec<_>>(),
        vec![Some(0)],
        "the element holds its marked content alone"
    );
}

/// A file attachment annotation in the region is written as `null`, and the file it attaches is
/// written only where something else reaches it: here the document's `/EmbeddedFiles` names the
/// same file specification, so the file is carried, and the report names it as the removed
/// annotation's `/FS` (ADR 3725's *elsewhere*; 2324-D12) without quoting what it holds.
#[test]
fn a_removed_attachment_s_file_reached_elsewhere_is_named() {
    let mut objects = fixture_objects("name");
    objects[2] = objects[2].replace("22 0 R]", "22 0 R 33 0 R]");
    assert!(objects[2].contains("33 0 R"));
    // 33: a file attachment inside the region, attaching the file `/EmbeddedFiles` names.
    objects.push(
        "<< /Type /Annot /Subtype /FileAttachment /Rect [30 95 40 105] /FS 17 0 R >>".to_owned(),
    );
    let (report, _) = redact(assemble(&objects, "/Info 27 0 R"));
    let named: Vec<&str> = report
        .warnings
        .iter()
        .map(|warning| warning.detail.as_str())
        .filter(|detail| detail.contains("/FileAttachment annotation 33 0 R"))
        .collect();
    assert!(
        named
            .iter()
            .any(|detail| detail.contains("/FS") && detail.contains("17 0 R")),
        "the attachment's file is named: {:#?}",
        report.warnings
    );
    assert!(named.iter().all(|detail| !detail.contains(SECRET)));
}

/// The warnings naming what annotation 33 keeps.
fn payload_warnings(report: &Report) -> Vec<&str> {
    report
        .warnings
        .iter()
        .map(|warning| warning.detail.as_str())
        .filter(|detail| detail.contains("annotation 33 0 R"))
        .collect()
}

/// [`fixture_objects`] with a `Screen` annotation 33 in the region, whose rendition action plays
/// the media file 34 (§12.6.4.14; Table 218's `/AN` names the annotation back, and Table 166's
/// `/P` its page) and leads to a destination on the page by `/Next`.
fn with_a_screen_annotation() -> Vec<String> {
    let mut objects = fixture_objects("name");
    objects[2] = objects[2].replace("22 0 R]", "22 0 R 33 0 R]");
    objects.push(
        "<< /Type /Annot /Subtype /Screen /Rect [30 95 40 105] /P 3 0 R /A << /S /Rendition /OP 0 \
         /AN 33 0 R /R << /S /MR /C << /S /MCD /D 34 0 R >> >> \
         /Next << /S /GoTo /D [3 0 R /Fit] >> >> >>"
            .to_owned(),
    );
    objects.push("<< /Type /Filespec /F (clip) /EF << /F 35 0 R >> >>".to_owned());
    objects.push(stream("/Type /EmbeddedFile", "clip"));
    objects
}

/// A `Screen` annotation's payload is the clip its rendition plays and not what its action names
/// besides: the annotation, its page and the page's fonts are written, and none of them is the
/// clip, which nothing else reaches and so is not (ADR 9386).
#[test]
fn a_screen_annotation_whose_clip_is_gone_is_not_named() {
    let (report, _) = redact(assemble(&with_a_screen_annotation(), "/Info 27 0 R"));
    assert_eq!(payload_warnings(&report), Vec::<&str>::new());
}

/// The same clip attached to the document too: the warning names the clip's objects and no other.
#[test]
fn a_screen_annotation_s_clip_reached_elsewhere_is_named_alone() {
    let mut objects = with_a_screen_annotation();
    objects[15] = "<< /Names [(clip) 34 0 R (file.txt) 17 0 R] >>".to_owned();
    let (report, _) = redact(assemble(&objects, "/Info 27 0 R"));
    let named = payload_warnings(&report);
    assert!(
        matches!(named[..], [one] if one.contains("written in 34 0 R, 35 0 R,")),
        "{named:#?}"
    );
}

/// Table 355's `/A`: "A single attribute object or array of attribute objects associated with
/// this element", each "either a dictionary or a stream". The array written as an object of its
/// own, and an attribute object that is a stream, lose what describes the removed content as
/// direct ones do.
#[test]
fn describing_attributes_reached_by_reference_or_in_a_stream_are_taken() {
    let array = {
        let mut objects = fixture_objects("name");
        let at = objects[23].find("/A [").expect("the element's /A");
        let attributes = objects[23].split_off(at);
        objects[23].push_str("/A 33 0 R >>");
        let attributes = attributes
            .trim_start_matches("/A ")
            .trim_end_matches(">>")
            .to_owned();
        objects.push(attributes);
        objects
    };
    let in_a_stream = {
        let mut objects = fixture_objects("name");
        let at = objects[23].find("/A [").expect("the element's /A");
        objects[23].truncate(at);
        objects[23].push_str("/A 33 0 R >>");
        objects.push(stream(
            &format!("/O /Table /Summary (doc-summary {SECRET})"),
            &format!("doc-attribute-data {SECRET}"),
        ));
        objects
    };
    for objects in [array, in_a_stream] {
        let (report, out) = redact(assemble(&objects, "/Info 27 0 R"));
        for label in ["doc-summary", "doc-desc", "doc-attribute-data"] {
            assert!(
                !out.windows(label.len())
                    .any(|held| held == label.as_bytes()),
                "the output holds {label}"
            );
        }
        assert!(
            report
                .departures
                .iter()
                .any(|departure| departure.detail.contains("/A /Summary")),
            "{:#?}",
            report.departures
        );
    }
}

/// §14.7.6.2's class map gives its attribute objects to every element naming the class, so one a
/// redacted element names is kept and its description named for the reader.
#[test]
fn a_description_the_class_map_gives_is_named() {
    let mut objects = fixture_objects("name");
    objects[8] = objects[8].replace(
        "/K [24 0 R]",
        "/K [24 0 R] /ClassMap << /Wide [<< /O /Layout /Summary (no) >> << /O /Table /Summary \
         (the table) >>] >>",
    );
    objects[23] = objects[23].replace("/S /Document", "/S /Document /C [/Wide 0]");
    let (report, _) = redact(assemble(&objects, "/Info 27 0 R"));
    let named = report
        .warnings
        .iter()
        .filter(|warning| warning.detail.contains("the /Summary of the class /Wide"))
        .count();
    assert_eq!(named, 1, "{:#?}", report.warnings);
}

/// A class is a set of attributes (§14.7.6.2), which an element belongs to once however often its
/// `/C` repeats the name, and which describes it once however many attribute objects state the
/// entry: 64 elements sharing one array of 64 names of a class of 64 objects are 64 sentences.
#[test]
fn a_shared_class_is_named_once_an_element_and_a_long_list_is_counted() {
    for (elements, expected, past) in [(64usize, 64usize, 0usize), (300, 256, 44)] {
        let mut objects = fixture_objects("name");
        let first = objects.len().saturating_add(1);
        let last = first.saturating_add(elements).saturating_sub(1);
        let (names, attributes) = (last.saturating_add(1), last.saturating_add(2));
        objects[8] = objects[8].replace(
            "/K [24 0 R]",
            &format!(
                "/K [{}] /ClassMap << /Wide {attributes} 0 R >>",
                (first..=last).fold(String::new(), |list, id| list + &format!("{id} 0 R "))
            ),
        );
        // Each holds the sequence the region takes and the one it leaves, so it stays undescribed.
        objects.extend((first..=last).map(|_| {
            format!(
                "<< /Type /StructElem /S /Div /P 9 0 R /Pg 3 0 R /K [0 1] /Alt (x) /C {names} 0 R >>"
            )
        }));
        objects.push(format!("[{}]", "/Wide ".repeat(64)));
        objects.push(format!("[{}]", "<< /O /Table /Summary (s) >> ".repeat(64)));
        let (report, _) = redact(assemble(&objects, "/Info 27 0 R"));
        let said = |what: &str| {
            let warnings = report.warnings.iter();
            warnings
                .filter(|warning| warning.detail.contains(what))
                .count()
        };
        assert_eq!(said("the /Summary of the class /Wide"), expected);
        assert_eq!(
            said(&format!("{past} more description(s) the class map gives")),
            usize::from(past > 0)
        );
    }
}

/// Table 384's `/Short` "\[c]ontains a short form of the content of a TH structure element's
/// content", which describes what the region took as `/Summary` does.
#[test]
fn the_short_form_of_a_header_cell_is_taken() {
    let mut objects = fixture_objects("name");
    objects[23] = objects[23].replace("/Summary (doc-summary", "/Short (doc-short");
    let (report, out) = redact(assemble(&objects, "/Info 27 0 R"));
    assert!(
        !out.windows(9).any(|held| held == b"doc-short"),
        "the output holds the short form"
    );
    assert!(
        report
            .departures
            .iter()
            .any(|departure| departure.detail.contains("/A /Short")),
        "{:#?}",
        report.departures
    );
}
