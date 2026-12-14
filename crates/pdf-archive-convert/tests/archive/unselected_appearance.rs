//! An annotation whose appearance dictionary selects no stream, written showing the nothing this
//! reader draws for it (`doc/questions/A2328`, option c; ADR 7093).
//!
//! The expected values come from ISO 32000-2 §12.5.2's Table 166, whose `AS` row reads
//!
//! > (Required if the appearance dictionary AP contains one or more subdictionaries; PDF 1.2) The
//! > annotation's appearance state , which selects the applicable appearance stream from an
//! > appearance subdictionary (see 12.5.5, "Appearance streams").
//!
//! §12.5.5's Table 170, whose `N` row reads
//!
//! > (Required) The annotation's normal appearance.
//!
//! and §12.5.5's sentence on a state with no appearance:
//!
//! > PDF processors shall also attempt to provide reasonable behaviour (such as displaying nothing)
//! > if an annotation's AS entry designates an appearance state for which no appearance is defined
//! > in the appearance dictionary.
//!
//! ISO 19005-2 section 6.3.3 and ISO 19005-4 section 6.3.3 ask `/N` as the one key of the
//! dictionary, a stream for every annotation but a button widget, whose `/N` is a subdictionary.
use super::{
    Authorisations, Because, Conforming, Decision, Flavour, Level, Loss, Losses, Rewrite, Target,
    Verdict, convert, decision, document_packet, holds,
};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};

/// An empty form, the stream each state below names.
const FORM: &str =
    "<< /Type /XObject /Subtype /Form /BBox [0 0 80 80] /Length 0 >>\nstream\n\nendstream";

/// The three shapes that select nothing, each with the words its history entry says of it.
const SHAPES: [(&str, &str); 3] = [
    // Table 170's `N` is missing: an `N` naming object 0 is §7.3.10's null, and §7.3.7 reads an
    // entry whose value is null as no entry. The `/D` keeps the dictionary from stating nothing.
    (
        "<< /Type /Annot /Subtype /Stamp /Rect [10 10 90 90] /F 4 /Contents (Kept) \
         /AP << /N 0 0 R /D 7 0 R >> >>",
        "Stamp, no N, also D, no AS",
    ),
    // Table 166's `AS` names a state the subdictionary does not hold.
    (
        "<< /Type /Annot /Subtype /Stamp /Rect [10 10 90 90] /F 4 /Contents (Kept) /AS /Gone \
         /AP << /N << /On 7 0 R >> >> >>",
        "Stamp, N states On, AS Gone",
    ),
    // Table 166's `AS` is required here and absent.
    (
        "<< /Type /Annot /Subtype /Stamp /Rect [10 10 90 90] /F 4 /Contents (Kept) \
         /AP << /N << /On 7 0 R >> >> >>",
        "Stamp, N states On, no AS",
    ),
];

/// A page holding `annotation` as object 6, with [`FORM`] as object 7.
fn a_page_holding(annotation: &str, base: Conforming) -> Vec<u8> {
    Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![annotation.to_owned(), FORM.to_owned()],
        ..base
    }
    .build()
}

/// The authorisations granting the loss under test and nothing else.
fn granting_the_loss() -> Authorisations {
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::UnselectedAppearance);
    authorised
}

/// The first `Stamp` annotation the written file holds.
fn stamp(written: &Document) -> Dictionary {
    (1..64)
        .filter_map(|number| written.get(ObjectId::new(number, 0)).as_dict().cloned())
        .find(|dict| {
            written
                .get_key(dict, "Subtype")
                .as_name()
                .is_some_and(|name| name.as_bytes() == b"Stamp")
        })
        .expect("the annotation is written")
}

#[test]
fn an_appearance_dictionary_selecting_nothing_asks_for_the_loss() {
    // The window draws nothing for each shape, so writing that nothing invents no mark; what goes
    // is the producer's unselected material, which is the loss `unselected-appearance`, and with
    // nothing authorised the decision asks for it rather than writing a file.
    for (annotation, _) in SHAPES {
        let source = a_page_holding(annotation, Conforming::default());
        let (report, output) = convert(
            &source,
            Target::Four(Flavour::Plain),
            Authorisations::default(),
        );
        assert_eq!(
            decision(&report, "annotations/normal-appearance-shape"),
            Decision::Unauthorised {
                losses: Losses::one(Loss::UnselectedAppearance),
                rewrite: Rewrite::NormalAppearanceFromState,
            },
            "{annotation}"
        );
        assert!(output.is_none(), "{annotation}: and no file is written");
    }
}

#[test]
fn an_appearance_dictionary_selecting_nothing_is_written_as_one_empty_normal_appearance() {
    // Option (c) of `doc/questions/Q2328`: the annotation stays with its `/Contents`, and its
    // `/AP` becomes `<< /N s >>`, `s` a form drawing nothing over its 80 by 80 `/Rect`. A missing
    // `N`'s `/D` goes with the rest, at the same loss rather than `appearance-states` (ADR 7093).
    for target in [Target::Four(Flavour::Plain), Target::Two(Level::B)] {
        for (annotation, held) in SHAPES {
            let base = if matches!(target, Target::Two(_)) {
                Conforming::part_two()
            } else {
                Conforming::default()
            };
            let source = a_page_holding(annotation, base);
            let (report, output) = convert(&source, target, granting_the_loss());
            assert_eq!(
                decision(&report, "annotations/normal-appearance-shape"),
                Decision::Authorised {
                    losses: Losses::one(Loss::UnselectedAppearance),
                    rewrite: Rewrite::NormalAppearanceFromState,
                },
                "{annotation}"
            );
            let output = output.expect("the loss is authorised");
            let verdict = holds(&output, target);
            assert_eq!(verdict.verdict(), Verdict::Conforms, "{}", verdict.render());
            let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
            let entry = packet
                .split("stEvt:parameters")
                .find(|part| part.contains("unselected-appearance"))
                .unwrap_or_else(|| panic!("{annotation}: no history entry\n{packet}"));
            assert!(
                entry.contains(
                    "1 annotation(s) whose appearance dictionary selects no stream written drawing \
                     nothing, the appearances nothing selected removed; loss \
                     unselected-appearance: annotation 6 0 R ("
                ) && entry.contains(held),
                "{annotation}: the history names the loss and what the dictionary held: {entry}"
            );
            let written = Document::open(output).expect("the output opens");
            let stamp = stamp(&written);
            assert_eq!(
                written
                    .get_key(&stamp, "Contents")
                    .as_string()
                    .map(<[u8]>::to_vec),
                Some(b"Kept".to_vec()),
                "{annotation}: the annotation keeps its Contents"
            );
            let appearance = written.get_key(&stamp, "AP");
            let appearance = appearance.as_dict().expect("an AP is written");
            assert_eq!(
                appearance
                    .iter()
                    .map(|(key, _)| key.as_bytes().to_vec())
                    .collect::<Vec<_>>(),
                vec![b"N".to_vec()],
                "{annotation}: N is the dictionary's one key"
            );
            let Object::Stream(normal) = written.get_key(appearance, "N") else {
                panic!("{annotation}: N is a stream");
            };
            let bbox: Vec<f64> = written
                .get_key(&normal.dict, "BBox")
                .as_array()
                .expect("a BBox")
                .iter()
                .filter_map(Object::as_number)
                .collect();
            assert_eq!(
                bbox,
                vec![0.0, 0.0, 80.0, 80.0],
                "{annotation}: over its Rect"
            );
            assert!(
                written
                    .decoded_stream_data(&normal)
                    .expect("the stream decodes")
                    .iter()
                    .all(u8::is_ascii_whitespace),
                "{annotation}: and drawing nothing"
            );
        }
    }
}

#[test]
fn a_missing_normal_appearance_beside_a_down_one_is_the_same_loss_on_both_rows() {
    // The row asking `/N` alone fails too, and its `/D` leaves with the empty normal appearance
    // written in place of the dictionary, so it costs the one loss rather than two (ADR 7093).
    let (annotation, _) = SHAPES[0];
    let source = a_page_holding(annotation, Conforming::default());
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), granting_the_loss());
    assert_eq!(
        decision(
            &report,
            "annotations/appearance-dictionary-holds-only-normal"
        ),
        Decision::Authorised {
            losses: Losses::one(Loss::UnselectedAppearance),
            rewrite: Rewrite::ExtraAppearanceStatesRemoved,
        }
    );
    assert!(output.is_some(), "and the file is written");
}

#[test]
fn an_annotation_the_window_draws_a_construction_for_keeps_the_refusal() {
    // A `Text` annotation with no `N` is drawn from its own entries by §12.5.6.4's icon, so the
    // window shows a mark and writing nothing would differ from it: the refusal stays.
    let source = a_page_holding(
        "<< /Type /Annot /Subtype /Text /Rect [10 10 30 30] /F 4 /Contents (Note) \
         /AP << /N 0 0 R /D 7 0 R >> >>",
        Conforming::default(),
    );
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), granting_the_loss());
    assert!(
        matches!(
            decision(&report, "annotations/normal-appearance-shape"),
            Decision::Refused(Because::NotBuiltYet(why)) if why.contains("states no N entry")
        ),
        "{:?}",
        decision(&report, "annotations/normal-appearance-shape")
    );
    assert!(output.is_none(), "and no file is written");
}

#[test]
fn a_button_widget_selecting_nothing_keeps_the_refusal() {
    // ISO 19005 section 6.3.3 asks a button widget's `N` to be a subdictionary, so `<< /N s >>`
    // would not conform, and its states are its field's values (§12.7.5.2.3): Table 170's missing
    // `N` stays refused by its own sentence.
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        catalog: "/AcroForm << /Fields [6 0 R] >>".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Widget /FT /Btn /T (c) /Rect [10 10 90 90] /F 4 \
             /AP << /N 0 0 R /D 7 0 R >> >>"
                .to_owned(),
            FORM.to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), granting_the_loss());
    assert!(
        matches!(
            decision(&report, "annotations/normal-appearance-shape"),
            Decision::Refused(Because::NotBuiltYet(why)) if why.contains("states no N entry")
        ),
        "{:?}",
        decision(&report, "annotations/normal-appearance-shape")
    );
    assert!(output.is_none(), "and no file is written");
}
