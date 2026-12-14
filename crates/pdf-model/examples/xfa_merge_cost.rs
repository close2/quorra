//! What XFA 3.3's merge would add to page one of a dynamic form, beside what page one costs
//! today (`doc/todo/78` section 6, ADRs 3918 and 4099).
//!
//! The processing model puts the whole merge before the first page (XFA 3.3 pages 181 and 288),
//! so before any layout is written the merge is priced against the page one this program shows
//! now for the same document: the producer's own page, opened and interpreted into a display
//! list. Rasterising it is left out of both columns — the merge adds nothing to it, and the
//! device's share of page one is the launch gate's to measure.
//!
//! ```sh
//! cargo build --release -p pdf-model --example xfa_merge_cost
//! <target>/release/examples/xfa_merge_cost < paths            # one line a document
//! <target>/release/examples/xfa_merge_cost --only merge < one  # one stage, for /usr/bin/time
//! ```
//!
//! Each line: the path, the file's read (`std::fs::read`, cold where the caller dropped the
//! file's pages first, as the launch gate does with `dd oflag=nocache`), the open, today's page one (page tree to page one and its
//! interpretation), the merge (the resource's packets decoded and parsed, the template read, the
//! data merged), the merge alone over what `Resource::read` read (only without `--only`, and only
//! where the resource has a `datasets` packet), all in milliseconds; the anonymous high-water in
//! KiB above what the process had allocated before the read, the launch gate's unit (ADRs 0910,
//! 4055), and its whole `VmHWM` beside it, unbanded; then the Form DOM's nodes, its bound nodes, whether the merge was empty, its
//! `initialize` scripts not run, and the constructions it declined. `--only` runs one stage after
//! the open so that a process's peak memory is that stage's.

#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "an example whose entire output is a measurement"
)]

use std::io::BufRead as _;
use std::time::Instant;

use pdf_syntax::Document;

/// One `key:` of a `/proc/self` file, in KiB; `None` where `/proc` does not say.
fn proc_kib(file: &str, key: &str) -> Option<u64> {
    std::fs::read_to_string(format!("/proc/self/{file}"))
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix(key))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// What this process has allocated, its `Anonymous:` pages, read from the page tables rather
/// than the per-processor counters `VmHWM` reads (ADR 4055 section 2).
fn anonymous_kib() -> Option<u64> {
    proc_kib("smaps_rollup", "Anonymous:")
}

/// The anonymous high-water above `before`, in KiB, and the whole `VmHWM` beside it: the high-water
/// less the resident pages of mapped files (`Rss` less `Anonymous`), which is the launch gate's
/// `anonymous_high_water_mib` (ADR 0910), less what was allocated before the stage began, as its
/// open child's figure is (ADR 4055). `-` where `/proc` does not say.
fn high_water_kib(before: Option<u64>) -> (String, String) {
    let peak = proc_kib("status", "VmHWM:");
    let mapped = proc_kib("smaps_rollup", "Rss:")
        .zip(anonymous_kib())
        .map(|(rss, anonymous)| rss.saturating_sub(anonymous));
    let above = peak
        .zip(mapped)
        .zip(before)
        .map(|((peak, mapped), before)| peak.saturating_sub(mapped).saturating_sub(before));
    let text = |kib: Option<u64>| kib.map_or_else(|| "-".to_owned(), |kib| kib.to_string());
    (text(above), text(peak))
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let mut only: Option<String> = None;
    while let Some(argument) = arguments.next() {
        if argument == "--only" {
            only = arguments.next();
        } else {
            eprintln!("usage: xfa_merge_cost [--only open|page|merge] < paths");
            std::process::exit(2);
        }
    }
    for path in std::io::stdin().lock().lines().map_while(Result::ok) {
        let before = anonymous_kib();
        let reading = Instant::now();
        let Ok(bytes) = std::fs::read(&path) else {
            println!("{path}\tunreadable");
            continue;
        };
        let read_time = reading.elapsed();
        let began = Instant::now();
        let Ok(document) = Document::open(bytes) else {
            println!("{path}\tunopened");
            continue;
        };
        let open = began.elapsed();
        let page =
            (only.as_deref() != Some("merge") && only.as_deref() != Some("open")).then(|| {
                let began = Instant::now();
                let page = pdf_model::Pages::new(&document).get(0);
                let list = page.map(|page| pdf_model::interpret(&document, &page));
                std::hint::black_box(&list);
                began.elapsed()
            });
        let merge =
            (only.as_deref() != Some("page") && only.as_deref() != Some("open")).then(|| {
                let began = Instant::now();
                let merged = pdf_model::xfa::merged(&document);
                (began.elapsed(), merged)
            });
        // `Resource::read` decodes and parses the same packets and reads the same template, and
        // stops before the merge; the merge over what it read is then timed alone.
        let own = only.is_none().then(|| {
            let resource = pdf_model::xfa::Resource::read(&document)?.ok()?;
            let began = Instant::now();
            std::hint::black_box(pdf_model::xfa::FormDom::merge(
                &resource.template,
                Some(&resource.datasets),
                &pdf_model::xfa::MergeOptions::default(),
            ))
            .ok()?;
            Some(began.elapsed())
        });
        let read = own.flatten();
        let ms = |d: Option<std::time::Duration>| {
            d.map_or_else(
                || "-".to_owned(),
                |d| format!("{:.2}", d.as_secs_f64() * 1e3),
            )
        };
        let (merge_time, summary) = match merge {
            None => (None, "-".to_owned()),
            Some((time, None)) => (Some(time), "no-resource".to_owned()),
            Some((time, Some(Err(error)))) => (Some(time), format!("refused: {error}")),
            Some((time, Some(Ok(form)))) => {
                let declined: Vec<String> = form
                    .declined()
                    .iter()
                    .map(|d| format!("{}: {}", d.container, d.reason))
                    .collect();
                (
                    Some(time),
                    format!(
                        "{}\t{}\t{}\t{}\t{}",
                        form.len(),
                        form.bound(),
                        form.is_empty_merge(),
                        form.unrun_initializers(),
                        declined.join(" | ")
                    ),
                )
            }
        };
        let (anonymous, peak) = high_water_kib(before);
        println!(
            "{path}\t{}\t{}\t{}\t{}\t{}\t{anonymous}\t{peak}\t{summary}",
            ms(Some(read_time)),
            ms(Some(open)),
            ms(page),
            ms(merge_time),
            ms(read),
        );
    }
}
