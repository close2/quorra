//! Each refusal sentence that names a route names one this converter builds.
//!
//! A refusal is the last thing a person reads before deciding what to do with a document, so one
//! that says no answer exists, or that it is still owed, while a configuration or an `--authorise`
//! word already carries it out sends them away from an answer they had. The sentences are read
//! through the public census, which reads the same table `decide` does.

use std::path::Path;

use pdf_archive_convert::Standing;

use super::*;

/// The sentence the table refuses `id` with at `target`.
fn refusal_sentence(target: Target, id: &str) -> &'static str {
    let (_, standing) = pdf_archive_convert::census(target)
        .find(|(requirement, _)| requirement.id == id)
        .unwrap_or_else(|| panic!("{target:?} binds {id}"));
    let Standing::Refused(because) = standing else {
        panic!("{id} is refused by name at {target:?}, not {standing:?}");
    };
    because.sentence()
}

/// The shipped profiles under `doc/profiles/` that answer `site` with `remedy = "preserve"`, read
/// from the files rather than listed, so that a profile added later is held to the sentence too.
fn profiles_preserving(site: &str) -> Vec<String> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/profiles");
    let header = format!("[site.\"{site}\"]");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&directory).expect("the shipped profiles") {
        let path = entry.expect("a directory entry").path();
        if path.extension().is_none_or(|extension| extension != "toml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a profile reads");
        let Some((_, after)) = text.split_once(&header) else {
            continue;
        };
        let preserves = after
            .lines()
            .skip(1)
            .take_while(|line| !line.starts_with('['))
            .any(|line| line.trim_start().starts_with("remedy = \"preserve\""));
        if preserves {
            let stem = path.file_stem().expect("a file name").to_string_lossy();
            found.push(stem.into_owned());
        }
    }
    found
}

#[test]
fn no_requirement_is_both_answered_and_refused_by_name() {
    // `decide` reads `REMEDIES` before `REFUSED_BY_NAME`, so a refusal row for a requirement a
    // remedy answers is a sentence no conversion can print, and one that said its rewrite was not
    // built stood beside the rewrite.
    let answered = pdf_archive_convert::answered();
    let unreachable: Vec<&str> = pdf_archive_convert::refused_by_name()
        .into_iter()
        .filter(|id| answered.contains(id))
        .collect();
    assert!(unreachable.is_empty(), "never printed: {unreachable:?}");
}

#[test]
fn each_refusal_names_the_answer_this_converter_builds() {
    let two_b = Target::Two(Level::B);
    let cases: [(Target, &str, &str, Option<&str>); 4] = [
        (
            two_b,
            "graphics/rendering-intent-operator-names-one-of-four",
            "rendering-intent",
            Some("nobody has built"),
        ),
        (
            two_b,
            "graphics/no-reference-xobjects",
            "remedy = \"preserve\"",
            Some("neither half is built"),
        ),
        (
            Target::Four(Flavour::E),
            "annotations/three-dimensional-stream-format",
            "--authorise forbidden-annotation",
            Some("does not yet offer"),
        ),
        (
            two_b,
            "fonts/cmap-embedded-or-predefined",
            "source = \"shipped-cmaps\"",
            None,
        ),
    ];
    for (target, id, names, retired) in cases {
        let sentence = refusal_sentence(target, id);
        assert!(sentence.contains(names), "{id} names `{names}`: {sentence}");
        if let Some(retired) = retired {
            assert!(!sentence.contains(retired), "{id}: {sentence}");
        }
    }
}

#[test]
fn a_refusal_that_lists_the_profiles_answering_it_lists_every_one() {
    for site in [
        "graphics/no-reference-xobjects",
        "graphics/jpeg2000-uses-the-baseline-feature-set",
    ] {
        let sentence = refusal_sentence(Target::Two(Level::B), site);
        let profiles = profiles_preserving(site);
        assert!(!profiles.is_empty(), "some shipped profile answers {site}");
        for profile in profiles {
            assert!(
                sentence.contains(&profile),
                "{site} names {profile}: {sentence}"
            );
        }
    }
}

#[test]
fn an_undefined_operator_refused_with_nothing_granted_names_content_as_drawn() {
    // ISO 19005-4 section 6.2.2. Whether an operator is a run this reader draws as a number is
    // surveyed only for a conversion that may write it, so the refusal names the write by its
    // condition rather than calling the fence closed.
    let source = Conforming {
        contents: Some((
            String::new(),
            b"0 0 1 rg nonsense 10 10 50 50 re f".to_vec(),
        )),
        ..Conforming::default()
    }
    .build();
    let (report, output) = convert(
        &source,
        Target::Four(Flavour::Plain),
        Authorisations::default(),
    );
    assert!(output.is_none(), "nothing is written");
    let Decision::Refused(Because::TheFence(sentence)) =
        decision(&report, "graphics/only-operators-the-base-standard-defines")
    else {
        panic!("the operator row is the fence's");
    };
    assert!(
        sentence.contains("--authorise content-as-drawn"),
        "{sentence}"
    );
    assert!(sentence.contains("doc/adr/2638"), "{sentence}");
    assert!(!sentence.contains("two exceptions"), "{sentence}");
}
