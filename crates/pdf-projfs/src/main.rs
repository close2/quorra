//! `quorrafs-projected <document.pdf> <root>`: a document as a folder on Windows (ADR 5477).
//!
//! `quorrafs-projected --install`, once, as an administrator, turns on Windows' optional feature
//! the projection stands on (ADR 6790); a Windows without it is refused at the first run with that
//! step and the PowerShell line that does the same.
//!
//! The root must not exist; the program makes it, projects the document's tree into it, and when
//! its standard input ends — Enter, or the end of a pipe — stops and removes it, placeholders and
//! hydrated files with it, so that no answer outlives the projection that gave it. A run killed
//! before that leaves the root behind, and the next run over it is refused until it is removed.
//!
//! Every question about the document is asked of a confined worker started under
//! `Profile::Interpreter` (RFC 0003 section 6, ADR 5389): there is no flag for whether it is
//! confined.

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use pdf_projfs::Projected;
use pdf_vfs::{ConfinedWorkers, FileBacking, Vfs, untrusted};
use windows_projection::{Projection, ProjectionError};

mod install;

/// How often the document's generation is asked, as the FUSE face's invalidation thread asks.
const POLL: Duration = Duration::from_secs(1);

fn main() -> std::process::ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    let (Some(document), root, None) = (arguments.next(), arguments.next(), arguments.next())
    else {
        return usage();
    };
    let Some(root) = root else {
        if document == "--install" {
            return std::process::ExitCode::from(install::install());
        }
        return usage();
    };
    match run(&PathBuf::from(document), &PathBuf::from(root)) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("quorrafs-projected: {}", untrusted::lines(why.as_bytes()));
            std::process::ExitCode::FAILURE
        }
    }
}

fn usage() -> std::process::ExitCode {
    eprintln!(
        "usage: quorrafs-projected <document.pdf> <root>\n       quorrafs-projected --install"
    );
    std::process::ExitCode::from(2)
}

/// A projection's error in words, a missing Projected File System with this program's own step
/// for it beside Windows' (ADR 6790).
fn refused(error: &ProjectionError) -> String {
    match error {
        ProjectionError::Unavailable => format!(
            "{error}; `quorrafs-projected --install`, run once as an administrator, does the same"
        ),
        ProjectionError::Call { .. } | ProjectionError::Root { .. } => error.to_string(),
    }
}

fn run(document: &std::path::Path, root: &std::path::Path) -> Result<(), String> {
    if !document.is_file() {
        return Err(format!("{} is not a file", document.display()));
    }
    windows_projection::available().map_err(|why| refused(&why))?;
    // The document's name is whoever's who made the file, and it stands before every line the
    // provider logs, which makes the rest of the line safe (ADR 10413).
    let named = untrusted::said(&document.display().to_string(), untrusted::SENTENCE_BYTES);
    let vfs = Vfs::new(
        Box::new(FileBacking::new(document.to_path_buf())),
        Box::new(ConfinedWorkers::default()),
        pdf_vfs::Config::default(),
    );
    for shortfall in vfs.shortfalls() {
        eprintln!(
            "quorrafs-projected: not done: {}: {}",
            shortfall.pattern, shortfall.detail
        );
    }
    let face = Arc::new(Projected::new(
        vfs,
        Box::new(move |sentence: &str| eprintln!("quorrafs-projected: {named}: {sentence}")),
    ));
    let projection = Arc::new(
        Projection::start(
            root,
            Arc::clone(&face) as Arc<dyn windows_projection::Provider>,
        )
        .map_err(|why| refused(&why))?,
    );
    eprintln!(
        "quorrafs-projected: {} is projected; press Enter to stop",
        root.display()
    );

    // RFC 0003 section 5.4's separate task: a generation that moved is forgotten by name.
    let stop = Arc::new(AtomicBool::new(false));
    let watcher = {
        let (face, projection, stop) = (
            Arc::clone(&face),
            Arc::clone(&projection),
            Arc::clone(&stop),
        );
        std::thread::Builder::new()
            .name(String::from("quorrafs-forget"))
            .spawn(move || {
                let mut seen = face.generation();
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(POLL);
                    let now = face.generation();
                    if now != seen {
                        if let Err(why) = face.forget_all(&projection) {
                            eprintln!(
                                "quorrafs-projected: {}",
                                untrusted::lines(why.to_string().as_bytes())
                            );
                        }
                        seen = now;
                    }
                }
            })
            .map_err(|why| format!("the watching thread could not be started: {why}"))?
    };

    let mut line = String::new();
    let waited = std::io::stdin().read_line(&mut line);
    stop.store(true, Ordering::Relaxed);
    let _ = watcher.join();
    // Emptied while the provider still runs: once it stops, Windows refuses to delete a
    // placeholder, and the root could not go.
    let forgotten = face.clear(root, &projection);
    // The last holder: the watcher has been joined, so this drop is the one that stops it.
    drop(projection);
    forgotten.map_err(|why| why.to_string())?;
    std::fs::remove_dir_all(root)
        .map_err(|why| format!("{} could not be removed: {why}", root.display()))?;
    waited
        .map(|_| ())
        .map_err(|why| format!("standard input could not be read: {why}"))
}

#[cfg(test)]
mod tests {
    use windows_projection::ProjectionError;

    /// The first run's refusal on a Windows without the feature names the feature, Windows' own
    /// line and this program's step (A2160).
    #[test]
    fn the_first_run_refusal_names_both_ways_to_turn_the_feature_on() {
        let said = super::refused(&ProjectionError::Unavailable);
        assert!(said.contains("Client-ProjFS"), "{said}");
        assert!(said.contains(super::install::POWERSHELL), "{said}");
        assert!(said.contains("quorrafs-projected --install"), "{said}");
    }
}
