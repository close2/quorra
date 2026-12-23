//! The test of `archive/recovered.rs` that starts the program, which lives with the program because
//! `CARGO_BIN_EXE_` names only a package's own binaries (ADR 5725's fourth step).

use super::*;

#[path = "../../../pdf-archive-convert/tests/archive/recovered/shared.rs"]
mod shared;
use shared::{corpus, refused_under_every_profile_with_the_checker_s_sentence};

#[test]
fn t02_03_006_is_refused_by_name_with_exit_4_and_the_checker_s_sentence() {
    // The corpus witness of A775: `T02-03_006_page-object-missing`'s root states /Count 1 and its
    // one kid is placed where object 3 sits. The program's own exit status is RFC 0002 section
    // 4.4's 4, "we declined", and nothing is written.
    let path =
        "doc/corpora/format-corpus/pdf-handbuilt-test-corpus/T02-03_006_page-object-missing.pdf";
    let Some(source) = corpus(path) else {
        return;
    };
    let sentence = refused_under_every_profile_with_the_checker_s_sentence(&source);
    assert!(
        sentence.starts_with(
            "page-not-held: its page tree root's /Count states 1 page and the \
             file holds 0 of them"
        ),
        "{sentence}"
    );
    let directory = ScratchDir::new("r-t02-03-006");
    std::fs::write(directory.join("in.pdf"), &source).expect("the source is written");
    for profile in ["at-least-a-scan", "state-every-loss"] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
            .args([
                "archive",
                "in.pdf",
                "--to",
                "2b",
                "--profile",
                profile,
                "-o",
                "out.pdf",
            ])
            .current_dir(&directory)
            .output()
            .expect("the program runs");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(4), "{profile}: {stderr}");
        assert!(stderr.contains(&sentence), "{profile}: {stderr}");
        assert!(!directory.join("out.pdf").exists(), "{profile}");
    }
}
