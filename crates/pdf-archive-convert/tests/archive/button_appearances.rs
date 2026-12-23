//! A push button with no appearance dictionary, and an appearance dictionary stating no entry.
//!
//! The expected values come from four places, named on each test: ISO 19005-2 section 6.3.3 and
//! ISO 19005-4 section 6.3.3 (an appearance dictionary of every annotation but the exempt
//! subtypes, `/N` its only key, and a button widget's `/N` a subdictionary — `TechNote 0010`'s
//! A012 a push button's included), ISO 32000-2 §12.7.5.2.2 and §12.7.5.2.3 (a push button retains
//! no value; a check box's state names are its values), Table 229's bit 17 (`/Ff 65536`, the
//! push button), and §12.5.2's Table 166 with §12.5.5's Table 170 (`/AP` optional for a `Link`,
//! `/N` required inside an appearance dictionary).
use super::{
    Authorisations, Because, Conforming, Decision, Flavour, Level, Loss, Losses, Rewrite, Target,
    Verdict, conversion, convert, decision, holds, to_part_four, to_part_two,
};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};
use std::fmt::Write as _;

/// The first annotation of the given subtype the written file holds.
fn annotation(written: &Document, subtype: &[u8]) -> Dictionary {
    (1..64)
        .filter_map(|number| written.get(ObjectId::new(number, 0)).as_dict().cloned())
        .find(|dict| {
            written
                .get_key(dict, "Subtype")
                .as_name()
                .is_some_and(|name| name.as_bytes() == subtype)
        })
        .expect("the annotation is written")
}

/// A page holding one push button field's widget that states no appearance dictionary.
fn a_push_button(part_two: bool) -> Vec<u8> {
    let base = if part_two {
        Conforming::part_two()
    } else {
        Conforming::default()
    };
    Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        catalog: "/AcroForm << /Fields [6 0 R] >>".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (Go) /Rect [10 10 90 40] \
             /F 4 /MK << /IF << >> >> >>"
                .to_owned(),
        ],
        ..base
    }
    .build()
}

#[test]
fn a_push_button_with_no_appearance_is_given_one_under_the_state_its_new_as_selects() {
    // §12.7.5.2.2: a push button "retains no permanent value", so the one state a subdictionary
    // holds names nothing the field says, and ISO 19005's section 6.3.3 asks a subdictionary of
    // every button widget. The stream is the construction `doc/questions/A21` allows, reported.
    for (part_two, requirement, target) in [
        (
            false,
            "annotations/appearance-dictionary-present-from-base-standard",
            Target::Four(Flavour::Plain),
        ),
        (
            true,
            "annotations/appearance-dictionary-present",
            Target::Two(Level::B),
        ),
    ] {
        let source = a_push_button(part_two);
        let (report, output) = if part_two {
            to_part_two(&source)
        } else {
            to_part_four(&source)
        };
        assert!(
            matches!(
                decision(&report, requirement),
                Decision::Stated {
                    rewrite: Rewrite::AppearanceDictionary,
                    ..
                }
            ),
            "{requirement}: {:?}",
            decision(&report, requirement)
        );
        assert_eq!(
            conversion(&report).appearances.len(),
            1,
            "and it is reported"
        );
        assert!(
            conversion(&report).settled.is_empty(),
            "the first output stands, so no second pass restated it: {:?}",
            conversion(&report).settled
        );
        let output = output.expect("nothing is lost, so nothing is authorised");
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let written = Document::open(output).expect("the output opens");
        let widget = annotation(&written, b"Widget");
        let state = written.get_key(&widget, "AS");
        let state = state.as_name().expect("an AS is written");
        let appearance = written.get_key(&widget, "AP");
        let appearance = appearance.as_dict().expect("an AP");
        assert_eq!(appearance.len(), 1, "N is its only key");
        let normal = written.get_key(appearance, "N");
        let normal = normal.as_dict().expect("N is a subdictionary");
        assert_eq!(normal.len(), 1, "holding the one stream alone");
        let selected = normal.get_by_name(state).expect("AS selects its one entry");
        assert!(
            matches!(written.resolve(selected), Object::Stream(_)),
            "and the entry is the constructed form"
        );
    }
}

#[test]
fn a_check_box_with_no_appearance_keeps_its_refusal_because_a_state_would_be_its_value() {
    // §12.7.5.2.3: "The V entry … holds a name object representing the check box's appearance
    // state", so a state this conversion named would be a value of the field, and the file
    // states no appearance for it.
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        catalog: "/AcroForm << /Fields [6 0 R] >>".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Widget /FT /Btn /T (Box) /V /Yes /AS /Yes \
             /Rect [10 10 90 40] /F 4 >>"
                .to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    let Decision::Refused(Because::NotBuiltYet(why)) = decision(
        &report,
        "annotations/appearance-dictionary-present-from-base-standard",
    ) else {
        panic!("the check box keeps its refusal");
    };
    assert!(why.contains("check box"), "{why}");
    assert!(output.is_none(), "and no file is written");
}

/// A page of a file with its own intent, holding a check box that states no appearance and no
/// caption, whose `/MK` gives it a black border on white and whose `/AS` is as `state` writes it.
fn a_boxed_check_box(state: &str) -> Vec<u8> {
    let mut hex = String::new();
    for byte in super::SRGB {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        catalog: "/AcroForm << /Fields [6 0 R] >> /OutputIntents [8 0 R]".to_owned(),
        objects: vec![
            format!(
                "<< /Type /Annot /Subtype /Widget /FT /Btn /T (Box) /V /Yes {state} \
                 /Rect [10 10 30 30] /F 4 /MK << /BC [0] /BG [1] >> >>"
            ),
            format!(
                "<< /N 3 /Filter /ASCIIHexDecode /Length {} >> stream\n{hex}\nendstream",
                hex.len()
            ),
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (sRGB) \
             /DestOutputProfile 7 0 R >>"
                .to_owned(),
        ],
        ..Conforming::default()
    }
    .build()
}

/// The marks the window draws for the widget of a file that states no appearance for it.
fn drawn_by_the_window(bytes: &[u8]) -> Vec<u8> {
    let document = Document::open(bytes.to_vec()).expect("it opens");
    let widget = annotation(&document, b"Widget");
    let mut names = pdf_model::appearance::SubsetNames::default();
    let built = pdf_model::appearance::for_annotation_in(&document, &widget, &mut names)
        .expect("the window builds one");
    assert!(built.drawn, "the window draws the box");
    let Object::Stream(stream) = built.stream else {
        panic!("a form");
    };
    document
        .decoded_stream_data(&stream)
        .expect("its marks")
        .to_vec()
}

#[test]
fn a_check_box_keeps_the_box_the_window_draws_and_each_stating_profile_states_the_blank_state() {
    // Table 192's BC and BG give a widget its border and background whatever its state, so the
    // window draws the box of a check box that states no appearance and no caption, and the archive
    // draws it under each state it names. What no reader is given is the on state's mark, which is
    // the loss the two stating profiles put on the appended page. A widget stating no `/AS` is
    // written with `Off`: Table 166 requires the entry beside a subdictionary, and without it no
    // stream is selected and the box is not drawn.
    const ROW: &str = "annotations/appearance-dictionary-present-from-base-standard";
    let target = Target::Four(Flavour::Plain);
    for (state, states, selected) in [("/AS /Yes", 2, &b"Yes"[..]), ("", 1, &b"Off"[..])] {
        let source = a_boxed_check_box(state);
        let window = drawn_by_the_window(&source);
        for (name, states_it) in [
            ("at-least-a-scan", false),
            ("as-shown", false),
            ("state-every-loss", true),
            ("no-data-loss", true),
        ] {
            let at = format!("{name} {state}");
            let text = pdf_archive_convert::profiles::named(name)
                .expect("a shipped profile")
                .text;
            let plan = super::kept_codestream::planned(text, target);
            let (report, output) = super::convert_with_plan(&source, &plan);
            let said = conversion(&report).render();
            let output = output.unwrap_or_else(|| panic!("{at}: {said}"));
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms, "{at}");
            assert!(
                matches!(
                    decision(&report, ROW),
                    Decision::Authorised { losses, .. }
                        if losses == Losses::one(Loss::FieldAppearances)
                ),
                "{at}: {said}"
            );
            let stated = conversion(&report)
                .statement
                .as_ref()
                .is_some_and(|statement| statement.sites.contains(&ROW));
            assert_eq!(stated, states_it, "{at}: {said}");
            let written = Document::open(output).expect("the output opens");
            let widget = annotation(&written, b"Widget");
            let entry = written.get_key(&widget, "AS");
            let entry = entry.as_name().expect("an AS");
            assert_eq!(entry.as_bytes(), selected, "{at}");
            let appearance = written.get_key(&widget, "AP");
            let normal = written.get_key(appearance.as_dict().expect("an AP"), "N");
            let normal = normal.as_dict().expect("a subdictionary of states");
            assert_eq!(normal.len(), states, "{at}");
            assert!(normal.get_by_name(entry).is_some(), "{at}: AS selects one");
            for (_, state) in normal.iter() {
                let state = written.resolve(state);
                let stream = state.as_stream().expect("each state is a stream");
                assert_eq!(
                    written
                        .decoded_stream_data(stream)
                        .expect("its bytes")
                        .to_vec(),
                    window,
                    "{at}: each state draws the box the window draws"
                );
            }
        }
    }
}

#[test]
fn an_appearance_dictionary_stating_no_entry_is_taken_away_from_a_link() {
    // Table 170 requires `/N` inside an appearance dictionary, so one stating no entry describes
    // no appearance — what a `Link` with no `/AP` describes, which Table 166 and both parts'
    // section 6.3.3 admit. Taking the key away restates the file (`doc/adr/2752`). `/N 0 0 R`
    // states no entry either: §7.3.10 reads a reference to an undefined object as null, and
    // §7.3.7 treats "[a] dictionary entry whose value is null" "the same as if the entry does
    // not exist".
    for (part_two, target, stated) in [
        (false, Target::Four(Flavour::Plain), "<< >>"),
        (true, Target::Two(Level::B), "<< >>"),
        (false, Target::Four(Flavour::Plain), "<< /N 0 0 R >>"),
        (true, Target::Two(Level::B), "<< /N 0 0 R >>"),
    ] {
        let base = if part_two {
            Conforming::part_two()
        } else {
            Conforming::default()
        };
        let source = Conforming {
            page: "/Annots [6 0 R]".to_owned(),
            objects: vec![format!(
                "<< /Type /Annot /Subtype /Link /Rect [10 10 90 40] /F 4 /Border [0 0 0] \
                     /AP {stated} >>"
            )],
            ..base
        }
        .build();
        let (report, output) = if part_two {
            to_part_two(&source)
        } else {
            to_part_four(&source)
        };
        assert!(
            matches!(
                decision(&report, "annotations/normal-appearance-shape"),
                Decision::Stated {
                    rewrite: Rewrite::NormalAppearanceFromState,
                    ..
                }
            ),
            "{:?}",
            decision(&report, "annotations/normal-appearance-shape")
        );
        let output = output.expect("nothing is lost, so nothing is authorised");
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let written = Document::open(output).expect("the output opens");
        let link = annotation(&written, b"Link");
        assert!(
            written.get_key(&link, "AP").is_null(),
            "the empty AP is gone"
        );
    }
}

#[test]
fn a_square_whose_appearance_dictionary_states_no_entry_is_given_the_one_its_clause_states() {
    // The same empty dictionary on a subtype section 6.3.3 does not exempt: it describes no
    // appearance, so the annotation is one stating none, and §12.5.6.8 says what a square's
    // marks are. The two rows act on one annotation and the output holds `/N` alone.
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Square /Rect [10 10 90 90] /F 4 /IC [0 0 1] /AP << >> >>"
                .to_owned(),
        ],
        contents: Some((String::new(), b"1 0 0 rg 0 0 10 10 re f".to_vec())),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert!(matches!(
        decision(&report, "annotations/normal-appearance-shape"),
        Decision::Stated {
            rewrite: Rewrite::NormalAppearanceFromState,
            ..
        }
    ));
    let output = output.expect("nothing is lost, so nothing is authorised");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let written = Document::open(output).expect("the output opens");
    let square = annotation(&written, b"Square");
    let appearance = written.get_key(&square, "AP");
    let normal = written.get_key(appearance.as_dict().expect("an AP is written"), "N");
    assert!(
        matches!(normal, Object::Stream(_)),
        "whose N is the constructed form"
    );
}

#[test]
fn an_appearance_dictionary_of_null_entries_is_read_as_stating_no_appearance() {
    // §7.3.7: "A dictionary entry whose value is null … shall be treated the same as if the entry
    // does not exist", and §7.3.10 reads `0 0 R` as null. So a stamp whose `/AP` holds only
    // `/N 0 0 R` states no appearance dictionary for section 6.3.3's first sentence, as an empty
    // one does, and the requirement names it.
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Stamp /Rect [10 10 90 90] /F 4 /AP << /N 0 0 R >> >>"
                .to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let held = holds(&source, Target::Four(Flavour::Plain));
    assert!(
        held.failures().any(|judgement| judgement.id
            == "annotations/appearance-dictionary-present-from-base-standard"),
        "{}",
        held.render()
    );
}

/// A check box whose `/N` subdictionary names its two states, each the *name* `null` rather than a
/// stream, and states no `/AS` — `issue15557`'s widget, caption and all.
fn a_check_box_whose_states_name_no_stream(part_two: bool) -> Vec<u8> {
    let base = if part_two {
        Conforming::part_two()
    } else {
        Conforming::default()
    };
    Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        catalog: "/AcroForm << /Fields [6 0 R] >>".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Widget /FT /Btn /T (Check) /Rect [10 10 30 30] /F 4 \
             /MK << /CA (8) >> /AP << /N << /Yes /null /Off /null >> >> >>"
                .to_owned(),
        ],
        ..base
    }
    .build()
}

#[test]
fn a_buttons_states_naming_no_stream_are_each_written_drawing_nothing_as_field_appearances() {
    // §12.5.5: "the subdictionary shall define multiple appearance streams corresponding to
    // different appearance states", and this one defines none, so a reader draws nothing whichever
    // state Table 166's `/AS` selects, and nothing where, as here, it selects none. ISO 19005's
    // section 6.3.3 asks a subdictionary of a button widget's `/N`; each state the file names is
    // written as a stream drawing nothing, no state is chosen, and what another reader might have
    // built from the caption is `field-appearances` (ADR 3461).
    for (part_two, target) in [
        (true, Target::Two(Level::B)),
        (false, Target::Four(Flavour::Plain)),
    ] {
        let source = a_check_box_whose_states_name_no_stream(part_two);
        let (report, output) = if part_two {
            to_part_two(&source)
        } else {
            to_part_four(&source)
        };
        assert!(
            matches!(
                decision(&report, "annotations/normal-appearance-shape"),
                Decision::Unauthorised {
                    losses,
                    rewrite: Rewrite::NormalAppearanceFromState,
                } if losses == Losses::one(Loss::FieldAppearances)
            ),
            "{target:?} unauthorised: {:?}",
            decision(&report, "annotations/normal-appearance-shape")
        );
        assert!(output.is_none(), "nothing is written without the loss");
        let mut authorised = Authorisations::default();
        authorised.authorise(Loss::FieldAppearances);
        let (report, output) = convert(&source, target, authorised);
        assert!(
            matches!(
                decision(&report, "annotations/normal-appearance-shape"),
                Decision::Authorised {
                    rewrite: Rewrite::NormalAppearanceFromState,
                    ..
                }
            ),
            "{target:?} authorised: {:?}",
            decision(&report, "annotations/normal-appearance-shape")
        );
        let output = output.expect("the loss is authorised, so the file is written");
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let written = Document::open(output).expect("the output opens");
        let widget = annotation(&written, b"Widget");
        assert!(
            written.get_key(&widget, "AS").is_null(),
            "no state is chosen for a widget that states none"
        );
        let appearance = written.get_key(&widget, "AP");
        let appearance = appearance.as_dict().expect("an AP");
        assert_eq!(appearance.len(), 1, "N is its only key");
        let normal = written.get_key(appearance, "N");
        let normal = normal.as_dict().expect("N is a subdictionary");
        let mut states: Vec<Vec<u8>> = normal
            .iter()
            .map(|(name, _)| name.as_bytes().to_vec())
            .collect();
        states.sort();
        assert_eq!(
            states,
            vec![b"Off".to_vec(), b"Yes".to_vec()],
            "the file's own state names"
        );
        for (_, value) in normal.iter() {
            let Object::Stream(form) = written.resolve(value) else {
                panic!("each state is a stream");
            };
            assert!(
                written
                    .decoded_stream_data(&form)
                    .expect("the form decodes")
                    .is_empty(),
                "and the stream draws nothing"
            );
        }
    }
}
