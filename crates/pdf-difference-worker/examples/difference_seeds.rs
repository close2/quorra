//! Writes the seeds of the `difference_wire` fuzz target into a directory: for each of
//! `pdf-difference`'s small documents the frame that hands it over, the survey it comes to and what its
//! first page shows, each behind the byte that selects its reader.
//!
//! ```text
//! cargo run -p pdf-difference-worker --example difference_seeds -- <directory>
//! ```
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a tool for one hand: it stops where it cannot write"
)]

#[path = "../../pdf-difference/tests/support/changed_documents.rs"]
#[expect(
    dead_code,
    reason = "the documents are another crate's test support, and the unsigned ones are no seed"
)]
mod changed_documents;

use pdf_difference::{Baselines, Budget, Survey, wire as found};
use pdf_difference_worker::wire::{Held, Opening, encode_look, encode_open};
use pdf_syntax::Document;

/// The longest document that is a seed.
const LONGEST: usize = 64 << 10;

fn main() {
    let into = std::path::PathBuf::from(std::env::args_os().nth(1).expect("a directory"));
    std::fs::create_dir_all(&into).unwrap();
    let write = |name: String, reader: u8, bytes: &[u8]| {
        std::fs::write(into.join(name), [&[reader], bytes].concat()).unwrap();
    };
    write("look".to_owned(), 1, &encode_look(733));
    let opening = Opening {
        document: Held::OnDisk(1 << 20),
        password: "secret",
    };
    write("on-disk".to_owned(), 0, &encode_open(opening));
    let samples = changed_documents::changed()
        .into_iter()
        .chain(changed_documents::beyond_the_trial())
        .filter(|sample| sample.bytes.len() <= LONGEST);
    for sample in samples {
        let name = sample.name;
        let opening = Opening {
            document: Held::Bytes(&sample.bytes),
            password: "",
        };
        write(format!("{name}-open"), 0, &encode_open(opening));
        let document = Document::open(sample.bytes.as_slice()).unwrap();
        let budget = Budget::default();
        let baselines = Baselines::of(&document, &budget);
        let survey = found::survey(&Survey::of(&baselines));
        write(format!("{name}-survey"), 2, &survey);
        let seen = found::seen(&baselines.look(&document, 0, &budget));
        write(format!("{name}-seen"), 3, &seen);
        let length = u16::try_from(survey.len()).unwrap().to_be_bytes();
        write(
            format!("{name}-both"),
            4,
            &[&length[..], &survey, &seen].concat(),
        );
    }
}
