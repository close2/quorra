//! What reading a skipped form costs a page, over a corpus: the instrument behind ADR 7286's price.
//!
//! ```sh
//! cargo run --release -p pdf-model --example skipped_form_cost -- \
//!   $(find doc/pdf.js/test/pdfs -maxdepth 1 -name '*.pdf') \
//!   $(find -L doc/corpora -name '*.pdf') doc/*.pdf
//! ```
//!
//! The walk runs only where a tagged page skips an object whole, so only such a page can cost
//! anything: every other page takes the path it took before. This interprets every page of every
//! document with a structure tree once, names the pages whose `hidden_objects` is not empty, and
//! times each of those as the least of five interpretations. The same source compiled before the
//! walk existed times the same pages, and the difference of the two is the walk's price; the
//! counts printed beside it say how many pages could pay it at all.
#![expect(
    clippy::print_stdout,
    clippy::arithmetic_side_effects,
    reason = "a measuring binary whose output is its purpose; its counters are over a corpus far \
              below what a usize counts"
)]

use std::time::{Duration, Instant};

use pdf_model::Pages;
use pdf_model::content::interpret;
use pdf_model::structure::Tree;
use pdf_syntax::Document;

/// How many interpretations a page that skipped something is timed over; the least is kept.
const RUNS: usize = 5;

fn main() {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    let mut tagged_documents = 0usize;
    let mut tagged_pages = 0usize;
    let mut skipping_pages = 0usize;
    let mut total = Duration::ZERO;
    for path in &paths {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Ok(document) = Document::open(bytes) else {
            continue;
        };
        if Tree::of(&document).is_none() {
            continue;
        }
        tagged_documents += 1;
        let pages = Pages::new(&document);
        for index in 0..pages.len() {
            let Some(page) = pages.get(index) else {
                continue;
            };
            tagged_pages += 1;
            let hidden = interpret(&document, &page).hidden_objects.len();
            if hidden == 0 {
                continue;
            }
            skipping_pages += 1;
            let least = (0..RUNS)
                .map(|_| {
                    let started = Instant::now();
                    let interpretation = interpret(&document, &page);
                    let spent = started.elapsed();
                    drop(interpretation);
                    spent
                })
                .min()
                .unwrap_or_default();
            total += least;
            println!(
                "{path} page {}: {hidden} hidden object(s), {:.3} ms",
                index + 1,
                least.as_secs_f64() * 1000.0
            );
        }
    }
    println!(
        "{} path(s), {tagged_documents} with a structure tree, {tagged_pages} tagged page(s), \
         {skipping_pages} skipping an object whole, {:.3} ms over those (least of {RUNS} each)",
        paths.len(),
        total.as_secs_f64() * 1000.0
    );
}
