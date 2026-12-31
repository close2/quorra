//! Which files hold no signature and have a page that looks signed: what ADR 11107's point 8 has read by
//! eye before a window says so unasked.
//!
//! ```text
//! find FOLDER -name '*.pdf' -print0 | xargs -0 -n 20 -P 8 timeout 300 \
//!     cargo run --release -p viewer-core --example looks_signed_census --
//! ```
//!
//! A line for each such file, `told`, with the first page that looks so, counted from one, and what is there;
//! and a line at the end, `read`, with how many files of those named were opened. The first
//! `PAGES` pages of each are turned to, as a person who reads would, since only a page that was on the
//! screen is looked through.

#![expect(
    clippy::print_stdout,
    reason = "an instrument that prints what it counted"
)]

use viewer_core::{Command, DocumentId, Event, Marked, PageTarget, Viewer};

/// How many pages of a file are turned to.
const PAGES: usize = 20;
const DOCUMENT: DocumentId = DocumentId(1);

/// What a window would do with a file.
enum Found {
    /// It does not open.
    Unread,
    /// Nothing is to be told: somebody signed, or no page looks so.
    Nothing,
    /// The first page that looks signed where nobody signed, and what is there.
    Told(usize, String),
}

/// What a window would do with `bytes`.
fn looks_signed(bytes: Vec<u8>) -> Found {
    let mut viewer = Viewer::new(900, 1200, 1.0);
    let mut pages = 0;
    for event in viewer.handle(Command::Open {
        id: DOCUMENT,
        bytes: bytes.into(),
        password: None,
        fragment: None,
    }) {
        if let Event::Opened { pages: of, .. } = event {
            pages = of;
        }
    }
    if pages == 0 {
        return Found::Unread;
    }
    viewer.handle(Command::Report).for_each(drop);
    let signed = viewer
        .facts(DOCUMENT)
        .and_then(|facts| facts.signatures)
        .is_some_and(|signed| !signed.is_empty());
    if signed {
        return Found::Nothing;
    }
    for page in 0..pages.min(PAGES) {
        viewer
            .handle(Command::GoTo(PageTarget::Index(page)))
            .for_each(drop);
        let found = viewer.signature_marks().into_iter().find_map(|mark| {
            let Marked::LooksSigned(looks) = mark.what else {
                return None;
            };
            Some(Found::Told(
                mark.page?.saturating_add(1),
                format!("{looks:?}"),
            ))
        });
        if let Some(found) = found {
            return found;
        }
    }
    Found::Nothing
}

fn main() {
    let mut read = 0_usize;
    for path in std::env::args_os().skip(1) {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        match looks_signed(bytes) {
            Found::Unread => continue,
            Found::Nothing => {}
            Found::Told(page, what) => {
                println!("told\t{}\t{page}\t{what}", path.to_string_lossy());
            }
        }
        read = read.saturating_add(1);
    }
    println!("read\t{read}");
}
