//! A person at a terminal is asked for a password, and nothing of what they type is shown (ADR
//! 11374). The terminal is a pseudo-terminal and the person is this test.

#![cfg(target_os = "linux")]
#![expect(clippy::expect_used, reason = "a test that cannot go on says why")]

use std::ffi::CStr;
use std::fs::File;
use std::io::{Read as _, Write as _};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::process::{Child, Command, Stdio};

use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{LocalModes, tcgetattr};

#[path = "../../../tools/conformance/test-support/scratch_dir.rs"]
mod scratch_dir;
use scratch_dir::ScratchDir;

/// What the person types, which must be shown nowhere.
const SECRET: &str = "Zwetschkenknoedel mit Broesel";

/// The program at a terminal, whose other end this is.
struct AtATerminal {
    /// The keyboard and the screen.
    person: File,
    /// The terminal as the program has it, held so that its settings can be asked about.
    terminal: File,
    /// The program.
    program: Child,
    /// Everything the screen showed so far.
    shown: String,
}

impl AtATerminal {
    fn start(dir: &Path, arguments: &[&str]) -> Self {
        let person = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).expect("a terminal");
        grantpt(&person).expect("ours");
        unlockpt(&person).expect("open");
        let name = ptsname(&person, Vec::new()).expect("a name");
        let name: &CStr = &name;
        let terminal = File::options()
            .read(true)
            .write(true)
            .open(Path::new(std::ffi::OsStr::from_bytes(name.to_bytes())))
            .expect("the program's end");
        let end = || Stdio::from(terminal.try_clone().expect("a second handle"));
        let program = Command::new(env!("CARGO_BIN_EXE_quorra-transform"))
            .args(arguments)
            .current_dir(dir)
            .stdin(end())
            .stdout(Stdio::null())
            .stderr(end())
            .spawn()
            .expect("the program runs");
        Self {
            person: File::from(person),
            terminal,
            program,
            shown: String::new(),
        }
    }

    /// Waits until the screen says `question` anew, and types `answer`.
    fn answer(&mut self, question: &str, answer: &str) {
        let before = self.shown.len();
        while !self
            .shown
            .get(before..)
            .is_some_and(|new| new.contains(question))
        {
            let mut some = [0_u8; 256];
            let read = self.person.read(&mut some).expect("the screen");
            let some = some.get(..read).expect("as much as was read");
            self.shown.push_str(&String::from_utf8_lossy(some));
        }
        self.person.write_all(answer.as_bytes()).expect("typed");
    }

    /// The exit status, and everything the screen showed. The terminal shows what is typed again.
    fn end(mut self) -> (Option<i32>, String) {
        let status = self.program.wait().expect("an end");
        let modes = tcgetattr(&self.terminal).expect("settings").local_modes;
        assert!(modes.contains(LocalModes::ECHO | LocalModes::ICANON | LocalModes::ISIG));
        // With the last handle of the program's end closed, the screen ends after what it holds.
        drop(self.terminal);
        let mut rest = Vec::new();
        let _ended = self.person.read_to_end(&mut rest);
        self.shown.push_str(&String::from_utf8_lossy(&rest));
        (status.code(), self.shown)
    }
}

/// A password is asked for twice, two that differ are asked for again, and the copy opens with it.
/// Opening it asks three times at most, and Ctrl+C ends the asking.
#[test]
fn a_person_is_asked_and_nothing_they_type_is_shown() {
    let dir = ScratchDir::new("asked");
    let document = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc")
        .join("PDF20_AN001-BPC.pdf");
    std::fs::copy(document, dir.join("in.pdf")).expect("a document");
    let typed = format!("{SECRET}\n");

    let mut asked = AtATerminal::start(&dir, &["protect", "in.pdf", "-o", "out.pdf"]);
    asked.answer("New password: ", &typed);
    asked.answer("The same again: ", "something else\n");
    asked.answer("New password: ", &typed);
    asked.answer("The same again: ", &typed);
    let (status, shown) = asked.end();
    assert_eq!(status, Some(0), "{shown}");
    assert!(!shown.contains(SECRET), "{shown}");
    assert!(!shown.contains("something else"), "{shown}");
    let copy = std::fs::read(dir.join("out.pdf")).expect("a copy");
    let limits = pdf_syntax::Limits::default();
    assert!(pdf_syntax::Document::open_with_password(copy, limits, SECRET).is_ok());

    let render = [
        "render", "out.pdf", "--pages", "1", "--dpi", "20", "-o", "p.png",
    ];
    let mut asked = AtATerminal::start(&dir, &render);
    asked.answer("Password for", "wrong\n");
    asked.answer("Password for", &typed);
    let (status, shown) = asked.end();
    assert_eq!(status, Some(0), "{shown}");
    assert!(!shown.contains(SECRET), "{shown}");

    let mut asked = AtATerminal::start(&dir, &render);
    for _ in 0..3 {
        asked.answer("Password for", "wrong\n");
    }
    let (status, shown) = asked.end();
    assert_eq!(status, Some(8), "{shown}");
    assert_eq!(shown.matches("Password for").count(), 3, "{shown}");

    let mut asked = AtATerminal::start(&dir, &render);
    asked.answer("Password for", "wro\u{3}");
    let (status, shown) = asked.end();
    assert_eq!(status, Some(8), "{shown}");
}
