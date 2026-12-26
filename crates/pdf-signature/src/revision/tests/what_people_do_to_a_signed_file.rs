//! What programs append to a signed file every day, each written as a program writes it with the
//! entries it takes along, against every level of certification (ISO 32000-2 §12.8.2.2.2, Table
//! 257) and against a field lock (§12.8.2.4). A comparison that calls one of these a break is as
//! wrong as one that misses a forgery.

use super::what_a_change_was::{
    LEVELS, SECOND_VALUE, TIMESTAMP, after, compared, permitted, refused, signed_with_page,
};
use super::*;

/// The catalog, its form being object 8, with `more`.
fn catalog(more: &str) -> String {
    format!(
        "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> /AcroForm 8 0 R \
         /Metadata 9 0 R {more} >>"
    )
}

/// The form with `fields` beside its own.
fn form(fields: &str) -> String {
    format!(
        "<< /Fields [5 0 R 6 0 R 7 0 R {fields}] /SigFlags 3 /DA (/Helv 0 Tf 0 g) \
         /DR << /Font << /Helv 10 0 R >> >> >>"
    )
}

/// The page with `annots`.
fn page(annots: &str) -> String {
    format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{annots}] >>")
}

/// A text field of the page that shows `value`, its appearance being object `appearance`.
fn text_field(name: &str, value: &str, appearance: u32) -> String {
    format!(
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /TU ({name} of the order) /F 4 \
         /Rect [0 0 9 9] /P 3 0 R /MK << >> /DA (/Helv 0 Tf 0 g) /V ({value}) \
         /AP << /N {appearance} 0 R >> /M (D:20260101000000Z) >>"
    )
}

/// An appearance that shows `text`.
fn showing(text: &str) -> String {
    let content = format!("/Tx BMC q BT /Helv 9 Tf 0 g 2 2 Td ({text}) Tj ET Q EMC");
    format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Resources << /Font << /Helv 10 0 R >> \
         >> /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    )
}

/// An XMP packet that says `when` the file was last written.
fn metadata(when: &str) -> String {
    format!(
        "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{when}\nendstream",
        when.len()
    )
}

/// The signed file: a certification, the empty field `Name`, the field `Total`.
fn signed() -> Vec<u8> {
    signed_with_page(
        &catalog(""),
        &page("5 0 R 6 0 R 7 0 R"),
        &[
            &text_field("Name", "", 11),
            &text_field("Total", "100", 12),
            &form(""),
            &metadata("2026-01-01"),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
            &showing(""),
            &showing("100"),
        ],
    )
}

/// `bytes` with one more update holding `objects`.
fn then(mut bytes: Vec<u8>, objects: &[(u32, String)]) -> Vec<u8> {
    let objects: Vec<(u32, &str)> = objects
        .iter()
        .map(|(number, body)| (*number, body.as_str()))
        .collect();
    update(&mut bytes, &objects, &[], 1);
    bytes
}

/// Asserts at which levels the change since the signature is permitted, and which locks it leaves
/// standing: one of the field `Total`, one of every field.
fn is(case: &str, bytes: &[u8], levels: [bool; 3], (total, all): (bool, bool)) {
    let comparison = compared(bytes.to_vec());
    for (level, is_permitted) in LEVELS.into_iter().zip(levels) {
        println!("{case}, {level:?}");
        if is_permitted {
            permitted(&comparison, level);
        } else {
            refused(&comparison, level);
        }
    }
    let only_total = FieldSelection::Include(vec!["Total".to_owned()]);
    for (selection, stands) in [(only_total, total), (FieldSelection::All, all)] {
        let judgement = comparison
            .against_transform(&transform(selection))
            .expect("a transform scoped to the catalog");
        assert_eq!(
            matches!(judgement, FieldJudgement::NoCoveredFieldChanged { .. }),
            stands,
            "{case}: {judgement:?}"
        );
    }
}

/// The four updates, one after another and each alone.
#[test]
fn what_programs_append_every_day_is_told_apart_at_every_level() {
    let form_filling = [false, true, true];
    let nothing = [true, true, true];

    // A form filler: the value and the appearance under its old number.
    let filled = [(6, text_field("Name", "Ada", 11)), (11, showing("Ada"))];
    is(
        "filled in",
        &then(signed(), &filled),
        form_filling,
        (true, false),
    );

    // A second signature, visible, over what was filled in.
    let widget = "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Signature2) /F 132 /P 3 0 R \
                  /Rect [0 0 5 5] /V 21 0 R /AP << /N 22 0 R >> /MK << >> >>";
    let second = [
        (3, page("5 0 R 6 0 R 7 0 R 20 0 R")),
        (8, form("20 0 R")),
        (20, widget.to_owned()),
        (21, SECOND_VALUE.to_owned()),
        (22, showing("Ada")),
    ];
    let alone = then(signed(), &second);
    is("signed again", &alone, form_filling, (true, false));
    let twice = then(then(signed(), &filled), &second);
    is(
        "filled in and signed again",
        &twice,
        form_filling,
        (true, false),
    );

    // A security store: certificates and responses, and the extension the catalog declares.
    let certificate = "<< /Length 4 >>\nstream\nDER.\nendstream";
    let store = "<< /Type /DSS /Certs [31 0 R] /OCSPs [32 0 R] /VRI << /AABB << /Cert [31 0 R] \
                 /OCSP [32 0 R] /TU (D:20260404000000Z) >> >> >>";
    let stored = [
        (1, catalog("/DSS 30 0 R")),
        (30, store.to_owned()),
        (31, certificate.to_owned()),
        (32, certificate.to_owned()),
    ];
    is("stored", &then(signed(), &stored), nothing, (true, true));

    // An archive timestamp after it, in a field of its own that shows nothing.
    let stamp = "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Timestamp1) /F 132 /P 3 0 R \
                 /Rect [0 0 0 0] /V 41 0 R >>";
    let stamped = |annots: &str, fields: &str| {
        [
            (3, page(&format!("{annots} 40 0 R"))),
            (8, form(&format!("{fields} 40 0 R"))),
            (40, stamp.to_owned()),
            (41, TIMESTAMP.to_owned()),
        ]
    };
    let archived = then(then(signed(), &stored), &stamped("5 0 R 6 0 R 7 0 R", ""));
    is("archived", &archived, nothing, (true, true));

    // All four in a row are the form filling and the signature among them.
    let whole = then(
        then(twice, &stored),
        &stamped("5 0 R 6 0 R 7 0 R 20 0 R", "20 0 R"),
    );
    is("all of them", &whole, form_filling, (true, false));
}

/// The document's own packet written again is none of what Table 257 lists for a level, "other
/// changes shall invalidate the signature", and it states what a reader shows as the title.
#[test]
fn the_document_s_own_packet_written_again_is_permitted_at_no_level() {
    let dated = then(signed(), &[(9, metadata("2026-02-02"))]);
    is("dated", &dated, [false; 3], (true, true));
}

/// **What signing programs write beside the seal is signing.** A field that waited for its signature
/// gets Table 167's Locked with it, and a field that is added may name in its `/DR` the form its
/// appearance draws (Table 228). A field that was hidden and is shown is more than signed.
#[test]
fn a_field_signed_is_locked_and_may_name_what_its_seal_draws() {
    let waiting = |flags: &str, more: &str| {
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Second) {flags} /P 3 0 R \
             /Rect [0 0 9 9] {more} >>"
        )
    };
    let form = "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 0 >>\nstream\n\nendstream";
    let seal = "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 0 \
                /Resources << /XObject << /FRM 10 0 R >> >> >>\nstream\n\nendstream";
    let level = Modification::FormFilling;
    let signs = "/V 8 0 R /AP << /N 9 0 R >>";
    let locked = |was: &str, now: &str| {
        let catalog = CATALOG.replace("[5 0 R]", "[5 0 R 6 0 R]");
        let bytes = signed_with_page(&catalog, &page("6 0 R"), &[&waiting(was, "")]);
        after(
            bytes,
            &[
                (6, waiting(now, signs).as_str()),
                (8, SECOND_VALUE),
                (9, seal),
                (10, form),
            ],
        )
    };
    permitted(&locked("/F 4", "/F 132"), level);
    permitted(&locked("", "/F 644"), level);
    refused(&locked("/F 2", "/F 132"), level);
    refused(&locked("/F 4", "/F 192"), level);

    let named = "/DR << /XObject << /FRM 10 0 R >> >>";
    let (listed, shown) = (CATALOG.replace("[5 0 R]", "[5 0 R 7 0 R]"), page("7 0 R"));
    let field = waiting("/F 132", &format!("{signs} {named}"));
    let added = after(
        signed_with_page(CATALOG, &page(""), &[]),
        &[
            (1, listed.as_str()),
            (3, shown.as_str()),
            (7, field.as_str()),
            (8, SECOND_VALUE),
            (9, seal),
            (10, form),
        ],
    );
    permitted(&added, level);
}
