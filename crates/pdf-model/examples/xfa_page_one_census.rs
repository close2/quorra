//! What a generated page one says of itself, for every `/NeedsRendering` document a corpus holds,
//! and which constructions hold the most of them back: the census ADR 4294's switch waits on, and
//! the ranking of the next slices (`doc/todo/78` section 5).
//!
//! ```sh
//! cargo build --release -p pdf-model --example xfa_page_one_census
//! find doc/pdf.js doc/veraPDF-corpus doc/corpora -name '*.pdf' \
//!     | <target>/release/examples/xfa_page_one_census
//! ```
//!
//! **The sandbox worker is found before the first document is read, or the census does not run.**
//! An XFA image is decoded by `pdf-sandbox-worker` exactly as the viewer decodes it (principle 3:
//! no decoder outside the sandbox), and a census run without the worker beside it counts every
//! JPEG as undecoded — a row that measures the harness rather than the layout, and one that holds
//! back every document with a photograph. The worker is looked for where the decoder looks:
//! `$PDF_SANDBOX_WORKER`, then [`pdf_sandbox::beside::program`]'s places beside this example, so
//! the sandbox package's programs are built in the same profile as the census first.
//!
//! Paths are read one per line from standard input. A document whose catalog does not state
//! ISO 32000-2 Table 29's `/NeedsRendering` true is skipped. For each other one,
//! [`pdf_model::xfa::generated::page_one`] runs and one line is printed with what
//! [`pdf_model::xfa::generated::switch::shown`] decides — `generated`, `producer`, or why no page
//! was generated — followed by one indented line for each thing it said: each construction the
//! layout declined, by object and by name; each font no face loaded for; each character a face had
//! no code for, counted by face; each typeface `/DR` did not supply; each image or barcode not
//! painted; each layout warning. The ranking that ends the output counts, for each construction
//! that holds a page back, the documents it holds back and the times it is said, most first.

#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "an example whose entire output is a census"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::BufRead as _;

use pdf_model::xfa::generated::switch::{Scripts, Shown, shown};
use pdf_model::xfa::generated::{Generated, page_one};
use pdf_model::xfa::stated;
use pdf_syntax::{Document, FileBytes};

/// Each construction that holds a page back: the documents it holds back, and how often it is
/// said in them.
#[derive(Default)]
struct Holding(BTreeMap<String, (BTreeSet<String>, usize)>);

impl Holding {
    fn hold(&mut self, construction: String, path: &str) {
        let (documents, said) = self.0.entry(construction).or_default();
        documents.insert(path.to_owned());
        *said = said.saturating_add(1);
    }
}

/// The worker program the sandbox's decoder will start, found by the same two steps it takes:
/// the variable a deployment sets, then the places beside this executable.
fn worker_beside() -> Result<std::path::PathBuf, String> {
    if let Some(named) = std::env::var_os(pdf_sandbox::WORKER_PATH_VARIABLE) {
        return Ok(named.into());
    }
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    pdf_sandbox::beside::program(&executable, &pdf_sandbox::worker_file_name()).ok_or_else(|| {
        format!(
            "the sandbox worker `{}` is not beside {} — build the sandbox package's programs in \
             this example's profile, or name the worker with ${}; without it every JPEG would be \
             counted undecoded",
            pdf_sandbox::worker_file_name(),
            executable.display(),
            pdf_sandbox::WORKER_PATH_VARIABLE
        )
    })
}

fn main() {
    if std::env::args().len() > 1 {
        eprintln!("usage: xfa_page_one_census < paths");
        std::process::exit(2);
    }
    if let Err(missing) = worker_beside() {
        eprintln!("xfa_page_one_census: {missing}");
        std::process::exit(2);
    }
    let mut holding = Holding::default();
    let mut flagged = 0_usize;
    let mut whole = 0_usize;
    for path in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(bytes) = FileBytes::on_disk(std::path::Path::new(&path)) else {
            continue;
        };
        let Ok(document) = Document::open(bytes) else {
            continue;
        };
        if !stated(&document).is_some_and(|entries| entries.needs_rendering) {
            continue;
        }
        flagged = flagged.saturating_add(1);
        let generated = match page_one(&document) {
            None => {
                println!("{path}\tno XFA resource");
                holding.hold("no XFA resource".to_owned(), &path);
                continue;
            }
            Some(Err(error)) => {
                println!("{path}\tnot generated: {error}");
                holding.hold(format!("not generated: {error}"), &path);
                continue;
            }
            Some(Ok(generated)) => generated,
        };
        match shown(&generated, Scripts::Withheld) {
            Shown::Generated { .. } => {
                whole = whole.saturating_add(1);
                println!(
                    "{path}\tgenerated\t{} commands",
                    generated.list.commands().len()
                );
            }
            Shown::Producer(held) => {
                println!("{path}\tproducer");
                for remark in held.declined {
                    println!("\tdeclined\t{}\t{}", remark.object, remark.what);
                    holding.hold(format!("declined: {}", remark.what), &path);
                }
                for undrawn in held.undrawn {
                    println!("\tundrawn\t{}\t{}", undrawn.font.typeface, undrawn.refusal);
                    holding.hold("undrawn: a font no face loaded for".to_owned(), &path);
                }
                let mut unset: BTreeMap<&str, BTreeSet<char>> = BTreeMap::new();
                for character in held.unset {
                    unset
                        .entry(character.font.typeface.as_str())
                        .or_default()
                        .insert(character.character);
                }
                for (typeface, characters) in &unset {
                    let listed = characters
                        .iter()
                        .fold(String::new(), |mut listed, character| {
                            // not a repair: writing to a String cannot fail.
                            let _ = write!(listed, " U+{:04X}", u32::from(*character));
                            listed
                        });
                    println!("\tunset\t{typeface}\t{}:{listed}", characters.len());
                    holding.hold(
                        "unset: a character a face has no code for".to_owned(),
                        &path,
                    );
                }
                for unpainted in held.unpainted {
                    println!("\tunpainted\t{}", unpainted.refusal);
                    holding.hold(format!("unpainted: {}", unpainted.refusal), &path);
                }
                for scripted in held.scripted {
                    println!("\tscripted\t{}\t{}", scripted.container, scripted.activity);
                    holding.hold(
                        "scripted: a withheld script that sets a presence".to_owned(),
                        &path,
                    );
                }
            }
        }
        said_beside(&generated);
    }
    let mut ranked: Vec<(usize, usize, &String)> = holding
        .0
        .iter()
        .map(|(construction, (documents, said))| (documents.len(), *said, construction))
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then_with(|| a.2.cmp(b.2)));
    println!("== documents each construction holds back, then the times it is said ==");
    for (documents, said, construction) in ranked {
        println!("{documents}\t{said}\t{construction}");
    }
    eprintln!("{flagged} document(s) state /NeedsRendering, {whole} generated whole");
}

/// What a document's page one says whether or not it is generated: the faces that stood in, what
/// the layout warned of and the repairs its images' decoding made.
fn said_beside(generated: &Generated) {
    for unsupplied in &generated.unsupplied {
        println!(
            "\tunsupplied\t{}\t{:?}",
            unsupplied.font.typeface, unsupplied.source
        );
    }
    for remark in &generated.warned {
        println!("\twarned\t{}\t{}", remark.object, remark.what);
    }
    for class in &generated.repaired {
        println!("\trepaired\t{}", class.name);
    }
}
