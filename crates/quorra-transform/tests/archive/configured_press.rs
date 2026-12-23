//! The tests of `archive/configured_press.rs` that start the program, which live with the program
//! because `CARGO_BIN_EXE_` names only a package's own binaries (ADR 5725's fourth step).

use super::*;

#[path = "../../../pdf-archive-convert/tests/archive/configured_press/shared.rs"]
mod shared;
use shared::{INKS, SRGB, cmyk_without_an_intent, destination_profile};

/// The command line, run in `at`: whether it wrote the archive, with or without a named loss
/// (RFC 0002 section 4.4's 0 and 3), and what it printed on each stream.
fn run_in(at: &std::path::Path, arguments: &[&str]) -> (bool, String, String) {
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .current_dir(at)
        .args(arguments)
        .output()
        .expect("the program runs");
    (
        matches!(run.status.code(), Some(0 | 3)),
        String::from_utf8_lossy(&run.stdout).into_owned(),
        String::from_utf8_lossy(&run.stderr).into_owned(),
    )
}

/// A scratch directory holding `in.pdf` and `company/press.toml` naming `company/<press>`.
fn a_company(name: &str, press: &str, bytes: &[u8]) -> ScratchDir {
    let scratch = ScratchDir::new(&format!("quorra-remedy-{name}"));
    std::fs::write(scratch.join("in.pdf"), cmyk_without_an_intent()).expect("the source");
    let company = scratch.join("company");
    std::fs::create_dir_all(&company).expect("the company's directory");
    std::fs::write(
        company.join("press.toml"),
        format!("[profile]\nbase = \"at-least-a-scan\"\npress = \"{press}\"\n"),
    )
    .expect("the configuration");
    std::fs::write(company.join(press), bytes).expect("the press");
    std::fs::write(scratch.join("gracol.icc"), PRESS).expect("the flag's profile");
    scratch
}

#[test]
fn the_command_line_reads_the_press_beside_its_configuration_and_the_flag_outranks_it() {
    let scratch = a_company("press-beside", "inks.icc", INKS);
    // Run from the scratch directory, so `inks.icc` resolves only against the configuration's own.
    let (ok, said, warned) = run_in(
        &scratch,
        &[
            "archive",
            "in.pdf",
            "--to",
            "2b",
            "--config",
            "company/press.toml",
            "-o",
            "out.pdf",
        ],
    );
    assert!(ok, "{said}\n{warned}");
    assert!(
        warned.contains("names the press company/inks.icc") && warned.contains("copyright tag"),
        "{warned}"
    );
    assert!(
        warned.contains("the press your configuration names"),
        "{said}\n{warned}"
    );
    let output = std::fs::read(scratch.join("out.pdf")).expect("written");
    assert_eq!(destination_profile(&output), INKS);

    let (ok, said, warned) = run_in(
        &scratch,
        &[
            "archive",
            "in.pdf",
            "--to",
            "2b",
            "--config",
            "company/press.toml",
            "--output-intent-profile",
            "gracol.icc",
            "-o",
            "flag.pdf",
        ],
    );
    assert!(ok, "{said}\n{warned}");
    let output = std::fs::read(scratch.join("flag.pdf")).expect("written");
    assert_eq!(destination_profile(&output), PRESS);
}

#[test]
fn the_command_line_refuses_a_press_it_cannot_use_naming_the_file() {
    let scratch = a_company("press-refused", "srgb.icc", SRGB);
    let (ok, _, warned) = run_in(
        &scratch,
        &[
            "archive",
            "in.pdf",
            "--to",
            "2b",
            "--config",
            "company/press.toml",
            "-o",
            "out.pdf",
        ],
    );
    assert!(!ok);
    assert!(
        warned.contains("[profile] press names company/srgb.icc")
            && warned.contains("this one is a mntr profile over RGB"),
        "{warned}"
    );
    std::fs::write(
        scratch.join("company/press.toml"),
        "[profile]\nbase = \"at-least-a-scan\"\npress = \"missing.icc\"\n",
    )
    .expect("the configuration");
    let (ok, _, warned) = run_in(
        &scratch,
        &[
            "archive",
            "in.pdf",
            "--to",
            "2b",
            "--config",
            "company/press.toml",
            "-o",
            "out.pdf",
        ],
    );
    assert!(!ok);
    assert!(
        warned.contains("[profile] press names company/missing.icc, which cannot be read"),
        "{warned}"
    );
    assert!(!scratch.join("out.pdf").exists());
}
