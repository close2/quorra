//! Which refusal sites still read "not built yet", and how many documents reach each.
//!
//! ```sh
//! cargo run --release -p pdf-archive-convert --example archive_unbuilt -- <dir>... [--who <site>]...
//! ```
//!
//! `--who <site>`, which may repeat, names after the table every document failing that site at
//! each target: the witnesses a round building the site's remedy renders before and after.
//!
//! `quorra-transform archive --remedy-sites` lists every site a configuration may answer and says
//! which have no remedy built; it needs no document, which is its point. This adds the second
//! denominator `CLAUDE.md` asks work to be chosen from: over the documents under each directory
//! given, how many fail each such site's requirement for each of the six targets. A site no
//! document reaches is still owed — the count ranks the work, it does not excuse any of it.
//!
//! **The predicate is the listing's own**, [`Site::is_a_gap`], the one its "N of M sites not built
//! yet" trailer counts: no answer is built there, the photograph and a profile's own key included,
//! and the table's refusal is not the fence or a target no file can conform to.
//!
//! **The count is of documents the validator reports failing the requirement**: how many reach the
//! site, which ranks the work. It is not how many the converter refuses there — a document can
//! fail a gap's requirement and still be refused earlier, or answered by a route taken before the
//! table — and that second count is the converter's own, which `tests/archive_corpus.rs`'s
//! `the_shipped_profiles_*` sweeps take by converting each document under each profile and
//! tallying the refusals by site.

#![expect(
    clippy::print_stdout,
    reason = "an example whose whole product is a table a person reads"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use pdf_archive::Target;
use pdf_archive_convert::{Site, Standing, census, sites};
use pdf_syntax::{Document, FileBytes, Limits};

/// Every `.pdf` under `directory`, symbolic links followed, each directory entered once.
///
/// A link may name a directory the walk is already inside — a checkout of the veraPDF corpus has
/// held one naming its own root — and following it again would count every document once more
/// for each time the system resolves the loop, so a directory is known by its canonical path.
fn documents(directory: &Path, entered: &mut BTreeSet<PathBuf>, out: &mut Vec<PathBuf>) {
    let Ok(canonical) = std::fs::canonicalize(directory) else {
        return;
    };
    if !entered.insert(canonical) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            documents(&path, entered, out);
        } else if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
        {
            out.push(path);
        }
    }
}

fn main() {
    let mut paths = Vec::new();
    let mut entered = BTreeSet::new();
    let mut who: Vec<String> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--who" {
            who.extend(args.next());
        } else {
            documents(Path::new(&arg), &mut entered, &mut paths);
        }
    }
    paths.sort();
    // Per site `--who` names and target, the documents failing it.
    let mut witnesses: BTreeMap<(&str, String), Vec<&Path>> = BTreeMap::new();

    // Per target, the unbuilt sites and the documents failing each.
    let mut counts: BTreeMap<String, BTreeMap<&'static str, usize>> = BTreeMap::new();
    let mut opened = 0_usize;
    for path in &paths {
        let Ok(bytes) = FileBytes::on_disk(path) else {
            continue;
        };
        let Ok(document) = Document::open_with_limits(bytes, Limits::DEFAULT) else {
            continue;
        };
        opened = opened.saturating_add(1);
        for target in Target::ALL {
            let wanted: Vec<&'static str> = sites(target)
                .into_iter()
                .filter(Site::is_a_gap)
                .map(|site| site.requirement)
                .collect();
            let report = pdf_archive::check(&document, target);
            let row = counts.entry(target.to_string()).or_default();
            for requirement in &wanted {
                row.entry(requirement).or_default();
            }
            for failed in report.failures() {
                if let Some(seen) = row.get_mut(failed.id) {
                    *seen = seen.saturating_add(1);
                }
                if who.iter().any(|site| site == failed.id) {
                    witnesses
                        .entry((failed.id, target.to_string()))
                        .or_default()
                        .push(path);
                }
            }
        }
    }

    println!("{opened} of {} documents opened", paths.len());
    for target in Target::ALL {
        let Some(row) = counts.get(&target.to_string()) else {
            continue;
        };
        // Which kind of refusal each site is, because the four are different facts: the fence,
        // no conforming file for this target, the caller's own choice, and a gap named as one.
        let kinds: BTreeMap<&str, &str> = census(target)
            .map(|(requirement, standing)| {
                let kind = match standing {
                    Standing::Refused(because) => because.word(),
                    other => other.word(),
                };
                (requirement.id, kind)
            })
            .collect();
        let mut ranked: Vec<(&&str, &usize)> = row.iter().collect();
        ranked.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        println!("\n{target}: {} unbuilt site(s)", ranked.len());
        for (requirement, documents) in ranked {
            let kind = kinds.get(requirement).copied().unwrap_or("-");
            println!("  {documents:>5}  {kind:<16} {requirement}");
        }
    }
    for ((site, target), paths) in &witnesses {
        println!("\n{site} at {target}: {} document(s)", paths.len());
        for path in paths {
            println!("  {}", path.display());
        }
    }
}
