//! `quorra-transform archive --password-list <file>`: a document that asks for a password is opened
//! by the line of the list that holds it (`doc/questions/A2797`, ADR 10238).
//!
//! Every case is run on both routes: the confined worker is given the list by its broker, and only
//! the list the command line named.

use super::*;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

/// The password that opens the document, in no list but where a case puts it.
const OPENS: &str = "sésame 7f3a";

/// The document's owner password, which opens it as well (ISO 32000-2 §7.6.4.1).
const OWNER: &str = "its owner's 55c1";

/// Passwords that open nothing here, and no word of which a run may say.
const OTHERS: [&str; 2] = ["wrong-one-e19b", "wrong-two-c04d"];

/// What one run answered.
struct Ran {
    status: i32,
    stdout: String,
    stderr: String,
}

impl Ran {
    /// Everything it printed.
    fn said(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }
}

/// Runs the program in `dir` with `input` on its standard input.
fn run(dir: &Path, arguments: &[&str], input: &str) -> Ran {
    let mut child = Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
        .args(arguments)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the program starts");
    let mut stdin = child.stdin.take().expect("piped");
    // not asserted: a run that refuses its arguments ends without reading its input.
    let _closed = stdin.write_all(input.as_bytes());
    drop(stdin);
    let output = child.wait_with_output().expect("the program runs");
    Ran {
        status: output.status.code().expect("the program exited"),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// A directory holding `locked.pdf`, encrypted at revision 6 so that [`OPENS`] or [`OWNER`]
/// opens it,
/// and `plain.pdf`, the same page unencrypted.
fn scratch() -> ScratchDir {
    let dir = ScratchDir::new("password-list");
    std::fs::write(dir.join("plain.pdf"), Conforming::default().build()).expect("written");
    std::fs::write(dir.join("user"), OPENS).expect("written");
    std::fs::write(dir.join("owner"), OWNER).expect("written");
    // A shell for its redirections: each password is read from a descriptor of its own.
    let made = Command::new("sh")
        .args([
            "-c",
            "exec \"$0\" optimize plain.pdf --encrypt-user-fd 3 --encrypt-owner-fd 4 \
             -o locked.pdf 3<user 4<owner",
            env!("CARGO_BIN_EXE_quorra-transform"),
        ])
        .current_dir(&*dir)
        .output()
        .expect("the shell runs");
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    dir
}

/// The conversion of `source` with the list named `list`, on one route.
fn archive(dir: &Path, source: &str, list: &str, input: &str, route: Option<&str>) -> Ran {
    let _absent = std::fs::remove_file(dir.join("out.pdf"));
    let mut arguments = vec![
        "archive",
        source,
        "--to",
        "4",
        "--report=json",
        "--authorise",
        "encryption",
        "--password-list",
        list,
        "-o",
        "out.pdf",
    ];
    arguments.extend(route);
    run(dir, &arguments, input)
}

/// The confined worker and this process.
const ROUTES: [Option<&str>; 2] = [None, Some("--in-process")];

/// No password of any list is in what a run printed.
fn no_password_in(said: &str) {
    for password in [OPENS, OWNER, OTHERS[0], OTHERS[1]] {
        assert!(!said.contains(password), "a password is printed: {said}");
    }
}

#[test]
fn the_last_line_alone_opens_it_and_the_report_says_which_line() {
    let dir = scratch();
    let list = format!("{}\r\n\r\n{}\n{OPENS}\n", OTHERS[0], OTHERS[1]);
    std::fs::write(dir.join("list.txt"), &list).expect("written");
    for route in ROUTES {
        for (named, input) in [("list.txt", ""), ("-", list.as_str())] {
            let ran = archive(&dir, "locked.pdf", named, input, route);
            // 3: written, with the encryption's loss named.
            assert_eq!(ran.status, 3, "{route:?} {named}: {}", ran.said());
            assert!(
                ran.stdout.contains("\"opened_by_password_list_line\": 4"),
                "an empty line is counted: {}",
                ran.stdout
            );
            no_password_in(&ran.said());
            let archived = std::fs::read(dir.join("out.pdf")).expect("the archive is written");
            let four = Target::Four(Flavour::Plain);
            assert_eq!(
                holds(&archived, four).verdict(),
                Verdict::Conforms,
                "and is in the clear, as ISO 19005-4 has it"
            );
            for password in [OPENS, OTHERS[0], OTHERS[1]] {
                let password = password.as_bytes();
                assert!(!archived.windows(password.len()).any(|at| at == password));
            }
        }
    }
}

#[test]
fn an_owner_password_in_the_list_opens_it_too() {
    let dir = scratch();
    for route in ROUTES {
        let ran = archive(&dir, "locked.pdf", "owner", "", route);
        assert_eq!(ran.status, 3, "{}", ran.said());
        assert!(
            ran.stdout.contains("\"opened_by_password_list_line\": 1"),
            "{}",
            ran.stdout
        );
        no_password_in(&ran.said());
    }
}

#[test]
fn a_list_that_opens_nothing_is_refused_by_how_many_were_tried() {
    let dir = scratch();
    for route in ROUTES {
        let list = format!("{}\n\n{}\n", OTHERS[0], OTHERS[1]);
        let ran = archive(&dir, "locked.pdf", "-", &list, route);
        assert_eq!(ran.status, 8, "{}", ran.said());
        assert!(
            ran.stdout.contains("\"because\": \"password-required\""),
            "{}",
            ran.stdout
        );
        assert!(
            ran.said().contains("none of the 2 in the list opens it"),
            "{}",
            ran.said()
        );
        no_password_in(&ran.said());
        assert!(!dir.join("out.pdf").exists(), "nothing is written");
    }
}

#[test]
fn a_document_that_asks_for_no_password_names_no_line() {
    let dir = scratch();
    for route in ROUTES {
        let ran = archive(&dir, "plain.pdf", "-", OTHERS[0], route);
        assert_eq!(ran.status, 0, "{}", ran.said());
        assert!(
            !ran.stdout.contains("opened_by_password_list_line\": 1"),
            "{}",
            ran.stdout
        );
    }
}

#[test]
fn a_list_over_its_bound_or_in_the_wrong_place_is_refused_before_a_file_is_opened() {
    let dir = scratch();
    let too_many = "wrong-one-e19b\n".repeat(1001);
    for route in ROUTES {
        let ran = archive(&dir, "locked.pdf", "-", &too_many, route);
        assert_ne!(ran.status, 0, "{}", ran.said());
        assert!(
            ran.said().contains("more than 1000 lines"),
            "{}",
            ran.said()
        );
        no_password_in(&ran.said());
        let ran = archive(&dir, "locked.pdf", "absent.txt", "", route);
        assert_ne!(ran.status, 0);
        assert!(ran.said().contains("absent.txt"), "{}", ran.said());
    }
    let both = run(
        &dir,
        &[
            "archive",
            "locked.pdf",
            "--to",
            "4",
            "--password-list",
            "list.txt",
            "--password-fd",
            "0",
            "-o",
            "out.pdf",
        ],
        OPENS,
    );
    assert_eq!(both.status, 1, "{}", both.said());
    assert!(both.said().contains("not both"), "{}", both.said());
    let elsewhere = run(
        &dir,
        &[
            "optimize",
            "locked.pdf",
            "--password-list",
            "-",
            "-o",
            "out.pdf",
        ],
        OPENS,
    );
    assert_eq!(elsewhere.status, 1, "{}", elsewhere.said());
    assert!(!dir.join("out.pdf").exists());
}
