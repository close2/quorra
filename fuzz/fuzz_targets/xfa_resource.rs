//! Fuzzes ISO 32000-2 §K.2's array form of an XFA resource: "an array specifying individual
//! packets that together make up the XFA resource", each packet the document's bytes, unchecked.
//! The input is cut at NUL bytes into the `template`, `datasets`, `config` and `localeSet`
//! packets, each written as its own stream and named in `/AcroForm /XFA` in that order, so one
//! input reaches `Resource::read`'s array reader and the `config` and `localeSet` readers behind
//! it (review 2318-X09).
//!
//! What a save does with the resource then runs: the validations a save, a submit and a print
//! ask for (`Resource::before_save`, `before_submit`, `before_print`), which parse each field's
//! value under the template's picture clauses, and the `datasets` writer's splice
//! (`Datasets::keep`), whose text this tree reads back on the next open. Each field and
//! exclusion group of the template gets one change, by its SOM name.
//!
//! **It never panics, and a splice is a packet this tree can read again**: any `Kept::text`
//! parses with `xfa_form::xml::parse` (review 2318-X07's property).

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_model::xfa::{Change, Class, Resource, Template};
use pdf_syntax::{Document, Limits};

/// The packets in the order the input's NUL bytes separate them, as §K.2's EXAMPLE 1 names them.
const PACKETS: [&str; 4] = ["template", "datasets", "config", "localeSet"];

/// The values the changes cycle through: a text, a number and a date a picture may parse, a
/// button on and off, several choices, and an emptied field — every shape `Change` has.
fn change(at: usize) -> Change {
    match at % 7 {
        0 => Change::Text("New & <value>".to_owned()),
        1 => Change::Text("1,234.50".to_owned()),
        2 => Change::Text("2024-12-31".to_owned()),
        3 => Change::On("1".to_owned()),
        4 => Change::Off,
        5 => Change::Choices(vec!["a".to_owned(), "b".to_owned()]),
        _ => Change::Cleared,
    }
}

/// Every field and exclusion group of `template` by its SOM name, each named container on the
/// way down as `name[0]` (XFA 3.3 chapter 2, *Field Names*, page 72).
fn fields(template: &Template) -> Vec<(String, Change)> {
    let mut out = Vec::new();
    for index in 0..template.container_count() {
        let Some(container) = template.get(index) else {
            continue;
        };
        if !matches!(container.class, Class::Field | Class::ExclGroup) {
            continue;
        }
        let mut names = Vec::new();
        let mut at = Some(index);
        // A container's parent precedes it, so the walk up ends; the count bounds it regardless.
        for _ in 0..template.container_count() {
            let Some(here) = at.and_then(|index| template.get(index)) else {
                break;
            };
            if let Some(name) = &here.name {
                names.push(format!("{name}[0]"));
            }
            at = here.parent;
        }
        names.reverse();
        out.push((names.join("."), change(out.len())));
    }
    out
}

/// The document around the packets: a catalog whose `/AcroForm /XFA` is §K.2's array, one
/// stream per packet, each stated with its exact `/Length`.
fn document_around(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len().saturating_add(512));
    out.extend_from_slice(b"%PDF-1.7\n");
    let parts: Vec<&[u8]> = input.splitn(PACKETS.len(), |byte| *byte == 0).collect();
    let mut array = String::new();
    for (at, name) in PACKETS.iter().enumerate().take(parts.len()) {
        array.push_str(&format!("({name}) {} 0 R ", at + 4));
    }
    out.extend_from_slice(
        format!(
            "1 0 obj <</Type /Catalog /Pages 2 0 R /AcroForm <</Fields [] /XFA [{array}]>>>> endobj\n\
             2 0 obj <</Type /Pages /Kids [3 0 R] /Count 1>> endobj\n\
             3 0 obj <</Type /Page /Parent 2 0 R /MediaBox [0 0 200 100]>> endobj\n"
        )
        .as_bytes(),
    );
    for (at, part) in parts.iter().enumerate() {
        out.extend_from_slice(
            format!("{} 0 obj <</Length {}>> stream\n", at + 4, part.len()).as_bytes(),
        );
        out.extend_from_slice(part);
        out.extend_from_slice(b"\nendstream endobj\n");
    }
    // No cross-reference table: `Document::open` recovers by scanning, as every fuzz target here
    // relies on.
    out.extend_from_slice(
        format!("trailer <</Size {} /Root 1 0 R>>\n%%EOF\n", parts.len() + 4).as_bytes(),
    );
    out
}

fuzz_target!(|input: &[u8]| {
    // Past this the input says nothing new about the readers and only tests the memory budget.
    if input.len() > 64 * 1024 {
        return;
    }
    let Ok(document) = Document::open_with_limits(document_around(input), Limits::default()) else {
        return;
    };
    let Some(Ok(resource)) = Resource::read(&document) else {
        return;
    };
    let changes = fields(&resource.template);
    let _ = resource.before_save(&changes);
    let _ = resource.before_submit(&changes);
    let _ = resource.before_print(&changes);
    let kept = resource.datasets.keep(
        &resource.template,
        (&resource.locales, &resource.config),
        &changes,
    );
    if let Some(text) = kept.text {
        assert!(
            xfa_form::xml::parse(text.as_bytes()).is_ok(),
            "the spliced datasets packet does not parse again"
        );
    }
});
