//! What an update adds and what only carries it (ISO 32000-2 §12.8.2.2.2, Table 257): the layouts
//! honest producers give a signature, a store and a timestamp, and the same objects used to show
//! something.

use super::super::Kind;
use super::what_a_change_was::{
    LEVELS, SECOND_VALUE, TIMESTAMP, after, compared, permitted, refused, refused_or_not_ranked,
    signed_with_page, total_locked,
};
use super::*;

/// The invisible widget of a timestamp (§12.7.5.5), its value object `value`.
fn invisible(value: u32) -> String {
    format!(
        "<< /FT /Sig /T (t{value}) /V {value} 0 R /Type /Annot /Subtype /Widget /P 3 0 R /F 132 \
         /Rect [0 0 0 0] >>"
    )
}

/// Appends an update whose section is a cross-reference stream, `carried` in an object stream
/// where there are any and `plain` beside it. Object 80 is the object stream and 81 the table,
/// with `entries` in its dictionary and `records`, in hexadecimal, after its own.
fn update_by_streams(
    bytes: &mut Vec<u8>,
    plain: &[(u32, &str)],
    carried: &[(u32, &str)],
    entries: &str,
    records: (&str, &str),
) {
    let text = String::from_utf8(bytes.clone()).expect("ascii");
    let previous: usize = text
        .rfind("startxref\n")
        .and_then(|at| text[at..].lines().nth(1))
        .and_then(|line| line.trim().parse().ok())
        .expect("the previous section");
    let mut out = String::new();
    let (mut index, mut data) = (String::new(), String::new());
    for (number, body) in plain {
        let _ = write!(index, "{number} 1 ");
        let _ = write!(data, "01{:06x}00", text.len().saturating_add(out.len()));
        let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
    }
    if !carried.is_empty() {
        let (mut heads, mut bodies) = (String::new(), String::new());
        for (at, (number, body)) in carried.iter().enumerate() {
            let _ = write!(heads, "{number} {} ", bodies.len());
            let _ = write!(bodies, "{body} ");
            let _ = write!(index, "{number} 1 ");
            let _ = write!(data, "02000050{at:02x}");
        }
        let _ = write!(index, "80 1 ");
        let _ = write!(data, "01{:06x}00", text.len().saturating_add(out.len()));
        let _ = write!(
            out,
            "80 0 obj\n<< /Type /ObjStm /N {} /First {} /Length {} >>\nstream\n{heads}{bodies}\n\
             endstream\nendobj\n",
            carried.len(),
            heads.len(),
            heads.len().saturating_add(bodies.len()),
        );
    }
    let table = text.len().saturating_add(out.len());
    let _ = write!(index, "81 1 {}", records.0);
    let _ = write!(data, "01{table:06x}00{}>", records.1);
    let _ = write!(
        out,
        "81 0 obj\n<< /Type /XRef /Size 82 /Root 1 0 R /Prev {previous} /W [1 3 1] \
         /Index [{index}] /Filter /ASCIIHexDecode /Length {} {entries} >>\nstream\n{data}\n\
         endstream\nendobj\nstartxref\n{table}\n%%EOF\n",
        data.len(),
    );
    bytes.extend_from_slice(out.as_bytes());
}

/// A page naming `annots` and a catalog whose form names `fields`, with `more` in the catalog.
fn placed(annots: &str, fields: &str, more: &str) -> (String, String) {
    (
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> {more} \
             /AcroForm << /Fields {fields} /SigFlags 3 >> >>"
        ),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots {annots} >>"),
    )
}

/// **The table of an update is a picture too where a widget shows it.** §7.5.8.3 reads a record of
/// a type it does not define as a reference to the null object, so a cross-reference stream may
/// hold any bytes in records nobody uses, and `/AP` may name any stream. The control is the same
/// table with nothing showing it.
#[test]
fn a_cross_reference_stream_that_something_shows_is_not_only_a_table() {
    let (catalog, page) = placed("[60 0 R]", "[5 0 R 60 0 R]", "");
    let form = "/Subtype /Form /BBox [0 0 10 10] /Resources << >>";
    // ` 0 0 9 9 re f  `, five bytes to a record of type 32.
    let marks = "203020302039203920726520662020";
    for (shown, is_shown) in [("", false), ("/AP << /N 81 0 R >>", true)] {
        for rect in ["[0 0 10 10]", "[0 0 0 0]"] {
            let widget = format!(
                "<< /FT /Sig /T (t) /V 61 0 R /Type /Annot /Subtype /Widget /P 3 0 R /F 132 \
                 /Rect {rect} {shown} >>"
            );
            let objects = [
                (1, catalog.as_str()),
                (3, page.as_str()),
                (60, widget.as_str()),
                (61, TIMESTAMP),
            ];
            let mut bytes = signed_file(&[]);
            update_by_streams(&mut bytes, &objects, &[], form, ("1000 3", marks));
            let comparison = compared(bytes);
            if is_shown && rect == "[0 0 10 10]" {
                refused_or_not_ranked(&comparison, Modification::None);
            } else if !is_shown {
                permitted(&comparison, Modification::None);
            }
        }
    }
    // The page itself may be what names it, signed while the number stood for nothing.
    let drawn = page.replace("/Annots [60 0 R]", "/Contents 81 0 R");
    let mut bytes = signed_with_page(CATALOG, &drawn, &[]);
    update_by_streams(&mut bytes, &[], &[], form, ("1000 3", marks));
    for level in LEVELS {
        refused_or_not_ranked(&compared(bytes.clone()), level);
    }
}

/// **An object stream carries an update and says nothing of its own** (§7.5.7): the objects in it
/// are each judged, so a store or a timestamp written that way is one. One a widget shows is what
/// that widget shows.
#[test]
fn an_update_written_in_an_object_stream_is_what_the_objects_in_it_are() {
    let (catalog, page) = placed("[60 0 R]", "[5 0 R 60 0 R]", "/DSS << /Certs [70 0 R] >>");
    let certificate = "<< /Length 0 >>\nstream\n\nendstream";
    let widget = invisible(61);
    let carried = [
        (1, catalog.as_str()),
        (3, page.as_str()),
        (60, widget.as_str()),
    ];
    let mut bytes = signed_file(&[]);
    let plain = [(61, TIMESTAMP), (70, certificate)];
    update_by_streams(&mut bytes, &plain, &carried, "", ("", ""));
    for level in LEVELS {
        permitted(&compared(bytes.clone()), level);
    }

    let showing = widget.replace("[0 0 0 0]", "[0 0 10 10] /AP << /N 80 0 R >>");
    let carried = [
        (1, catalog.as_str()),
        (3, page.as_str()),
        (60, showing.as_str()),
    ];
    let mut bytes = signed_file(&[]);
    update_by_streams(&mut bytes, &plain, &carried, "", ("", ""));
    refused_or_not_ranked(&compared(bytes), Modification::None);

    // What an object stream carries is still a change where it is one.
    let mut bytes = signed_file(&[]);
    let enlarged = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 90 90] >>";
    update_by_streams(&mut bytes, &[], &[(3, enlarged)], "", ("", ""));
    refused(&compared(bytes), Modification::FormFillingAndAnnotation);
}

/// **An entry is what it is in the dictionary it stands in.** A resource may be called `/DSS`,
/// `/Annots` or `/Fields`: a page that draws one the signed file left undefined shows whatever an
/// update puts there, though the catalog lists the same stream as a certificate.
#[test]
fn a_resource_named_as_a_store_or_an_array_is_not_registered_with_one() {
    let catalog = CATALOG.replace("/AcroForm", "/DSS << /Certs [70 0 R] >> /AcroForm");
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 7 0 R \
                /Resources << /XObject 6 0 R >> >>";
    let drawing = "<< /Length 7 >>\nstream\n/DSS Do\nendstream";
    let signed = signed_with_page(CATALOG, page, &["<< >>", drawing]);
    let comparison = after(
        signed,
        &[(1, &catalog), (6, "<< /DSS 70 0 R >>"), (70, APPEARANCE)],
    );
    for level in LEVELS {
        refused_or_not_ranked(&comparison, level);
    }

    // A colour space whose third element is the function its tint is read by.
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [] \
                /Resources << /ColorSpace 6 0 R >> >>";
    let field = invisible(61).replace("<<", "<< /FunctionType 2 /N 1 /Domain [0 1]");
    let signed = signed_with_page(
        CATALOG,
        page,
        &["<< /Annots [7 0 R 7 0 R 7 0 R] >>", "/Separation"],
    );
    let comparison = after(
        signed,
        &[
            (6, "<< /Annots [7 0 R 7 0 R 7 0 R 60 0 R] >>"),
            (60, &field),
            (61, TIMESTAMP),
        ],
    );
    for level in LEVELS {
        refused_or_not_ranked(&comparison, level);
    }
}

/// A submit-form action names the fields it sends (ISO 32000-2 Table 239), and a field added to
/// that list is not one added to the form.
#[test]
fn a_field_added_to_what_an_action_sends_is_not_a_field_added_to_the_form() {
    let action = |fields: &str| format!("<< /S /SubmitForm /F (x) /Fields {fields} >>");
    let catalog = CATALOG.replace("/AcroForm", "/OpenAction 6 0 R /AcroForm");
    let widget = invisible(61);
    for (listed, number, now) in [
        ("[5 0 R]", 6, action("[5 0 R 60 0 R]")),
        ("7 0 R", 7, "[5 0 R 60 0 R]".to_owned()),
    ] {
        let signed = signed_file_under(&catalog, &[&action(listed), "[5 0 R]"]);
        for value in [TIMESTAMP, SECOND_VALUE] {
            let comparison = after(
                signed.clone(),
                &[(number, &now), (60, &widget), (61, value)],
            );
            for level in LEVELS {
                refused_or_not_ranked(&comparison, level);
            }
        }
    }
}

/// **Each layout a producer gives the levels of `PAdES` is read as what it is**: a signature with a
/// timestamp inside it (B-T), a store after it (B-LT), a document timestamp after that (B-LTA)
/// and another store and timestamp when the first expire. The arrays of the page and of the form
/// are written in their dictionaries, as objects of their own, or as new objects.
#[test]
fn a_store_and_timestamps_after_a_second_signature_are_what_they_are() {
    // Where the arrays stand before the updates, and where after them.
    for (before, now) in [(false, false), (true, true), (false, true)] {
        let array = |number: u32, members: &str, own: bool| {
            if own {
                format!("{number} 0 R")
            } else {
                format!("[{members}]")
            }
        };
        let written = |annots: &str, fields: &str, more: &str, own: bool| {
            // The arrays an update makes objects of are new ones where the signed file had none.
            let (on_page, in_form) = if before { (6, 7) } else { (8, 9) };
            let (catalog, page) = placed(
                &array(on_page, annots, own),
                &array(in_form, fields, own),
                more,
            );
            [
                (1, catalog),
                (3, page),
                (on_page, format!("[{annots}]")),
                (in_form, format!("[{fields}]")),
            ]
        };
        let signed = || {
            let [(_, catalog), (_, page), (_, annots), (_, fields)] =
                written("", "5 0 R", "", before);
            // A file that writes the arrays in place has two spare objects in their stead.
            signed_with_page(&catalog, &page, &[&annots, &fields])
        };
        let (field, stamp, renewed) = (invisible(21), invisible(61), invisible(63));
        let certificate = "<< /Length 0 >>\nstream\n\nendstream";
        let add = |bytes: &mut Vec<u8>, arrays: [(u32, String); 4], more: &[(u32, &str)]| {
            let mut objects: Vec<(u32, &str)> = arrays
                .iter()
                .filter(|(number, _)| now || *number < 6)
                .map(|(number, body)| (*number, body.as_str()))
                .collect();
            objects.extend_from_slice(more);
            update(bytes, &objects, &[], 1);
        };
        let store = |last: u32| format!("/DSS << /Certs [70 0 R {last} 0 R] >>");

        // The timestamp alone, at the level that permits no change.
        let mut stamped = signed();
        add(
            &mut stamped,
            written("60 0 R", "5 0 R 60 0 R", "", now),
            &[(60, &stamp), (61, TIMESTAMP)],
        );
        for level in LEVELS {
            permitted(&compared(stamped.clone()), level);
        }

        let mut bytes = signed();
        add(
            &mut bytes,
            written("20 0 R", "5 0 R 20 0 R", "", now),
            &[(20, &field), (21, SECOND_VALUE)],
        );
        refused(&compared(bytes.clone()), Modification::None);
        permitted(&compared(bytes.clone()), Modification::FormFilling);
        add(
            &mut bytes,
            written("20 0 R", "5 0 R 20 0 R", &store(70), now),
            &[(70, certificate)],
        );
        permitted(&compared(bytes.clone()), Modification::FormFilling);
        add(
            &mut bytes,
            written("20 0 R 60 0 R", "5 0 R 20 0 R 60 0 R", &store(70), now),
            &[(60, &stamp), (61, TIMESTAMP)],
        );
        permitted(&compared(bytes.clone()), Modification::FormFilling);
        let again = TIMESTAMP.replace("0badcafe", "0badcaff");
        add(
            &mut bytes,
            written(
                "20 0 R 60 0 R 62 0 R",
                "5 0 R 20 0 R 60 0 R 62 0 R",
                &store(71),
                now,
            ),
            &[(62, &renewed), (63, &again), (71, certificate)],
        );
        for level in [
            Modification::FormFilling,
            Modification::FormFillingAndAnnotation,
        ] {
            permitted(&compared(bytes.clone()), level);
        }
        refused_or_not_ranked(&compared(bytes), Modification::None);
    }
}

/// A store's update that also takes an annotation off the page, or lists one nobody added, has
/// more in it than the store, whatever came before.
#[test]
fn a_store_does_not_carry_an_annotation_away_with_it() {
    let note = "<< /Type /Annot /Subtype /Text /Rect [0 0 5 5] /Contents (No) >>";
    let (catalog, page) = placed("[6 0 R]", "[5 0 R]", "");
    for (then, now) in [("[6 0 R]", "[60 0 R]"), ("[]", "[6 0 R 60 0 R]")] {
        let signed = signed_with_page(&catalog, &page.replace("[6 0 R]", then), &[note]);
        let changed = page.replace("[6 0 R]", now);
        let comparison = after(
            signed,
            &[(3, &changed), (60, &invisible(61)), (61, TIMESTAMP)],
        );
        for level in [Modification::None, Modification::FormFilling] {
            refused_or_not_ranked(&comparison, level);
        }
    }
}

/// An object an update writes again as it stood changes nothing, so it does not keep the store
/// beside it from being all the update added.
#[test]
fn an_object_written_again_beside_a_store_is_not_a_change() {
    let catalog = CATALOG.replace("/AcroForm", "/DSS << /Certs [70 0 R] >> /AcroForm");
    let field = "<< /Subtype /Widget /V 4 0 R /T (Signature1) /FT /Sig >>";
    let comparison = after(
        signed_file(&[]),
        &[
            (1, &catalog),
            (5, field),
            (70, "<< /Length 0 >>\nstream\n\nendstream"),
        ],
    );
    for level in LEVELS {
        permitted(&comparison, level);
    }
}

/// **A timestamp with a visible seal is a signing** (Table 257's level 2), the seal's appearance
/// with it as Table 166 asks for one, and a change where none is permitted. One whose widget covers
/// nothing shows nothing, whatever appearance it states.
#[test]
fn a_timestamps_seal_is_signing_and_an_empty_one_is_nothing() {
    let (catalog, page) = placed("[60 0 R]", "[5 0 R 60 0 R]", "");
    let seal = "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 0 \
                /Resources << /Font << /F 71 0 R >> >> >>\nstream\n\nendstream";
    for (rect, is_seen) in [
        ("[0 0 100 40]", true),
        ("[0 0 0 0]", false),
        ("[0 0 0]", true),
    ] {
        let widget = invisible(61).replace("[0 0 0 0]", &format!("{rect} /AP << /N 70 0 R >>"));
        let comparison = after(
            signed_file(&[]),
            &[
                (1, &catalog),
                (3, &page),
                (60, &widget),
                (61, TIMESTAMP),
                (70, seal),
                (71, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"),
            ],
        );
        if is_seen {
            refused(&comparison, Modification::None);
        } else {
            permitted(&comparison, Modification::None);
        }
        permitted(&comparison, Modification::FormFilling);
        permitted(&comparison, Modification::FormFillingAndAnnotation);
    }
}

/// An empty signature field that was drawn as a place to sign, and that a timestamp fills, keeps
/// what it showed or is a change to the page.
#[test]
fn a_timestamp_in_a_field_already_there_changes_nothing_the_page_shows() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [6 0 R] >>";
    let field = |more: &str| {
        format!("<< /FT /Sig /T (t) /Type /Annot /Subtype /Widget /Rect [0 0 9 9] {more} >>")
    };
    let empty = field("/AP << /N 7 0 R >>");
    let signed = || signed_with_page(FORM_WITH_A_PLACE, page, &[&empty, APPEARANCE]);
    let kept = field("/AP << /N 7 0 R >> /V 61 0 R");
    let gone = field("/V 61 0 R");
    let comparison = after(signed(), &[(6, &kept), (61, TIMESTAMP)]);
    for level in LEVELS {
        permitted(&comparison, level);
    }
    let comparison = after(signed(), &[(6, &gone), (61, TIMESTAMP)]);
    refused(&comparison, Modification::None);
    permitted(&comparison, Modification::FormFilling);
    // The entries stand and the stream they name does not.
    let drawn = APPEARANCE.replace("/BBox", "/Matrix [2 0 0 2 0 0] /BBox");
    assert_ne!(drawn, APPEARANCE);
    let comparison = after(signed(), &[(6, &kept), (61, TIMESTAMP), (7, &drawn)]);
    refused(&comparison, Modification::None);
}

/// A catalog whose form holds the fixture's signature and the empty field, object 6.
const FORM_WITH_A_PLACE: &str = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                                 /AcroForm << /Fields [5 0 R 6 0 R] /SigFlags 3 >> >>";

/// **What a locked field's widget shows is the field, though nothing in the form names that
/// widget** (Table 191's `/Parent`): the update replaces the stream alone, a font it draws with, or
/// the value the widget states.
#[test]
fn what_a_widget_beside_the_form_shows_is_its_fields() {
    let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                   /AcroForm << /Fields [5 0 R 6 0 R] /SigFlags 3 >> >>";
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [7 0 R] >>";
    let widget = "<< /Type /Annot /Subtype /Widget /Rect [0 0 9 9] /Parent 6 0 R \
                  /AP << /N 8 0 R >> /V 10 0 R >>";
    let shown = |more: &str| {
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 0 {more} \
             /Resources << /Font << /F 9 0 R >> >> >>\nstream\n\nendstream"
        )
    };
    let font = |face: &str| format!("<< /Type /Font /Subtype /Type1 /BaseFont /{face} >>");
    let (replaced, bold) = (shown("/Matrix [2 0 0 2 0 0]"), font("Helvetica-Bold"));
    for (name, covered) in [("Total", true), ("Other", false)] {
        let field = format!("<< /FT /Tx /T ({name}) >>");
        for written in [widget.to_owned(), page.replace("7 0 R", widget)] {
            let in_place = written != widget;
            let (page, widget) = if in_place {
                (written.as_str(), "null")
            } else {
                (page, widget)
            };
            let signed = || {
                signed_with_page(
                    catalog,
                    page,
                    &[&field, widget, &shown(""), &font("Helvetica"), "(1)"],
                )
            };
            for change in [(8, replaced.as_str()), (9, bold.as_str()), (10, "(2)")] {
                let judgement = total_locked(signed(), &[change]);
                let says_nothing_of_it =
                    matches!(judgement, FieldJudgement::NoCoveredFieldChanged { .. });
                // A widget written in the page's own array has no number to be followed from, and
                // then the answer is that this is not decided.
                assert_eq!(
                    !says_nothing_of_it,
                    covered || in_place,
                    "{name}, in place {in_place}, object {}: {judgement:?}",
                    change.0
                );
            }
        }
    }
}

/// **A timestamp's field may state what a signature field needs, and what else it states is taken
/// to show or to act** (ADR 9970). `/BG` belongs in `/MK` (Table 192), and one beside it is an
/// entry of no table; a kid of the field that is no widget of its own is another field.
#[test]
fn a_timestamps_field_may_hold_only_what_shows_and_does_nothing() {
    let (catalog, page) = placed("[60 0 R]", "[5 0 R 60 0 R]", "");
    let widget = "/FT /Sig /T (t) /V 61 0 R /Type /Annot /Subtype /Widget /P 3 0 R /F 132";
    let with = |rest: &str| {
        let field = format!("<< {widget} {rest} >>");
        after(
            signed_file(&[]),
            &[(1, &catalog), (3, &page), (60, &field), (61, TIMESTAMP)],
        )
    };
    for rest in [
        "/Rect [0 0 10 10]",
        "/Rect [0 0 10 10] /MK << /R 90 >>",
        "/Rect [0 0 10 10] /MK << >> /BS << /W 0 >> /DA (/Helv 0 Tf 0 g)",
        "/Rect [0 0 0 0] /MK << /BG [1 1 1] >> /DR << >> /NM (x) /M (D:20260101)",
        "/Rect [0 0 0 0] /Ff 1 /Border [0 0 0] /H /N /Q 0",
    ] {
        permitted(&with(rest), Modification::None);
    }
    for rest in [
        "/Rect [0 0 10 10] /BG [1 1 1]",
        "/Rect [0 0 10 10] /MK << /BG [1 1 1] >>",
        "/Rect [0 0 10 10] /MK << /CA (Paid) >>",
        "/Rect [0 0 0 0] /A << /S /URI /URI (x) >>",
        "/Rect [0 0 0 0] /AA << /PO << /S /URI /URI (x) >> >>",
        "/Rect [0 0 10 10] /TU (Approved by the board)",
        "/Rect [0 0 0 0] /Kids [5 0 R]",
        "/Rect [0 0 0 0] /Kids [<< /FT /Tx /T (x) /V (Paid) >>]",
    ] {
        refused_or_not_ranked(&with(rest), Modification::None);
    }
}

/// A timestamp whose field stands apart from its widgets: carved out where no widget shows
/// anything, and one signature applied where one of them is a seal.
#[test]
fn a_timestamp_with_two_widgets_is_what_the_seal_among_them_makes_it() {
    let (catalog, page) = placed("[62 0 R 63 0 R]", "[5 0 R 60 0 R]", "");
    let field = "<< /FT /Sig /T (t) /V 61 0 R /Kids [62 0 R 63 0 R] >>";
    let widget = |rest: &str| {
        format!("<< /Parent 60 0 R /Type /Annot /Subtype /Widget /P 3 0 R /F 132 {rest} >>")
    };
    let hidden = widget("/Rect [0 0 0 0]");
    let seal = widget("/Rect [0 0 9 9] /AP << /N 70 0 R >>");
    for (second, is_a_seal) in [(&hidden, false), (&seal, true)] {
        let mut objects = vec![
            (1, catalog.as_str()),
            (3, page.as_str()),
            (60, field),
            (61, TIMESTAMP),
            (62, hidden.as_str()),
            (63, second.as_str()),
        ];
        if is_a_seal {
            objects.push((70, APPEARANCE));
        }
        let comparison = after(signed_file(&[]), &objects);
        if is_a_seal {
            refused(&comparison, Modification::None);
        } else {
            permitted(&comparison, Modification::None);
        }
        permitted(&comparison, Modification::FormFilling);
    }
}

/// **What an update is written in is not that where a field's value is it too.** The streams of
/// an update that fills a field in are the update's table and its container; named by the field's
/// `/V` they are text a person reads (§12.7.5.3 has a text field's value be a stream).
#[test]
fn an_updates_own_stream_that_is_a_fields_value_is_not_only_a_container() {
    let catalog = CATALOG.replace("[5 0 R]", "[5 0 R 6 0 R]");
    let field = |value: &str| format!("<< /FT /Tx /T (Total) {value} >>");
    for (value, is_one) in [("(9)", false), ("81 0 R", true), ("80 0 R", true)] {
        let mut bytes = signed_file_under(&catalog, &[&field("")]);
        let filled = field(&format!("/V {value}"));
        let note = "<< /Type /Annot /Subtype /Text /Rect [0 0 5 5] >>";
        update_by_streams(&mut bytes, &[(6, &filled)], &[(70, note)], "", ("", ""));
        let comparison = compared(bytes);
        let kinds: Vec<_> = comparison
            .kinds()
            .into_iter()
            .map(|(kind, _)| kind)
            .collect();
        assert_eq!(kinds.contains(&Kind::Unclassified), is_one);
    }
}

/// `/SigFlags` says something of the signatures in the form dictionary alone (Table 224): a
/// resource of that name is drawn.
#[test]
fn a_resource_named_sig_flags_is_a_resource() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] \
                /Resources << /XObject 6 0 R >> >>";
    let signed = signed_with_page(
        CATALOG,
        page,
        &["<< /SigFlags 7 0 R >>", APPEARANCE, APPEARANCE],
    );
    let comparison = after(signed, &[(6, "<< /SigFlags 8 0 R >>")]);
    for level in LEVELS {
        refused(&comparison, level);
    }
}

/// An object is identified by its generation (§7.3.10), an array as well as a dictionary, and a
/// page the tree names at another generation is gone from it whatever joined the tree beside it.
#[test]
fn an_array_or_a_page_at_another_generation_is_not_the_one_that_was_signed() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots 6 0 R >>";
    let note = "<< /Type /Annot /Subtype /Text /Rect [0 0 5 5] >>";
    let mut bytes = signed_with_page(CATALOG, page, &["[7 0 R]", note]);
    update(&mut bytes, &[(6, "[7 0 R]")], &[], 1);
    for level in LEVELS {
        permitted(&compared(bytes.clone()), level);
    }
    let at = std::str::from_utf8(&bytes)
        .expect("ascii")
        .rfind("6 0 obj")
        .expect("the array again");
    bytes[at.saturating_add(2)] = b'1';
    for level in LEVELS {
        refused(&compared(bytes.clone()), level);
    }

    let catalog = CATALOG.replace(
        "/AcroForm",
        "/Names << /Templates << /Names [(S) 6 0 R] >> >> /AcroForm",
    );
    let template = "<< /Type /Template /MediaBox [0 0 10 10] /Contents 7 0 R >>";
    let content = "<< /Length 9 >>\nstream\n0 0 10 10\nendstream";
    let spawned = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 7 0 R >>";
    for (kids, is_gone) in [("3 0 R 9 0 R", false), ("3 1 R 9 0 R", true)] {
        let signed = signed_file_under(&catalog, &[template, content]);
        let tree = format!("<< /Type /Pages /Count 2 /Kids [{kids}] >>");
        let comparison = after(signed, &[(2, &tree), (9, spawned)]);
        if is_gone {
            refused(&comparison, Modification::FormFilling);
        } else {
            permitted(&comparison, Modification::FormFilling);
        }
    }
}
