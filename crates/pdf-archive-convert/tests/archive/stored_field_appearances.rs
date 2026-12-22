//! A form that asks for its appearances to be constructed is archived showing the value the window
//! shows, whatever appearance stream its widgets already state (`doc/adr/9773`).
//!
//! ISO 32000-2 §12.7.3's Table 224 makes `/NeedAppearances` "\[a] flag specifying whether to
//! construct appearance streams and appearance dictionaries for all widget annotations in the
//! document", and §12.7.4.3 states what is constructed: the field's value laid out inside the
//! stream's `/Tx` marked content. So a stored `/N` under the flag is not what the page shows.

use pdf_syntax::object::{Dictionary, Object};
use pdf_syntax::{Document, Limits};

use super::{
    Decision, Flavour, Rewrite, Target, Verdict, a_form_asking_for_appearances, conversion,
    decision, for_verapdf, holds, to_part_four,
};

/// The requirement the flag fails.
const FLAG: &str = "forms/need-appearances-absent-or-false";

/// A stored appearance, object 9 of the fixture and on: a tinted background, then `shown`.
fn stored(shown: &str) -> String {
    let content = format!("0.75 g 0 0 180 30 re f\n{shown}");
    format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 180 30] /Resources << /Font << /F1 7 0 R >> \
         >> /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    )
}

/// The widget of the field `Total` in a converted file, with the file it is read from.
fn converted_widget(output: Vec<u8>) -> (Document, Dictionary) {
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let widget = pdf_model::view::widgets_by_field_name(&document)["Total"][0];
    let widget = document.get(widget).as_dict().cloned().expect("the widget");
    (document, widget)
}

/// What a converted widget's `/AP` `/N` stream draws, as its decoded operators.
fn drawn(output: Vec<u8>) -> String {
    let (document, widget) = converted_widget(output);
    let appearance = document.get_key(&widget, "AP");
    let normal = document.get_key(appearance.as_dict().expect("an /AP"), "N");
    let normal = normal.as_stream().expect("a normal appearance").clone();
    let bytes = document
        .decoded_stream_data(&normal)
        .expect("the appearance decodes");
    String::from_utf8_lossy(&bytes).into_owned()
}

#[test]
fn an_empty_stored_appearance_is_archived_showing_the_fields_value() {
    // A template's own stream, filled by a program that wrote `/V` and set the flag: the window
    // lays `/V` out inside the empty `/Tx` region and keeps the background the stream draws.
    let source = a_form_asking_for_appearances(
        "/FT /Tx /V (1234) /AP << /N 9 0 R >>",
        vec![stored("/Tx BMC\nEMC")],
    );
    let (report, output) = to_part_four(&source);
    assert!(matches!(
        decision(&report, FLAG),
        Decision::Stated {
            rewrite: Rewrite::NeedAppearancesCleared,
            ..
        }
    ));
    let output = output.expect("it converts with nothing authorised");
    for_verapdf("stored-field-appearance-4.pdf", &output);
    let shown = drawn(output);
    assert!(shown.contains("(1234)"), "{shown}");
    assert!(
        shown.contains("0.75 g"),
        "the producer's marks outside /Tx stay: {shown}"
    );
    let written = &conversion(&report).appearances;
    assert_eq!(written.len(), 1, "the appearance written is named");
    assert_eq!(
        (written[0].page, written[0].subtype.as_str()),
        (0, "Widget")
    );
}

#[test]
fn an_old_value_in_a_stored_appearance_is_archived_as_the_fields_present_value() {
    let source = a_form_asking_for_appearances(
        "/FT /Tx /V (1234) /AP << /N 9 0 R >>",
        vec![stored(
            "/Tx BMC\nq BT /F1 12 Tf 0 g 2 9 Td (99) Tj ET Q\nEMC",
        )],
    );
    let (report, output) = to_part_four(&source);
    let shown = drawn(output.expect("it converts"));
    assert!(shown.contains("(1234)"), "{shown}");
    assert!(!shown.contains("(99)"), "the old value is gone: {shown}");
    assert_eq!(conversion(&report).appearances.len(), 1);
}

#[test]
fn a_save_the_old_value_held_is_kept_for_the_restore_outside_it() {
    // §8.4.2 pairs `q` with `Q` and §14.6.1 pairs `BMC` with `EMC`, and a producer may interleave
    // the two pairs, on either side of the value. The region is replaced whole, so the operator
    // it held is put back, and the output needs no repair to be read (ISO 19005 section 5.1).
    for (stored_as, mark_after) in [
        (
            "/Tx BMC\nq\nBT /F1 12 Tf 2 9 Td (99) Tj ET\nEMC\nQ\n0 0 5 5 re f",
            "Q",
        ),
        (
            "q 0.5 g\n/Tx BMC\nBT /F1 12 Tf 2 9 Td (99) Tj ET\nQ\nEMC\n0 0 5 5 re f",
            "EMC",
        ),
    ] {
        let source = a_form_asking_for_appearances(
            "/FT /Tx /V (1234) /AP << /N 9 0 R >>",
            vec![stored(stored_as)],
        );
        let (report, output) = to_part_four(&source);
        let shown = drawn(output.unwrap_or_else(|| panic!("{:?}", conversion(&report).achieved)));
        assert!(
            shown.contains("(1234)") && !shown.contains("(99)"),
            "{shown}"
        );
        let words: Vec<&str> = shown.split_whitespace().collect();
        let count = |word: &str| words.iter().filter(|shown| **shown == word).count();
        assert_eq!(count("q"), count("Q"), "{shown}");
        let square = words
            .iter()
            .rposition(|word| *word == "re")
            .expect("the square");
        assert_eq!(words[square - 5], mark_after, "{shown}");
    }
}

#[test]
fn a_text_field_stating_appearance_states_is_archived_from_the_state_as_selects() {
    // Table 170 lets any annotation's `/N` be a subdictionary; the window splices the value into
    // the state §12.5.5's `/AS` selects, so that state's own marks are what stay.
    let source = a_form_asking_for_appearances(
        "/FT /Tx /V (1234) /AS /Shown /AP << /N << /Shown 9 0 R /Other 10 0 R >> >>",
        vec![
            stored("/Tx BMC\nEMC"),
            stored("0.25 g 0 0 5 5 re f\n/Tx BMC\nEMC"),
        ],
    );
    let (_, output) = to_part_four(&source);
    let shown = drawn(output.expect("it converts"));
    assert!(shown.contains("(1234)"), "{shown}");
    assert!(
        shown.contains("0.75 g") && !shown.contains("0.25 g"),
        "{shown}"
    );
}

#[test]
fn a_check_boxs_stored_states_are_kept_as_the_producer_wrote_them() {
    // §12.7.5.2.3: a check box's states are "defined by an appearance stream in the appearance
    // dictionary of the field's widget annotation", and the value only selects among them, so
    // the flag gives a processor nothing to lay out.
    let on = "0.75 g 0 0 180 30 re f\n1 0 0 rg 2 2 8 8 re f";
    let source = a_form_asking_for_appearances(
        "/FT /Btn /V /Yes /AS /Yes /AP << /N << /Yes 9 0 R /Off 10 0 R >> >>",
        vec![stored("1 0 0 rg 2 2 8 8 re f"), stored("")],
    );
    let (report, output) = to_part_four(&source);
    let (document, widget) = converted_widget(output.expect("it converts"));
    let appearance = document.get_key(&widget, "AP");
    let states = document.get_key(appearance.as_dict().expect("an /AP"), "N");
    let states = states.as_dict().expect("the states stay a subdictionary");
    assert_eq!(states.iter().count(), 2);
    let Object::Stream(yes) = document.get_key(states, "Yes") else {
        panic!("the on state is a stream");
    };
    assert_eq!(
        document
            .decoded_stream_data(&yes)
            .expect("it decodes")
            .as_ref(),
        on.as_bytes()
    );
    assert_eq!(conversion(&report).appearances.len(), 0);
}
