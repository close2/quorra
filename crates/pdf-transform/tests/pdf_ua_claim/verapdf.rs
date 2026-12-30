//! veraPDF asked about many files, under a bound of time.
//!
//! veraPDF's JVMs have stood still for hours over files they read in seconds the next time. A walk
//! that waits for one without a bound never ends, and a walk that takes no answer for an answer
//! passes over files nobody checked. So each process has a time to answer in, a second try, and
//! after that the walk fails by name (ADR 11306).

use std::collections::BTreeMap;
use std::io::{ErrorKind, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// How many files one process is given: its start costs seconds, and a command line has a length.
const CHUNK: usize = 200;

/// How long one process may take over its files. Two hundred take a minute or two, and the
/// machine's other lanes can make that several times longer.
const LIMIT: Duration = Duration::from_mins(15);

/// How often a process that is still running is looked at.
const LOOK: Duration = Duration::from_millis(50);

/// What veraPDF said of each file it was given: the identifiers of the rules it failed, empty
/// where it passed the file.
pub(crate) type Answers = BTreeMap<PathBuf, Vec<String>>;

/// What veraPDF said of `files` at `flavour`. A file absent from the answers is one it gave no
/// verdict on. `None` is veraPDF not being on this machine.
///
/// veraPDF is evidence about this tree's reading, never the definition of a part (`CLAUDE.md`
/// principle 5): where it and `pdfua::check` disagree, the clause decides, and the verdict is
/// written beside the gate.
pub(crate) fn verapdf(flavour: &str, files: &[PathBuf]) -> Option<Answers> {
    asked(Path::new("verapdf"), flavour, files, LIMIT)
}

/// [`verapdf`], of the program at `program` and with `limit` for each of its processes.
///
/// # Panics
///
/// Where a process stood still twice over the same files: the walk has no answer for them, and
/// must not pass as though it had.
pub(crate) fn asked(
    program: &Path,
    flavour: &str,
    files: &[PathBuf],
    limit: Duration,
) -> Option<Answers> {
    let mut answers = Answers::new();
    for chunk in files.chunks(CHUNK) {
        let mut outcome = one_process(program, flavour, chunk, limit);
        if matches!(outcome, Outcome::StoodStill) {
            println!(
                "veraPDF stood still for {} s over {} file(s) at {flavour} and was ended; asked \
                 once more",
                limit.as_secs(),
                chunk.len()
            );
            outcome = one_process(program, flavour, chunk, limit);
        }
        match outcome {
            Outcome::Said(text) => read(&text, &mut answers),
            Outcome::NotHere => return None,
            Outcome::StoodStill => panic!(
                "veraPDF stood still twice for {} s at {flavour}, so {} file(s) have no answer: \
                 {chunk:#?}",
                limit.as_secs(),
                chunk.len()
            ),
        }
    }
    Some(answers)
}

/// What came of one process.
enum Outcome {
    /// It ended by itself, and these are its words.
    Said(String),
    /// It had not ended within its time, and was ended.
    StoodStill,
    /// The program is not on this machine.
    NotHere,
}

/// One process asked about `chunk`, for `limit` at most.
fn one_process(program: &Path, flavour: &str, chunk: &[PathBuf], limit: Duration) -> Outcome {
    // Each of veraPDF's worker JVMs takes a quarter of the machine's memory as its heap ceiling
    // unless told otherwise, and four of them on the corpus's larger files passed the walk's
    // 6 GiB tree bound on their own; three of a gigabyte each leave the walk its room. The bound is
    // `JAVA_TOOL_OPTIONS`, which every JVM reads, the workers veraPDF starts included; a caller's
    // own stands.
    let java = std::env::var("JAVA_TOOL_OPTIONS").unwrap_or_else(|_| "-Xmx1g".to_owned());
    let mut command = Command::new(program);
    command
        .env("JAVA_TOOL_OPTIONS", &java)
        .args(["--flavour", flavour, "--format", "text", "--verbose"])
        .args(["--processes", "3"])
        .args(chunk)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        // A group of its own, so that the workers it starts end with it.
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) if error.kind() == ErrorKind::NotFound => return Outcome::NotHere,
        Err(error) => panic!("veraPDF did not start: {error}"),
    };
    let mut stdout = child.stdout.take().expect("its output is piped");
    // Read beside the wait: a process whose pipe is full would stand still on our account.
    let words = std::thread::spawn(move || {
        let mut words = Vec::new();
        stdout.read_to_end(&mut words).map(|_| words)
    });
    let began = Instant::now();
    // The pipe's end as well as the process's: a worker that outlives the launcher holds it.
    while !(words.is_finished() && child.try_wait().expect("a child is waited for").is_some()) {
        if began.elapsed() >= limit {
            end(&mut child);
            // The group is gone, so the pipe is closed and the reader ends.
            drop(words.join());
            return Outcome::StoodStill;
        }
        std::thread::sleep(LOOK);
    }
    let words = words
        .join()
        .expect("the reader does not panic")
        .expect("veraPDF's output is read");
    Outcome::Said(String::from_utf8_lossy(&words).into_owned())
}

/// Ends `child` and, on Unix, every process it started: they are in its group.
fn end(child: &mut Child) {
    #[cfg(unix)]
    {
        // `kill` rather than a system call of our own, which would need `unsafe` or a dependency.
        let ended = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .stderr(Stdio::null())
            .status();
        assert!(
            ended.is_ok(),
            "`kill` ends the group of {}: {ended:?}",
            child.id()
        );
    }
    // Where the group is already gone this has nothing to end, which is no failure.
    drop(child.kill());
    child.wait().expect("an ended child is waited for");
}

/// Adds what `text`, veraPDF's own `--format text`, says of each file to `answers`.
fn read(text: &str, answers: &mut Answers) {
    let mut current: Option<PathBuf> = None;
    for line in text.lines() {
        if let Some(rule) = line.strip_prefix("  FAIL ") {
            if let Some(file) = &current {
                answers
                    .entry(file.clone())
                    .or_default()
                    .push(rule.trim().to_owned());
            }
        } else if let Some(rest) = line
            .strip_prefix("PASS ")
            .or_else(|| line.strip_prefix("FAIL "))
        {
            let path = rest.rsplit_once(' ').map_or(rest, |(path, _)| path);
            let path = PathBuf::from(path);
            answers.entry(path.clone()).or_default();
            current = Some(path);
        }
    }
}

/// The files of `files` that `answers` says nothing of.
pub(crate) fn unanswered<'a>(files: &'a [PathBuf], answers: &Answers) -> Vec<&'a Path> {
    files
        .iter()
        .filter(|file| !answers.contains_key(*file))
        .map(PathBuf::as_path)
        .collect()
}
