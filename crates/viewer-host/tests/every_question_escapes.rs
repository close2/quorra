//! Every question a window puts shows the strings a document chose through one escape
//! ([`viewer_host::shown_in_a_question`]): no bidirectional control reorders the sentence that is
//! asked and no line break writes a second one (ADRs 8271, 9791).

use std::path::Path;

use pdf_model::submission::{Format, Method, Submission};
use viewer_host::Question;

/// A string with a RIGHT-TO-LEFT OVERRIDE and a LINE FEED, as a document may hold one.
const HOSTILE: &str = "one\u{202e}two\nthree";

/// How [`HOSTILE`] is shown.
const SHOWN: &str = "\u{2068}one\\u{202e}two\\nthree\u{2069}";

/// The questions about an address, which say on a line of their own where it goes.
const OF_AN_ADDRESS: [&str; 7] = [
    "asked_to_submit",
    "asked_to_fetch",
    "asked_to_fetch_policy",
    "asked_to_fetch_trusted_lists",
    "asked_to_fetch_revocation",
    "asked_to_open",
    "asked_to_play",
];

/// What a host of the C interface calls its own opener.
const OPENER: &str = "the opener this window's program has";

/// Every question whose words a document's own strings go into, by the function that words it.
fn questions() -> Vec<(&'static str, Question)> {
    let hostile = || HOSTILE.to_owned();
    let submission = Submission {
        url: hostile(),
        method: Method::Post,
        format: Format::Fdf,
        media_type: hostile(),
        body: Vec::new(),
        fields: 1,
        owed: Vec::new(),
    };
    let policy = viewer_host::PublishedPolicy {
        identifier: hostile(),
        url: hostile(),
        commitment: pdf_signature::policy::Commitment::NotKnown,
        specification: None,
    };
    let revocation = viewer_host::revocation_fetch::RevocationLocations {
        urls: vec![hostile()],
        beyond: 0,
        from_unverified_lists: 0,
    };
    let handed = [
        viewer_host::Handed::Url(hostile()),
        viewer_host::Handed::File {
            name: hostile(),
            path: HOSTILE.into(),
        },
        viewer_host::Handed::Written {
            file_name: "clip.wav".to_owned(),
            name: hostile(),
            bytes: Vec::new(),
        },
    ];
    let mut questions = vec![
        ("asked_to_submit", viewer_host::asked_to_submit(&submission)),
        ("asked_to_fetch", viewer_host::asked_to_fetch(HOSTILE)),
        (
            "asked_to_fetch_policy",
            viewer_host::policy::asked_to_fetch_policy(&policy),
        ),
        (
            "asked_to_run_scripts",
            viewer_host::asked_to_run_scripts(HOSTILE, HOSTILE),
        ),
        (
            "asked_to_open_embedded",
            viewer_host::asked_to_open_embedded(HOSTILE),
        ),
        (
            "asked_to_import",
            viewer_host::policy::asked_to_import(HOSTILE),
        ),
        (
            "asked_to_fetch_trusted_lists",
            viewer_host::trusted_list_fetch::asked_to_fetch_trusted_lists(
                Path::new("lists"),
                &[hostile()],
            ),
        ),
        (
            "asked_to_fetch_revocation",
            viewer_host::revocation_fetch::asked_to_fetch_revocation(&revocation),
        ),
        ("asked_to_open", viewer_host::asked_to_open(HOSTILE, OPENER)),
        (
            "asked_to_open_remote",
            viewer_host::asked_to_open_remote(
                viewer_core::Purpose::RemoteDocument,
                HOSTILE,
                Path::new(HOSTILE),
                false,
            ),
        ),
        (
            "asked_to_hand_over",
            viewer_host::policy::asked_to_hand_over(HOSTILE, Path::new(HOSTILE), OPENER),
        ),
    ];
    questions.extend(handed.iter().map(|handed| {
        (
            "asked_to_play",
            viewer_host::policy::asked_to_play(HOSTILE, Some(HOSTILE), handed, OPENER),
        )
    }));
    questions
}

/// A question about handing something to another program names the program it would be handed
/// to: the one the caller has, and not another system's (ADR 9792).
#[test]
fn a_question_names_the_opener_the_window_has() {
    let mut named = 0;
    for (name, question) in questions() {
        if ["asked_to_open", "asked_to_hand_over", "asked_to_play"].contains(&name) {
            named += 1;
            assert!(question.reasons.contains(OPENER), "{name}: {question:?}");
            assert!(!question.reasons.contains("xdg-open"), "{name}");
            assert!(!question.reasons.contains("desktop portal"), "{name}");
        }
    }
    assert_eq!(named, 5, "every such question was asked");
}

/// No question shows a raw control, and each shows the document's string escaped and isolated. The line
/// breaks are the question's own, between the line that names the host and the rest: as many as it has
/// with a string that holds none.
#[test]
fn no_question_shows_a_documents_controls() {
    let wrong: Vec<String> = questions()
        .into_iter()
        .filter(|(name, question)| {
            let its_own = usize::from(OF_AN_ADDRESS.contains(name));
            question.reasons.contains('\u{202e}')
                || question.reasons.matches('\n').count() > its_own
                || question.choice.contains(['\u{202e}', '\n'])
                || !question.reasons.contains(SHOWN)
        })
        .map(|(name, question)| format!("{name}: {:?}", question.reasons))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A question's words are one sentence after another, with no run of blanks a source line's
/// indentation left behind.
#[test]
fn no_question_holds_a_run_of_blanks() {
    for (name, question) in questions() {
        assert!(!question.reasons.contains("  "), "{name}: {question:?}");
        assert!(!question.choice.contains("  "), "{name}: {question:?}");
    }
}

/// The kinds of file Windows runs when one is opened, none of them a document: a shortcut starts
/// what it names, a script host or an installer runs the file, and the registry takes it in.
#[test]
fn what_windows_runs_is_no_document() {
    for ending in [
        "chm", "cpl", "hta", "jnlp", "js", "jse", "lnk", "msc", "msp", "pif", "reg", "url", "vbe",
        "wsh",
    ] {
        assert!(
            viewer_host::policy::RUN_BY_HANDLERS.contains(&ending),
            "{ending}"
        );
    }
}

/// Review 3208's B10: a sentence a window says about what a document named is printed and shown as
/// a question is, so the name in it is escaped too, and it is bounded however long the name is.
#[test]
fn no_sentence_shows_a_documents_controls_or_grows_with_its_name() {
    use viewer_host::policy;

    let long = format!("{HOSTILE}{}", "x".repeat(1 << 20));
    let submission = Submission {
        url: long.clone(),
        method: Method::Post,
        format: Format::Fdf,
        media_type: long.clone(),
        body: Vec::new(),
        fields: 1,
        owed: Vec::new(),
    };
    let published = viewer_host::PublishedPolicy {
        identifier: long.clone(),
        url: long.clone(),
        commitment: pdf_signature::policy::Commitment::NotKnown,
        specification: None,
    };
    let clip = viewer_host::Handed::Url(long.clone());
    let sentences = [
        (
            "submission_note",
            policy::submission_note(&submission, Some("why")),
        ),
        ("fetch_note", policy::fetch_note(&long, None)),
        ("policy_fetch_note", policy::policy_fetch_note(&published)),
        ("uri_note", policy::uri_note(&long, None)),
        ("embedded_note", policy::embedded_note(&long, Some("why"))),
        (
            "opening_embedded",
            policy::opening_embedded(&long, Some(&long)),
        ),
        ("media_declined", policy::media_declined("a.pdf", &clip)),
        ("not_opened", policy::not_opened("a player", &long, &long)),
        (
            "dropped",
            viewer_host::dropped(&long).expect_err("no address and no absolute path"),
        ),
    ];
    for (which, sentence) in sentences {
        assert!(
            !sentence.contains(['\u{202e}', '\n']),
            "{which} shows a control"
        );
        assert!(
            sentence.len() < 3 * viewer_host::untrusted::SENTENCE_BYTES,
            "{which} is {} bytes",
            sentence.len()
        );
    }
}
