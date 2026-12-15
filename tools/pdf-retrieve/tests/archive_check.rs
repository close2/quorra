//! What a program reads when it asks `quorra-retrieve archive-check`: the validator's own report,
//! schema `pdf-archive-report/1`, with the ecosystem's tolerance of a failed place (ADRs 7509, 7510,
//! 7565).
//!
//! The binary is started as a caller starts it, and its standard output is read with `serde_json`,
//! a reader independent of the writer, so the test holds the bytes a program receives and not the
//! library's value.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::Value;

/// A one-signer CMS `SignedData` whose signer is ECDSA with SHA-256 over a P-256 key, with its
/// self-signed certificate: `pdf-archive`'s test vector for the PKCS #7 row, copied because a test
/// of another crate cannot reach a private constant. X.690 and RFC 5652 define the encoding; what
/// matters here is that RFC 2315 sections 6.4 and 9.4 do not admit the scheme, so the row fails,
/// and ISO 32000-2:2020 Table 260 names it, so the failed place carries a tolerance.
const ONE_SIGNER: &str = "\
    3082034e06092a864886f70d010702a082033f3082033b020101310d300b0609\
    608648016503040201300b06092a864886f70d010701a082018e3082018a3082\
    0131a003020102021477eee907c9f93e0b5e2854922e2574b34572912c300a06\
    082a8648ce3d040302301b3119301706035504030c107064662d617263686976\
    652d74657374301e170d3236313230393233313330325a170d33363132303632\
    33313330325a301b3119301706035504030c107064662d617263686976652d74\
    6573743059301306072a8648ce3d020106082a8648ce3d030107034200044b30\
    b9219897dc23906631697bd06dec3cb5886c60268f0744b783bcc07db680bf21\
    9c05ff1837bd43b2a1f28f39740d609b4bee98a0c37a6607427ed5c9c14ba353\
    3051301d0603551d0e04160414ce78629b7da9c0df728b7d67dcfd437ec663d0\
    53301f0603551d23041830168014ce78629b7da9c0df728b7d67dcfd437ec663\
    d053300f0603551d130101ff040530030101ff300a06082a8648ce3d04030203\
    4700304402204415bc308d1e1eab8db8c1df1e88d6ca4e99890599dc1047c241\
    aa24227e1e1d02204a14fb52b62e7c7170f0bacfa68b7908b36164dc2cf97cc8\
    fb63c7e34530a08831820186308201820201013033301b311930170603550403\
    0c107064662d617263686976652d74657374021477eee907c9f93e0b5e285492\
    2e2574b34572912c300b0609608648016503040201a081e4301806092a864886\
    f70d010903310b06092a864886f70d010701301c06092a864886f70d01090531\
    0f170d3236313230393233313330325a302f06092a864886f70d010904312204\
    20d6eade346b42f707c1684aa3d3c029ab0809164b8b878fcccf56fe1d83b3dc\
    1d307906092a864886f70d01090f316c306a300b060960864801650304012a30\
    0b0609608648016503040116300b0609608648016503040102300a06082a8648\
    86f70d0307300e06082a864886f70d030202020080300d06082a864886f70d03\
    02020140300706052b0e030207300d06082a864886f70d0302020128300a0608\
    2a8648ce3d04030204483046022100c7952a52b8cfc90196cade7aa0bc505ffb\
    0a505b6cafd16e2acb30dc2967ff670221008fbc6fce0137c9896b36efe0db32\
    9cdfdd69eb8825ee09ec851f87dbbe3b1ac8";

/// A one-page document whose one signature field holds [`ONE_SIGNER`] under
/// `adbe.pkcs7.detached`, written to a temporary file, because the program takes a path; `label`
/// keeps each test's file its own, since one test binary's tests share a process.
fn signed_document(label: &str) -> PathBuf {
    let contents: String = ONE_SIGNER.split_whitespace().collect();
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /SigFlags 3 >> >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>".to_owned(),
        "<< /FT /Sig /T (Signature1) /V 5 0 R /Type /Annot /Subtype /Widget /Rect [0 0 0 0] \
         /P 3 0 R /F 132 >>"
            .to_owned(),
        format!(
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange [0 0 0 0] /Contents <{contents}> >>"
        ),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref = out.len();
    let _ = write!(
        out,
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len().saturating_add(1)
    );
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len().saturating_add(1)
    );
    let path = std::env::temp_dir().join(format!(
        "pdf-retrieve-archive-check-{}-{label}.pdf",
        std::process::id()
    ));
    std::fs::write(&path, out).expect("the temporary directory is writable");
    path
}

/// The program, asked `archive-check` of `path` for `target`.
fn archive_check(path: &PathBuf, target: &str) -> Output {
    asked(path, target, &[], None)
}

/// The program, asked `archive-check` with `extra` arguments after the target, and with the
/// worker named by `worker` where one is.
fn asked(path: &PathBuf, target: &str, extra: &[&str], worker: Option<&Path>) -> Output {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-retrieve"));
    command
        .arg("archive-check")
        .arg(path)
        .arg(target)
        .args(extra);
    if let Some(worker) = worker {
        command.env(pdf_retrieve::confined::WORKER_PATH_VARIABLE, worker);
    }
    command.output().expect("the program the build made starts")
}

/// The answer parses, names its schema, and carries the ECDSA signer's tolerance on the PKCS #7
/// row's failed place, while the verdict stays the strict one (A2355's amendment, ADR 7509).
///
/// **The exit status is the verdict's neither way.** A non-conforming document is an answer, so
/// the status is zero, and a wholly tolerated failure is still `does-not-conform` in the JSON:
/// the tolerance moves neither.
#[test]
fn the_answer_is_the_validators_report_with_its_tolerance() {
    let path = signed_document("tolerance");
    let output = archive_check(&path, "2b");
    let _ = std::fs::remove_file(&path);
    assert!(
        output.status.success(),
        "a non-conforming document is an answer: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let answer: Value = serde_json::from_slice(&output.stdout).expect("the answer is JSON");
    assert_eq!(answer["schema"], "pdf-archive-report/1");
    assert_eq!(answer["target"], "PDF/A-2b");
    assert_eq!(answer["verdict"], "does-not-conform");
    let row = answer["judgements"]
        .as_array()
        .expect("judgements is an array")
        .iter()
        .find(|judgement| judgement["id"] == "signatures/signature-object-conforms-to-pkcs7")
        .expect("the PKCS #7 row binds PDF/A-2b");
    assert_eq!(row["outcome"], "failed", "{row}");
    assert_eq!(row["tolerated"], true, "the one place is tolerated: {row}");
    let tolerance = &row["places"][0]["tolerated"];
    assert_eq!(
        tolerance["is"],
        "evidence about the ecosystem, not a reading of the standard"
    );
    assert_eq!(tolerance["argued_in"], "ADR 7509");
    let evidence = tolerance["evidence"]
        .as_array()
        .expect("evidence is an array");
    assert!(
        evidence.iter().any(|fact| fact["kind"] == "standard"
            && fact["says"]
                .as_str()
                .is_some_and(|says| says.contains("ECDSA"))),
        "{tolerance}"
    );
}

/// What the program cannot answer is still an error: an unknown target exits non-zero, with its
/// sentence on standard error and nothing on standard output.
#[test]
fn a_target_that_does_not_exist_is_refused() {
    let path = signed_document("unknown-target");
    let output = archive_check(&path, "2z");
    let _ = std::fs::remove_file(&path);
    assert!(!output.status.success());
    assert_eq!(output.stdout, b"");
    assert!(String::from_utf8_lossy(&output.stderr).contains("no such PDF/A target"));
}

/// The worker the program starts greets its broker confined: on Linux and macOS the system-call
/// filter or the Seatbelt profile is in force, with an address-space ceiling (ADR 7597).
#[test]
fn the_worker_greets_its_broker_confined() {
    let worker = confined_transport::program_beside_executable(
        pdf_retrieve::confined::WORKER_PROGRAM,
        pdf_retrieve::confined::WORKER_PATH_VARIABLE,
    )
    .expect("cargo builds the worker beside the program for an integration test");
    let host = confined_transport::Host::start_under(
        &worker,
        &pdf_retrieve::confined::IDENTITY,
        pdf_sandbox::lockdown::Profile::Interpreter,
        &confined_transport::Canceller::new(),
    )
    .expect("the worker starts and greets");
    let confinement = host.confinement();
    if cfg!(any(target_os = "linux", target_os = "macos")) {
        assert!(confinement.is_enforced(), "{confinement:?}");
        assert!(confinement.address_space_limit > 0, "{confinement:?}");
    }
}

/// The two routes differ in the process alone: the report the confined worker writes is the one
/// `--in-process` writes, byte for byte, and only the second says on standard error that it parsed
/// unconfined (ADR 7597).
#[test]
fn the_confined_report_is_the_in_process_report() {
    let path = signed_document("routes");
    let confined = asked(&path, "2b", &[], None);
    let here = asked(&path, "2b", &["--in-process"], None);
    let _ = std::fs::remove_file(&path);
    let said = |output: &Output| String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(confined.status.success(), "{}", said(&confined));
    assert!(here.status.success(), "{}", said(&here));
    assert!(confined.stdout.starts_with(b"{"), "{}", said(&confined));
    assert_eq!(confined.stdout, here.stdout);
    assert!(said(&here).contains("unconfined"), "{}", said(&here));
    if cfg!(any(target_os = "linux", target_os = "macos")) {
        assert_eq!(
            said(&confined),
            "",
            "a confined run says nothing beside its answer"
        );
    }
}

/// **The program that is not confined never parses the document**: with the worker named as a
/// program that does not exist, `archive-check` gives no verdict — nothing on standard output, a
/// non-zero status, and a sentence naming the worker — rather than reading the file itself, which
/// only `--in-process` asks it to do (ADR 7597).
#[test]
fn without_its_worker_the_program_gives_no_verdict() {
    let path = signed_document("no-worker");
    let nowhere = std::env::temp_dir().join(format!(
        "pdf-retrieve-no-such-worker-{}",
        std::process::id()
    ));
    let output = asked(&path, "2b", &[], Some(&nowhere));
    let _ = std::fs::remove_file(&path);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{stderr}");
    assert_eq!(output.stdout, b"", "{stderr}");
    assert!(stderr.contains("worker"), "{stderr}");
}
