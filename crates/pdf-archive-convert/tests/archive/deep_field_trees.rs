//! A form's field tree is read whatever its depth, and a climb that is not made whole is said.
//!
//! ISO 32000-2 §12.7.4.1 bounds neither the hierarchy nor what a field inherits through it, and
//! ISO 19005-2 and ISO 19005-4 section 6.4.1 bind every field of the file (ADR 9558).

use super::*;

const TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];

/// A form whose one root is the first of `links` fields, each the only kid of the one before; the
/// root states `root` and the last field `leaf`, and object 6 is `shared`.
fn a_chain_of_fields(
    links: usize,
    root: &str,
    leaf: &str,
    shared: &str,
    target: Target,
) -> Vec<u8> {
    const FIRST: usize = 7;
    let numbered = |link: usize| FIRST.saturating_add(link);
    let mut objects = vec![shared.to_owned()];
    for link in 0..links {
        let mut field = format!("<< /T (f{link})");
        if link == 0 {
            let _ = write!(field, " {root}");
        } else {
            let _ = write!(field, " /Parent {} 0 R", numbered(link.saturating_sub(1)));
        }
        if link.saturating_add(1) == links {
            let _ = write!(field, " {leaf}");
        } else {
            let _ = write!(field, " /Kids [{} 0 R]", numbered(link.saturating_add(1)));
        }
        field.push_str(" >>");
        objects.push(field);
    }
    Conforming {
        catalog: format!("/AcroForm << /Fields [{FIRST} 0 R] >>"),
        objects,
        ..match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        }
    }
    .build()
}

const SIGNATURE: &str = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                         /ByteRange [0 100 200 100] /Contents <0102> >>";

#[test]
fn a_signature_far_down_the_field_tree_is_reported_and_leaves_the_output() {
    // Part 2's own requirements rewrite this source; at part 4 it conforms and is not written anew.
    let target = Target::Two(Level::B);
    let source = a_chain_of_fields(40, "", "/FT /Sig /V 6 0 R", SIGNATURE, target);
    let granted = Authorisations {
        signature_assertion: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, granted);
    let signed = conversion(&report)
        .signatures
        .as_ref()
        .unwrap_or_else(|| panic!("{target}: it is reported"));
    assert_eq!(signed.each.len(), 1, "{target}");
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let text = String::from_utf8_lossy(&output);
    assert!(!text.contains("/ByteRange"), "{target}: its value is gone");
}

#[test]
fn a_forbidden_action_far_down_the_field_tree_fails_its_row() {
    let row = "actions/no-javascript-action";
    let target = Target::Two(Level::B);
    let source = a_chain_of_fields(
        40,
        "/FT /Tx",
        "/AA << /K 6 0 R >>",
        "<< /Type /Action /S /JavaScript /JS (1) >>",
        target,
    );
    let held = holds(&source, target);
    assert!(
        held.failures().any(|judgement| judgement.id == row),
        "{}",
        held.render()
    );
}

#[test]
fn a_field_type_past_the_climb_refuses_by_name_and_the_validator_records_the_cut() {
    for target in TARGETS {
        let source = a_chain_of_fields(300, "/FT /Sig", "/V 6 0 R", SIGNATURE, target);
        assert!(
            holds(&source, target)
                .cuts
                .iter()
                .any(|cut| cut.bound.name == "archive/field-parent-chain"),
            "{target}: the report says the chain was not climbed whole"
        );
        let granted = Authorisations {
            signature_assertion: true,
            ..Authorisations::default()
        };
        let (report, output) = convert(&source, target, granted);
        assert!(output.is_none(), "{target}: nothing is written");
        assert!(
            conversion(&report).render().contains("256 links"),
            "{target}: {}",
            conversion(&report).render()
        );
    }
}

/// §7.3.10 lets any object be labelled as an indirect one, so `/Fields` may name an array and a
/// field written directly in it may name that array as its own `/Kids` (ADR 9598).
#[test]
fn an_array_of_fields_its_own_direct_fields_name_ends_the_conversion() {
    for array in [
        "[<< /T (a) /Kids 6 0 R >>]",
        "[<< /T (a) /Kids 6 0 R >> << /T (b) /Kids 6 0 R >>]",
    ] {
        for target in TARGETS {
            let source = Conforming {
                catalog: "/AcroForm << /Fields 6 0 R >>".to_owned(),
                objects: vec![array.to_owned()],
                ..match target {
                    Target::Two(_) => Conforming::part_two(),
                    Target::Four(_) => Conforming::default(),
                }
            }
            .build();
            let (report, output) = convert(&source, target, Authorisations::default());
            assert!(
                conversion(&report).signatures.is_none(),
                "{target}: no field here is signed"
            );
            assert!(output.is_some(), "{}", conversion(&report).render());
        }
    }
}

/// ADR 4393: a reading that stops at a bound of the reader's own is not whole, and a verdict over
/// it says so. The conversion's report says it of the file read and of the file written, in the
/// words `check` uses, whether the source was converted or copied as it stood.
#[test]
fn a_reading_that_stopped_at_a_bound_is_named_in_the_conversions_report() {
    for target in TARGETS {
        // Fields stating no type and no value: nothing here is a signature, so nothing refuses.
        let source = a_chain_of_fields(300, "/FT /Tx", "", "null", target);
        let cut = holds(&source, target)
            .cuts
            .iter()
            .map(pdf_archive::report::cut_says)
            .next()
            .unwrap_or_else(|| panic!("{target}: the check names the bound"));
        let (report, output) = convert(&source, target, Authorisations::default());
        let output = written(&report, output);
        let conversion = conversion(&report);
        assert!(!conversion.cuts.is_empty(), "{target}: of the source");
        assert_eq!(
            conversion.achieved.as_ref().expect("a verdict").cuts,
            holds(&output, target).cuts,
            "{target}: of the output"
        );
        let text = conversion.render();
        for whose in [
            "the source was not fully read",
            "the output was not fully read",
        ] {
            assert!(text.contains(whose), "{target}: {text}");
        }
        assert!(text.contains(&cut), "{target}: {cut} in {text}");
        let json = conversion.to_json().render();
        assert!(
            json.matches("\"archive/field-parent-chain\"").count() >= 2,
            "{target}: {json}"
        );
    }
}
