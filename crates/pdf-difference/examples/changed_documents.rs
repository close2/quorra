//! Writes the documents the tests change after they were signed, for a window or a fuzzer to open.
//!
//! `cargo run -p pdf-difference --example changed_documents -- <directory>`, which says of each what
//! was done to it.
#![expect(
    clippy::print_stdout,
    clippy::expect_used,
    reason = "a tool at a terminal, whose failure is its message"
)]

#[path = "../tests/support/changed_documents.rs"]
mod changed_documents;

use std::path::PathBuf;

use changed_documents::{CHANGED_LINE, beyond_the_trial, changed, looking_signed};

fn main() {
    let directory = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("name the directory to write them into"),
    );
    std::fs::create_dir_all(&directory).expect("the directory can be made");
    let every = changed()
        .into_iter()
        .chain(looking_signed())
        .chain(beyond_the_trial());
    for sample in every {
        let path = directory.join(sample.name).with_extension("pdf");
        std::fs::write(path, &sample.bytes).expect("the directory can be written to");
        println!("{}: {}", sample.name, sample.how);
    }
    let (page, line) = CHANGED_LINE;
    println!("(in 32, page {page} and line {line}, both counted from nought)");
}
