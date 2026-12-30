//! The reader's words, a host's settings by number, the preferences dialogue, a file-select
//! control's commit and the desktop portal each answer with a typed error, and each error prints
//! the sentence the read returned when its error was a `String` (review 2315's E13, ADR 6541).
//!
//! The expected sentences are the format strings the reads held before they had a type, so a
//! sentence reworded or a refusal moved to another variant fails here by name.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::ffi::OsStr;
use std::path::PathBuf;

use pdf_model::view::NotALanguageTag;
use viewer_host::policy::{
    Level, Opener as _, Policy, Portal, PortalError, RECIPIENT_KEY, ReaderWord, Words,
};
use viewer_host::{
    ControlKind, Preferences, READER_NAME, REFERENCE_FILES, ReadRefusal, ReaderWords, SEPARATIONS,
    Setting, SettingError, Settings, TRUST_ANCHORS, TypedPaths, WordError,
};

/// A path this test's process never creates.
fn nowhere() -> PathBuf {
    std::env::temp_dir().join(format!("word-errors-nowhere-{}", std::process::id()))
}

/// Every word in `line` through [`Words::take`], answering the first refusal.
fn refusal(line: &[&str]) -> WordError {
    let mut words = Words::default();
    let mut line = line.iter().map(|word| (*word).to_owned());
    let mut refused = None;
    while let Some(word) = line.next() {
        if let Err(refusal) = words.take(OsStr::new(&word), &mut line) {
            refused = Some(refusal);
            break;
        }
    }
    refused.expect("a word of the line is refused")
}

/// A host setting a two-way preference at a level between is refused by its own variant, from
/// `Settings` and from `Words` alike.
#[test]
fn a_preference_given_a_level_between_is_its_own_variant() {
    let refused = Settings::default()
        .set(Policy::Separations, Level::Ask)
        .expect_err("separations are on or off");
    assert_eq!(refused, SettingError::NoLevelBetween);
    assert_eq!(
        refused.to_string(),
        format!(
            "{SEPARATIONS}: the simulation of a printing press is a preference with two settings, \
             on and off, and has no level between them"
        )
    );
    assert_eq!(
        Words::default().set(Policy::Separations, Level::Warn),
        Err(SettingError::NoLevelBetween)
    );
}

/// A word whose value is missing, or names nothing of the kind it wants, is said by the word.
#[test]
fn a_reader_word_that_reads_nothing_names_its_word_and_what_it_wants() {
    let refused = refusal(&[TRUST_ANCHORS]);
    assert_eq!(
        refused,
        WordError::NoValue {
            word: TRUST_ANCHORS,
            wants: "a directory of PEM or DER certificates"
        }
    );
    assert_eq!(
        refused.to_string(),
        "--trust-anchors wants a directory of PEM or DER certificates"
    );
    assert_eq!(
        refusal(&[READER_NAME]).to_string(),
        "--reader-name wants a value"
    );

    let nowhere = nowhere();
    let mut words = Words::default();
    let refused = words
        .state(ReaderWord::ReferenceFiles, nowhere.as_os_str())
        .expect_err("nothing is there");
    assert_eq!(
        refused,
        WordError::NotADirectory {
            word: REFERENCE_FILES,
            path: nowhere.clone()
        }
    );
    assert_eq!(
        refused.to_string(),
        format!("--reference-files {}: not a directory", nowhere.display())
    );
    let refused = words
        .state(ReaderWord::RecipientKey, nowhere.as_os_str())
        .expect_err("nothing is there");
    assert_eq!(
        refused,
        WordError::NotAFile {
            word: RECIPIENT_KEY,
            path: nowhere.clone()
        }
    );
    assert_eq!(
        refused.to_string(),
        format!("--recipient-key {}: not a file", nowhere.display())
    );
    assert_eq!(words, Words::default(), "a refused word changes nothing");
}

/// `--archive`, `--proxy` and `--typing-language` refuse their values by variant.
#[test]
fn a_value_its_own_reader_refuses_is_that_readers_variant() {
    let profiles = pdf_archive_convert::profiles::names();
    let refused = refusal(&["--archive", "2b"]);
    assert_eq!(refused, WordError::NoArchivePair);
    assert_eq!(
        refused.to_string(),
        format!(
            "--archive wants <target>:<profile>, as in 2b:at-least-a-scan; the targets are 2b, 2u, \
             2a, 4, 4f and 4e, and the profiles are {profiles}"
        )
    );
    let refused = refusal(&["--archive", "1b:at-least-a-scan"]);
    assert_eq!(
        refused,
        WordError::NoSuchTarget {
            value: "1b:at-least-a-scan".to_owned()
        }
    );
    assert_eq!(
        refused.to_string(),
        "--archive \"1b:at-least-a-scan\": the targets are 2b, 2u, 2a, 4, 4f and 4e. Parts 1 and 3 \
         are not targets (doc/questions/A17)"
    );
    let refused = refusal(&["--archive", "2b:nope"]);
    assert_eq!(
        refused,
        WordError::NoSuchProfile {
            value: "2b:nope".to_owned()
        }
    );
    assert_eq!(
        refused.to_string(),
        format!("--archive \"2b:nope\": the profiles this program ships are {profiles}")
    );

    let refused = refusal(&["--proxy", "ftp://host:21"]);
    assert_eq!(
        refused,
        WordError::NotAnHttpProxy {
            value: "ftp://host:21".to_owned()
        }
    );
    assert_eq!(
        refused.to_string(),
        "--proxy ftp://host:21: not an http or https proxy; it wants http://host:port or \
         https://host:port"
    );

    let refused = refusal(&["--typing-language", "no tag"]);
    assert_eq!(
        refused,
        WordError::NotALanguageTag {
            source: NotALanguageTag("no tag".to_owned())
        }
    );
    assert_eq!(
        refused.to_string(),
        "--typing-language \"no tag\": \"no tag\" is not a language tag, which reads like \
         de-AT (ISO 32000-2 §14.9.2.2 makes a language identifier a BCP 47 tag)"
    );
}

/// A settings word, or a reader word whose value a setting's parser reads, carries that
/// parser's `SettingError` whole.
#[test]
fn a_settings_refusal_reaches_the_command_line_whole() {
    assert_eq!(
        refusal(&["--links=sometimes"]),
        WordError::Setting(SettingError::NoSuchWord {
            setting: Setting::Links,
            word: "sometimes".to_owned()
        })
    );
    assert_eq!(
        refusal(&["--scripts", "maybe"]),
        WordError::Setting(SettingError::NoSuchWord {
            setting: Setting::Scripts,
            word: "maybe".to_owned()
        })
    );
    let refused = refusal(&["--document-memo", "lots"]);
    assert_eq!(
        refused,
        WordError::Setting(SettingError::NotABudget {
            value: "lots".to_owned()
        })
    );
    assert_eq!(
        refused.to_string(),
        "--document-memo lots: not a budget. A whole number of mebibytes, 0 for none (64 where \
         the word is not typed)"
    );
}

/// The preferences dialogue refuses its budget and its language by variant, and changes nothing.
#[test]
fn the_preferences_dialogue_refuses_by_variant() {
    let mut preferences = Preferences::stated(&ReaderWords::default());
    assert_eq!(
        preferences.set("Ada", "lots").map(|_| ()),
        Err(SettingError::NotABudget {
            value: "lots".to_owned()
        })
    );
    assert_eq!(
        preferences
            .set_with_typing("Ada", "64", "no tag")
            .map(|_| ()),
        Err(WordError::NotALanguageTag {
            source: NotALanguageTag("no tag".to_owned())
        })
    );
    assert_eq!(
        preferences.set_with_typing("Ada", "lots", "").map(|_| ()),
        Err(WordError::Setting(SettingError::NotABudget {
            value: "lots".to_owned()
        }))
    );
}

/// A file-select control's commit that read nothing carries the read's refusal, not its sentence.
#[test]
fn a_commit_that_read_nothing_carries_the_reads_refusal() {
    let control = ControlKind::Entry {
        multiline: false,
        password: false,
        max_len: None,
        file_select: true,
    };
    let gone = nowhere();
    let mut paths = TypedPaths::default();
    let _ = paths.typed(
        Some(&control),
        "upload",
        viewer_core::Entered::Text(gone.to_string_lossy().into_owned()),
    );
    let commit = paths.commit(Some(&control), "upload", viewer_core::Committing::Enter);
    let refusal = commit.refusal.expect("nothing is there to read");
    assert!(
        matches!(&refusal, ReadRefusal::Unreadable { path, .. } if *path == gone),
        "{refusal:?}"
    );
    assert!(
        refusal
            .to_string()
            .starts_with(&format!("cannot read {}: ", gone.display())),
        "{refusal}"
    );
}

/// The desktop portal that could not be called says so by variant, in the sentence it said.
#[test]
fn a_portal_that_could_not_be_called_is_its_variant() {
    let portal = Portal {
        program: nowhere(),
        told: None,
    };
    let refused = portal
        .open_uri("https://example.org/clip.mp4")
        .expect_err("no program is there to call");
    if cfg!(windows) {
        assert!(matches!(refused, PortalError::NoPortal), "{refused:?}");
        assert_eq!(
            refused.to_string(),
            "this window has no opener on Windows, so nothing was handed to a player"
        );
    } else {
        assert!(
            matches!(&refused, PortalError::NotCalled { source }
                if source.kind() == std::io::ErrorKind::NotFound),
            "{refused:?}"
        );
        assert!(
            refused
                .to_string()
                .starts_with("the desktop portal could not be called: "),
            "{refused}"
        );
    }
}
