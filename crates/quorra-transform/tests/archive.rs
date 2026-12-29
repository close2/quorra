//! The tests of `archive.rs` that start the program, which live with the program because
//! `CARGO_BIN_EXE_` names only a package's own binaries (ADR 5725's fourth step). The fixtures
//! they build from are held once, in `shared.rs`, which `archive.rs` includes too.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot be built must fail loudly"
)]

#[path = "../../../tools/conformance/test-support/scratch_dir.rs"]
mod scratch_dir;
use scratch_dir::ScratchDir;

use pdf_archive::{Flavour, Target, Verdict};

#[path = "../../pdf-archive-convert/tests/archive/shared.rs"]
#[expect(
    dead_code,
    reason = "the library's tests build the stated-packet fixture; the program's runs build none"
)]
mod shared;
use shared::{
    Conforming, PRESS, Packet, a_derive_configuration, a_document_whose_stream_names_a_url,
    a_part_four_document_with_an_attachment, a_resolve_configuration, a_stand_in_converter, holds,
    stream,
};

#[test]
fn the_command_line_program_reads_a_file_beside_the_document_and_refuses_everything_else() {
    // The two-pass shape end to end: a first pass names what it needs, `quorra-transform` reads
    // what `doc/adr/1155`'s rule permits, and the second pass writes the file. The same run shows
    // the rule refusing a specification of more than one component, because both streams are in
    // one document and only one of them is resolvable.
    let scratch = ScratchDir::new("quorra-remedy-external");
    let outside = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << >> /F (logo.dat) \
         /Length 0",
        b"",
    );
    let elsewhere = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << >> \
         /F (../secrets/logo.dat) /Length 0",
        b"",
    );
    let source = Conforming {
        resources: "/XObject << /Fm0 6 0 R /Fm1 7 0 R >>".to_owned(),
        objects: vec![
            String::from_utf8(outside).expect("ascii"),
            String::from_utf8(elsewhere).expect("ascii"),
        ],
        ..Conforming::default()
    }
    .build();
    let at = scratch.join("in.pdf");
    std::fs::write(&at, &source).expect("the source");
    std::fs::write(
        scratch.join("logo.dat"),
        b"% the file this stream pointed at\n",
    )
    .expect("the file the document names");
    let out = scratch.join("out.pdf");

    let run = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .args([
            "archive",
            at.to_str().expect("utf-8"),
            "--to",
            "4",
            "--resolve-external-data",
            "-o",
            out.to_str().expect("utf-8"),
        ])
        .output()
        .expect("the program runs");
    let said = String::from_utf8_lossy(&run.stderr).into_owned();
    // One stream is resolvable and one is not, so the requirement stays refused and no file is
    // written — which is the whole preparation's rule: a half-embedded document still fails.
    assert!(
        said.contains("takes the 34 byte(s)"),
        "the file beside the document is read: {said}"
    );
    assert!(
        said.contains("component(s)"),
        "the specification reaching out of the directory is refused by the rule: {said}"
    );
    assert!(
        !out.exists(),
        "one stream unresolved, so nothing is written"
    );
}

#[test]
fn one_command_converts_a_document_whose_configuration_names_a_tool() {
    // **The owner's sentence, made true.** `A54`'s doubt was that "a normal user would expect it
    // just to happen", and this is the whole of the answer: one command, a configuration naming a
    // program, and the file is written. `apply` still starts nothing — the program between the two
    // passes is started by `quorra-transform`'s own loop through the shared executor, which is the
    // only code in this tree that spawns a process.
    let scratch = ScratchDir::new("quorra-remedy-one-command");
    let derived = Conforming::default().build();
    let script = a_stand_in_converter(&scratch, &derived);
    let site = "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile";
    let source = scratch.join("in.pdf");
    std::fs::write(
        &source,
        a_part_four_document_with_an_attachment(Some("text#2Fcsv")),
    )
    .expect("the source");
    let config = scratch.join("remedies.toml");
    std::fs::write(&config, a_derive_configuration(site, &script)).expect("the configuration");
    let out = scratch.join("out.pdf");

    let run = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .args([
            "archive",
            source.to_str().expect("utf-8"),
            "--to",
            "4",
            "--config",
            config.to_str().expect("utf-8"),
            "-o",
            out.to_str().expect("utf-8"),
        ])
        .output()
        .expect("the program runs");
    let said = String::from_utf8_lossy(&run.stderr).into_owned();
    assert!(
        run.status.success(),
        "the conversion exited {:?}: {said}",
        run.status.code()
    );
    // `doc/questions/A56`: the warning is printed where the operator meets the tool.
    assert!(
        said.contains("this runs a program you chose, on a document you did not write"),
        "the warning is said before the program runs: {said}"
    );
    assert!(
        said.contains("this is derived, not original"),
        "and the report says what the archive now is: {said}"
    );
    let written = std::fs::read(&out).expect("the file was written");
    assert_eq!(
        holds(&written, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms,
        "and it is held to the target"
    );
}

/// 2397-C03 and A1412: a tool this program cannot even attempt — here because the directory the
/// executor makes for it cannot be made — is this program unable to run, status 6, and not the
/// operator's arguments: no usage text above it.
#[test]
fn a_tool_that_cannot_be_attempted_is_status_six_and_no_usage() {
    let scratch = ScratchDir::new("quorra-remedy-unattempted");
    let derived = Conforming::default().build();
    let script = a_stand_in_converter(&scratch, &derived);
    let site = "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile";
    let source = scratch.join("in.pdf");
    std::fs::write(
        &source,
        a_part_four_document_with_an_attachment(Some("text#2Fcsv")),
    )
    .expect("the source");
    let config = scratch.join("remedies.toml");
    std::fs::write(&config, a_derive_configuration(site, &script)).expect("the configuration");
    let out = scratch.join("out.pdf");
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .args([
            "archive",
            source.to_str().expect("utf-8"),
            "--to",
            "4",
            "--config",
            config.to_str().expect("utf-8"),
            "-o",
            out.to_str().expect("utf-8"),
        ])
        .env("TMPDIR", scratch.join("no-such-directory"))
        .output()
        .expect("the program runs");
    let said = String::from_utf8_lossy(&run.stderr).into_owned();
    assert_eq!(run.status.code(), Some(6), "{said}");
    assert!(!said.contains("usage:"), "no usage text: {said}");
    assert!(
        said.contains("working directory"),
        "the cause is named: {said}"
    );
    assert!(!out.exists(), "no file is written");
}

#[test]
fn one_command_fetches_what_a_locator_names_and_writes_it_into_the_stream() {
    // **The two-pass shape end to end at this site.** `apply` opens no path and no socket; the
    // program between the passes is started by `quorra-transform`'s own loop through the shared
    // executor, and the bytes land in the plan exactly as `--resolve-external-data`'s do
    // (`doc/adr/1199`, `doc/adr/1209`).
    //
    // The stand-in fetcher is a shell script this test writes, for `a_stand_in_converter`'s
    // reason: nothing on the machine this suite runs on resolves a `file:` locator, and what is
    // proved here is the seam rather than somebody's fetcher. It reads the specification on
    // standard input — where §7.11.5's locator travels, because `doc/rfc/0007` section 4.1 keeps
    // everything document-derived out of the argument vector — and writes the bytes back.
    let scratch = ScratchDir::new("quorra-remedy-resolve-external");
    let data = scratch.join("logo.dat");
    std::fs::write(&data, b"% what the locator pointed at\n").expect("the file");
    let script = scratch.join("fetch");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\n# A stand-in fetcher: read the specification, write what it names.\n\
             cat > \"$0.spec\"\ncat {:?}\n",
            data.to_string_lossy()
        ),
    )
    .expect("the script");
    let source = scratch.join("in.pdf");
    std::fs::write(
        &source,
        a_document_whose_stream_names_a_url("file:///logo.dat", Packet::Unnamed),
    )
    .expect("the source");
    let config = scratch.join("remedies.toml");
    std::fs::write(
        &config,
        a_resolve_configuration("/bin/sh", &format!("{:?}", script.to_string_lossy())),
    )
    .expect("the configuration");
    let out = scratch.join("out.pdf");

    let run = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .args([
            "archive",
            source.to_str().expect("utf-8"),
            "--to",
            "4",
            "--config",
            config.to_str().expect("utf-8"),
            "-o",
            out.to_str().expect("utf-8"),
        ])
        .output()
        .expect("the program runs");
    let said = String::from_utf8_lossy(&run.stderr).into_owned();
    assert!(
        run.status.success(),
        "the conversion exited {:?}: {said}",
        run.status.code()
    );
    let handed = std::fs::read_to_string(format!("{}.spec", script.display()))
        .expect("the specification reached the program");
    assert_eq!(
        handed, "file:///logo.dat",
        "the locator the document wrote is what the program was handed"
    );
    let written = std::fs::read(&out).expect("the file was written");
    assert_eq!(
        holds(&written, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms,
        "and what was written is held to the target"
    );
    assert!(
        String::from_utf8_lossy(&written).contains("% what the locator pointed at"),
        "with the fetched bytes inside the file"
    );
}

/// An archive asked for output protection is refused rather than written plain: ISO 19005's
/// `file-structure/no-encryption` keeps `/Encrypt` out of the PDF/A output, and a caller that
/// asked for protection and received none would have been told nothing.
///
/// The library's converter entry takes no protection at all (ADR 5725), so the command line is
/// the one place the question can still be put, and it is refused there as a usage error, with
/// nothing written.
#[test]
fn an_archive_given_output_protection_is_refused_rather_than_written_plain() {
    let scratch = ScratchDir::new("quorra-archive-protected");
    let source = scratch.join("in.pdf");
    std::fs::write(&source, Conforming::default().build()).expect("the source");
    let out = scratch.join("out.pdf");
    let run = |protected: bool| {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"));
        command.args(["archive", "--to", "4"]);
        if protected {
            command.args(["--encrypt-owner-fd", "0"]);
        }
        command
            .args([
                source.to_str().expect("utf-8"),
                "-o",
                out.to_str().expect("utf-8"),
            ])
            .output()
            .expect("the program runs")
    };
    let refused = run(true);
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert_eq!(refused.status.code(), Some(1), "{said}");
    assert!(
        said.contains("apply to split, merge, pages, optimize, redact and repair"),
        "{said}"
    );
    assert!(!out.exists(), "nothing is written");
    // The control: the same command with no protection converts.
    let converted = run(false);
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );
    assert!(out.exists(), "the unprotected archive is written");
}

/// RFC 0002 section 4.4: "output written" with warnings is 3, `--strict` makes it 2 and
/// `--quiet-warnings` 0. A named loss the archive took is such a warning
/// (`doc/questions/A2666`), and an archive that lost nothing is 0.
#[test]
fn an_archive_that_took_a_named_loss_exits_three() {
    let scratch = ScratchDir::new("quorra-archive-loss-exits-three");
    let grey = "[/CalGray << /WhitePoint [0.9505 1.0 1.089] >>]";
    let smoothed = |on: bool| {
        let image = format!(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace {grey} \
             /BitsPerComponent 8 /Interpolate {on} /Length 1"
        );
        Conforming {
            objects: vec![String::from_utf8_lossy(&stream(&image, b"0")).into_owned()],
            resources: "/XObject << /Im0 6 0 R >>".to_owned(),
            contents: Some((String::new(), b"q 10 0 0 10 0 0 cm /Im0 Do Q".to_vec())),
            ..Conforming::default()
        }
        .build()
    };
    std::fs::write(scratch.join("lossy.pdf"), smoothed(true)).expect("the source");
    std::fs::write(scratch.join("whole.pdf"), smoothed(false)).expect("the source");
    let run = |source: &str, more: &[&str]| {
        let out = scratch.join("out.pdf");
        let _absent = std::fs::remove_file(&out);
        let ran = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
            .current_dir(&*scratch)
            .args(["archive", source, "--to", "4", "--profile", "as-shown"])
            .args(more)
            .args(["-o", "out.pdf"])
            .output()
            .expect("the program runs");
        let said = String::from_utf8_lossy(&ran.stderr).into_owned();
        assert!(out.exists(), "{source} {more:?} writes the archive: {said}");
        (ran.status.code(), said)
    };
    let (status, said) = run("lossy.pdf", &[]);
    assert_eq!(status, Some(3), "{said}");
    assert!(
        said.contains("warning: the archive took the loss image-smoothing: "),
        "the loss is named on standard error: {said}"
    );
    let (status, said) = run("lossy.pdf", &["--quiet-warnings"]);
    assert_eq!(status, Some(0), "{said}");
    let (status, said) = run("lossy.pdf", &["--strict"]);
    assert_eq!(status, Some(2), "{said}");
    let (status, said) = run("whole.pdf", &[]);
    assert_eq!(status, Some(0), "{said}");
    assert!(!said.contains("took the loss"), "{said}");
}

#[path = "archive/configured_press.rs"]
mod configured_press;

#[path = "archive/or_else_to.rs"]
mod or_else_to;

#[path = "archive/password_list.rs"]
mod password_list;

#[path = "archive/recovered.rs"]
mod recovered;
