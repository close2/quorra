//! What finding every object number a file names costs, beside opening the file.
//!
//! [`pdf_syntax::Document::next_object_number_searched`] reads the file once for the references it
//! holds; [`pdf_syntax::Document::next_object_number`] leaves that out for a long file whose
//! table is sound (ADR 10334). This prints the milliseconds of each, the best of three, each on a
//! document opened for it, and the two numbers where they differ.
//!
//! ```sh
//! cargo run --release -p pdf-syntax --example named_number_cost -- <file>…
//! ```

#![expect(
    clippy::print_stdout,
    reason = "an example whose entire output is a measurement"
)]

use std::time::Instant;

use pdf_syntax::Document;

fn main() {
    println!("bytes\tobjects\topen ms\tsearch ms\tnumber\tsearched\tfile");
    for path in std::env::args().skip(1) {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let length = bytes.len();
        let mut best: Option<(f64, f64, u32, u32, usize)> = None;
        for _ in 0..3 {
            let start = Instant::now();
            let Ok(document) = Document::open(bytes.clone()) else {
                break;
            };
            let opened = start.elapsed().as_secs_f64() * 1000.0;
            // The search is asked first, because a document keeps what it found.
            let start = Instant::now();
            let searched = document.next_object_number_searched();
            let took = start.elapsed().as_secs_f64() * 1000.0;
            let number = document.next_object_number();
            if best.as_ref().is_none_or(|best| took < best.1) {
                best = Some((opened, took, number, searched, document.xref().len()));
            }
        }
        if let Some((opened, took, number, searched, objects)) = best {
            println!("{length}\t{objects}\t{opened:.1}\t{took:.2}\t{number}\t{searched}\t{path}");
        }
    }
}
