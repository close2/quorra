//! The tests of `profiles.rs` that start the program, which live with the program because
//! `CARGO_BIN_EXE_` names only a package's own binaries (ADR 5725's fourth step).

#![expect(
    clippy::panic,
    reason = "test code: a shipped profile that does not load must fail loudly and name itself; \
              clippy.toml allows expect and panic inside #[test] fns, so only the panic in the \
              helpers needs the expectation"
)]

use std::path::Path;

use pdf_archive::{Level, Target};
use pdf_archive_convert::{Configuration, ReadFrom};

#[path = "../../pdf-archive-convert/tests/profiles/shared.rs"]
mod shared;
use shared::{FAILS_AT_TWO_U, PROFILES, TARGETS, profile};

/// The shipped profiles, read off `doc/profiles/` rather than off [`PROFILES`]: every `.toml` there
/// that is a profile, which is every one but a file that says it is a departure instead.
fn profiles_on_disk() -> Vec<String> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/profiles");
    let mut names: Vec<String> = std::fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("{}: {error}", directory.display()))
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let name = path.file_stem()?.to_str()?.to_owned();
            let text = std::fs::read_to_string(&path).ok()?;
            (path.extension()? == "toml" && !text.contains("THIS IS NOT A PROFILE")).then_some(name)
        })
        .collect();
    names.sort();
    names
}

#[test]
fn every_profile_on_disk_is_held_here_and_named_by_the_command_line() {
    // ADR 1942: `--profile <name>` compiles the profiles in, so a profile added to `doc/profiles/`
    // and not to the program's list would be one an operator can read about and not choose.
    let mut held: Vec<String> = PROFILES.iter().map(|name| (*name).to_owned()).collect();
    held.sort();
    assert_eq!(
        profiles_on_disk(),
        held,
        "doc/profiles/ and this file's list agree"
    );
    for name in PROFILES {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
            .args(["archive", "--remedy-sites", "--to", "2b", "--profile", name])
            .output()
            .expect("the program runs");
        let printed = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && printed.contains(&format!("for {name} at PDF/A-2b")),
            "--profile {name}: {}{}",
            printed,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// The file written where the program can be pointed at it.
fn operator_file(name: &str, text: &str) -> std::path::PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    path
}

/// ADR 9845: a name a shipped profile no longer has still names it, as `--profile` and as an
/// operator's `base`, and the run says the new name once. The input does not exist, so what is
/// said is said from the command line and the file alone.
#[test]
fn a_former_name_is_taken_and_the_new_one_said_once() {
    let config = operator_file(
        "over-a-former-name.toml",
        "[profile]\nname = \"mine\"\nbase = \"as-if-printed\"\n",
    );
    let absent = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-such-document.pdf");
    for (flag, value) in [
        ("--profile", std::ffi::OsStr::new("as-if-printed")),
        ("--config", config.as_os_str()),
    ] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
            .arg("archive")
            .arg(&absent)
            .args(["--to", "2b", "--in-process", flag])
            .arg(value)
            .arg("-o")
            .arg(Path::new(env!("CARGO_TARGET_TMPDIR")).join("never-written.pdf"))
            .output()
            .expect("the program runs");
        let said = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            said.matches("is named \"at-least-a-scan\" now").count(),
            1,
            "{flag}: {said}"
        );
        assert!(!said.contains("does not read at"), "{flag}: {said}");
    }
}

/// ADR 9869: a file that takes a loss at one site and leaves another site that costs it unanswered
/// is told once which line to add. The worker a window starts is this program, so what it says is
/// what the window shows.
#[test]
fn a_file_answering_another_site_is_told_the_line_to_add_once() {
    let config = operator_file(
        "over-another-site.toml",
        "[profile]\nname = \"mine\"\n\
         [site.\"graphics/only-operators-the-base-standard-defines\"]\nremedy = \"discard\"\n",
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .arg("archive")
        .arg(Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-such-document.pdf"))
        .args(["--to", "2b", "--in-process", "--config"])
        .arg(&config)
        .arg("-o")
        .arg(Path::new(env!("CARGO_TARGET_TMPDIR")).join("never-written.pdf"))
        .output()
        .expect("the program runs");
    let said = String::from_utf8_lossy(&output.stderr);
    let line = "[site.\"graphics/graphics-state-blend-modes-are-defined\"] try = \
                [\"discard:content-as-drawn\"]";
    assert_eq!(said.matches(line).count(), 1, "{said}");
}

/// `doc/rfc/0014` section 6, `doc/questions/A706` item 5: a run at PDF/A-2b, which the file reads
/// at, is refused because the file does not read at PDF/A-2u — and refused before any document,
/// which the input that does not exist shows: a run that had opened it would have said so.
#[test]
fn an_operators_file_failing_at_one_target_is_refused_before_any_document() {
    let config = operator_file("fails-at-2u.toml", FAILS_AT_TWO_U);
    assert!(Configuration::read(FAILS_AT_TWO_U, Target::Two(Level::B)).is_ok());
    assert!(Configuration::read(FAILS_AT_TWO_U, Target::Two(Level::U)).is_err());
    let absent = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-such-document.pdf");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .arg("archive")
        .arg(&absent)
        .args(["--to", "2b", "--in-process", "--config"])
        .arg(&config)
        .arg("-o")
        .arg(Path::new(env!("CARGO_TARGET_TMPDIR")).join("never-written.pdf"))
        .output()
        .expect("the program runs");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{said}");
    assert!(
        said.contains("does not read at PDF/A-2u") && !said.contains("no-such-document"),
        "the file is refused at the target it fails at, and no document was reached: {said}"
    );
    // The arguments were right and the file was not, so the sentence is all that is printed.
    assert!(
        !said.contains("usage:"),
        "a configuration's refusal prints no usage text: {said}"
    );
    assert_eq!(output.status.code(), Some(1), "and keeps the usage status");
}

/// `--remedy-sites --config <file>` with no `--to`: the listings in [`Target::ALL`]'s order up to
/// the first the file does not read at, which ends the run non-zero; a shipped profile, which
/// reads at all six, prints all six and succeeds.
#[test]
fn remedy_sites_with_a_configuration_and_no_target_lists_the_six() {
    let config = operator_file("fails-at-2u-listing.toml", FAILS_AT_TWO_U);
    let failing = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .args(["archive", "--remedy-sites", "--config"])
        .arg(&config)
        .output()
        .expect("the program runs");
    let printed = String::from_utf8_lossy(&failing.stdout);
    let said = String::from_utf8_lossy(&failing.stderr);
    assert!(!failing.status.success(), "{printed}{said}");
    assert!(
        printed.contains("== PDF/A-2b ==")
            && printed.contains("== PDF/A-2u ==")
            && !printed.contains("== PDF/A-2a ==")
            && said.contains("does not read at PDF/A-2u"),
        "{printed}{said}"
    );
    let shipped = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .args([
            "archive",
            "--remedy-sites",
            "--profile",
            "derive-attachments",
        ])
        .output()
        .expect("the program runs");
    let printed = String::from_utf8_lossy(&shipped.stdout);
    assert!(shipped.status.success(), "{printed}");
    for target in TARGETS {
        assert!(
            printed.contains(&format!("== {target} ==")),
            "{target}: {printed}"
        );
    }
}

/// An operator's file stating one site over the shipped `at-least-a-scan`.
const OVER_AS_IF_PRINTED: &str = "[profile]
name = \"as-if-printed-keeping-unknown-annotations\"
base = \"at-least-a-scan\"

[site.\"annotations/subtype-defined-in-iso-32000-1\"]
remedy = \"stop\"
";

/// `doc/rfc/0014` section 6, `doc/questions/A706` item 5: `base` names a shipped profile, the
/// file's own site is the file's at every target, and every other site is the base's, marked so.
#[test]
fn a_base_answers_every_site_the_file_does_not() {
    let site = "annotations/subtype-defined-in-iso-32000-1";
    pdf_archive_convert::profiles::read_at_every_target(OVER_AS_IF_PRINTED)
        .unwrap_or_else(|(target, error)| panic!("{target}: {error}"));
    for target in TARGETS {
        let mine = Configuration::read(OVER_AS_IF_PRINTED, target).expect("it loads");
        let base = Configuration::read(&profile("at-least-a-scan"), target).expect("it loads");
        assert_eq!(mine.base(), Some("at-least-a-scan"));
        assert_eq!(
            mine.name.as_deref(),
            Some("as-if-printed-keeping-unknown-annotations"),
            "a file never announces itself under its base's name"
        );
        let answered = mine.answered();
        assert_eq!(answered.len(), base.answered().len(), "{target}");
        for (answered_site, remedy, read_from) in answered {
            if answered_site == site {
                assert_eq!(remedy, pdf_archive_convert::RemedyKind::Stop);
                assert_eq!(read_from, ReadFrom::ThisFile);
            } else {
                assert_eq!(read_from, ReadFrom::Base("at-least-a-scan".to_owned()));
            }
        }
    }
    let unknown = OVER_AS_IF_PRINTED.replace("base = \"at-least-a-scan\"", "base = \"as-printed\"");
    let error = Configuration::read(&unknown, Target::Two(Level::B)).expect_err("no such base");
    assert!(error.to_string().contains("at-least-a-scan"), "{error}");
    let config = operator_file("over-as-if-printed.toml", OVER_AS_IF_PRINTED);
    let listed = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .args(["archive", "--remedy-sites", "--to", "2b", "--config"])
        .arg(&config)
        .output()
        .expect("the program runs");
    let printed = String::from_utf8_lossy(&listed.stdout);
    assert!(listed.status.success(), "{printed}");
    assert!(
        printed.contains(&format!("{site:?} is answered with `stop` (this file)"))
            && printed.contains("is answered with `discard` (from at-least-a-scan)"),
        "{printed}"
    );
}

/// ADR 10022: an operator's file that asks for it is given an envelope around a file that is no
/// PDF, under the name the file arrived with, and the status is a refused document's (5) and no
/// converted one's.
#[test]
fn an_operators_file_may_ask_for_an_envelope_and_the_status_stays_a_refusal() {
    let config = operator_file(
        "envelope.toml",
        "[profile]\nname = \"mine\"\nbase = \"at-least-a-scan\"\nunopenable-source = \
         \"envelope\"\n",
    );
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let arrived = directory.join("arrived.doc");
    std::fs::write(&arrived, b"no PDF at all").expect("the fixture");
    let written = directory.join("arrived-envelope.pdf");
    let _ = std::fs::remove_file(&written);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .arg("archive")
        .arg(&arrived)
        .args(["--to", "4f", "--in-process", "--config"])
        .arg(&config)
        .arg("-o")
        .arg(&written)
        .output()
        .expect("the program runs");
    let said = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(5), "{said}");
    assert!(
        said.contains("NOT CONVERTED, AND IT NEEDS A PERSON") && said.contains("\"arrived.doc\""),
        "{said}"
    );
    assert!(written.exists(), "{said}");
}
