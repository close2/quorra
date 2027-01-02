//! Which process parses the document: a confined worker by default, this one where the person
//! says so (ADR 2140, `doc/questions/A02`).
//!
//! **The worker is the default, and the in-process route is a fallback a host selects, said
//! aloud.** `--in-process` is that selection; a run that reads no document — `--help`,
//! `--remedy-sites`, or a command line this program cannot read — has nothing to confine and runs
//! here without a word, because what it prints is decided by the arguments alone.

use std::path::{Path, PathBuf};

use pdf_archive_convert::profiles::Contribution;
use pdf_transform::confined::Fences;
use pdf_transform::confined::World;
use pdf_transform::pattern::Pattern;

use super::files::Guard;
use super::here::Here;
use super::{Arguments, Exit, configuration_text, program};

/// Runs the program in the process its arguments call for, and answers with its exit status.
pub(super) fn route(given: Vec<String>) -> u8 {
    let given = super::with_the_pack_beside(given);
    let mut here = Here::default();
    let Ok(arguments) = Arguments::parse(given.clone()) else {
        return program(&mut here, given);
    };
    if reads_no_document(&arguments) {
        return program(&mut here, given);
    }
    // Here and not in the program: the worker can name no file, so the broker holds the rule
    // for both routes, and both write through these sinks.
    let read = read_files(&mut here, &arguments);
    here.guard = guard(&arguments, &read);
    here.changes = arguments
        .switch("--show-changes")
        .then(super::changes::Changes::default);
    let code = in_its_process(&mut here, &arguments, given, read);
    if let Some(changes) = here.changes.take() {
        changes.show(&mut |line| here.say(&format!("{line}\n")));
    }
    code
}

/// The run in the process its arguments call for.
fn in_its_process(
    here: &mut Here,
    arguments: &Arguments,
    given: Vec<String>,
    read: Vec<PathBuf>,
) -> u8 {
    if arguments.switch("--in-process") {
        here.say(
            "note: --in-process: this run parses the document in this process, unconfined — \
             ISO 32000-2's bytes reach the interpreter and the decoders with this process's \
             filesystem and network (ADR 2140)\n",
        );
        return program(here, given);
    }
    confined(here, arguments, &given, read)
}

/// What this run's outputs may replace (A1413): its inputs only under `--replace-input`, and
/// nothing at all where the document chooses the names — `%t` and `%l`, and the `%t` that
/// `-o <directory>/` stands for.
///
/// The inputs are every file the run reads, `read` — the list [`fences`] gives the worker — and
/// not only the documents: an attachment, a configuration or a profile named again as `-o` is
/// as much the person's file as the document is (review 2472's T04, ADR 8414).
fn guard(arguments: &Arguments, read: &[PathBuf]) -> Guard {
    let document_chooses = arguments.value(&["-o", "--output"]).is_some_and(|output| {
        output.ends_with('/')
            || output
                .parse::<Pattern>()
                .is_ok_and(|pattern| pattern.document_chooses())
    });
    Guard::new(
        read.iter().map(PathBuf::as_path),
        arguments.switch("--replace-input"),
        document_chooses,
    )
}

/// Every file the run reads, read off the person's own command line: the documents, and each flag
/// this program's grammar reads a file from.
///
/// **One list for two rules**: [`fences`] gives the worker exactly these, and [`guard`] keeps an
/// output off each of them, so a flag added here is fenced and guarded at once and the two cannot
/// name different sets (ADR 8414). A flag added to the grammar that reads a file is added here
/// too, or the worker is refused it by name — loudly, as a path the command line does not name —
/// which is the direction a mistake should fail in.
fn read_files(here: &mut Here, arguments: &Arguments) -> Vec<PathBuf> {
    let mut named: Vec<PathBuf> = arguments
        .positional
        .iter()
        .map(|spec| arguments.input(spec).0)
        .collect();
    for flag in [
        "--attach",
        "--config",
        "--output-intent-profile",
        "--password-file",
        "--encrypt-owner-file",
        "--encrypt-user-file",
        "--for",
        "--for-me",
    ] {
        named.extend(arguments.every(flag).into_iter().map(PathBuf::from));
    }
    // `-` is standard input, which no output replaces.
    named.extend(password_list(arguments).filter(|list| list != Path::new("-")));
    named.extend(
        arguments
            .every("--font")
            .into_iter()
            .filter_map(|stated| stated.split_once('='))
            .map(|(_, path)| PathBuf::from(path)),
    );
    named.extend(configured_press_file(here, arguments));
    if let Some(directory) = super::cjk_pack_directory(arguments) {
        // The directory itself too: `pack_files` asks whether it is one before reading it.
        named.push(directory.clone());
        named.extend(
            pdf_archive_convert::Collection::ALL
                .into_iter()
                .map(|collection| directory.join(collection.file())),
        );
    }
    if let Some(directory) = super::lgc_pack_directory(arguments) {
        // The directory itself too: `pack_files` asks whether it is one before reading it.
        named.push(directory.clone());
        named.extend(
            pdf_archive_convert::LgcFace::ALL
                .into_iter()
                .map(|face| directory.join(face.file())),
        );
    }
    named
}

/// What `--password-list` names: a file, or `-` for standard input.
fn password_list(arguments: &Arguments) -> Option<PathBuf> {
    arguments.value(&["--password-list"]).map(PathBuf::from)
}

/// Whether the run is decided by its arguments alone.
fn reads_no_document(arguments: &Arguments) -> bool {
    arguments.switch("--help")
        || arguments.switch("-h")
        || arguments.switch("--remedy-sites")
        || matches!(arguments.verb.as_str(), "" | "help" | "--help" | "-h")
}

/// The run in a confined worker, served from this machine through the fences the arguments draw.
///
/// The same route on every platform: off Unix the worker is started under Windows' layers for the
/// interpreter's profile, and its documents cross as their bytes, because a handle is not passed
/// (ADR 5389).
fn confined(here: &mut Here, arguments: &Arguments, given: &[String], read: Vec<PathBuf>) -> u8 {
    use pdf_transform::confined::{IDENTITY, WORKER_PATH_VARIABLE, WORKER_PROGRAM};

    let worker =
        match confined_transport::program_beside_executable(WORKER_PROGRAM, WORKER_PATH_VARIABLE) {
            Ok(worker) => worker,
            Err(missing) => {
                here.say(&format!(
                "error: the confined worker `{WORKER_PROGRAM}` {missing} — build it with `cargo \
                 build -p quorra-transform --bins`, name it with ${WORKER_PATH_VARIABLE}, or run \
                 with --in-process, which parses the document in this process, unconfined\n"
            ));
                return Exit::CouldNotRun.code();
            }
        };
    let fences = fences(here, arguments, read);
    let mut host = match confined_transport::Host::start_under(
        &worker,
        &IDENTITY,
        pdf_sandbox::lockdown::Profile::Interpreter,
        &confined_transport::Canceller::new(),
    ) {
        Ok(host) => host,
        Err(error) => {
            here.say(&format!("error: {error}\n"));
            return Exit::CouldNotRun.code();
        }
    };
    // The faces a document names and does not embed come from this machine through the
    // transport's port, as `pdf-vfs`'s worker's do: the worker can name no path, and what it
    // gains is a descriptor this process opened for a description it sent (ADR 0880).
    host.offer(Box::new(|request| {
        pdf_font::provider::open_a_face(request)
            .map(|(identity, content)| confined_transport::Provided { identity, content })
    }));
    let confinement = host.confinement();
    if !confinement.is_enforced() {
        here.say(&format!(
            "note: the confined worker is not confined on this machine — {confinement:?} — so the \
             document is parsed with this user's filesystem and network after all\n"
        ));
    }
    match pdf_transform::confined::serve(&mut host, here, &fences, given) {
        Ok(code) => code,
        Err(stopped) => {
            here.say(&format!("error: {stopped}\n"));
            Exit::CouldNotRun.code()
        }
    }
}

/// What a worker may be given, read off the person's own command line: the files [`read_files`]
/// names, the descriptors, the outputs, and the tools the configuration names.
fn fences(here: &mut Here, arguments: &Arguments, named: Vec<PathBuf>) -> Fences {
    let descriptors = ["--password-fd", "--encrypt-owner-fd", "--encrypt-user-fd"]
        .into_iter()
        .flat_map(|flag| arguments.every(flag))
        .filter_map(|fd| fd.parse().ok())
        .collect();
    let password_list = password_list(arguments);
    let output = arguments.value(&["-o", "--output"]);
    let mut outputs: Vec<Pattern> = Vec::new();
    if let Some(output) = output {
        outputs.extend(output.parse::<Pattern>().ok());
        if output.ends_with('/') {
            outputs.extend(format!("{output}%t").parse::<Pattern>().ok());
        }
        // A1188: a partial redaction asked for is written under its own marked name.
        if arguments.switch("--partial-output") {
            outputs.extend(
                pdf_transform::redact::partially_redacted_name(output)
                    .parse::<Pattern>()
                    .ok(),
            );
        }
    }
    let beside = if arguments.switch("--resolve-external-data") {
        arguments
            .positional
            .first()
            .map(|spec| arguments.input(spec).0)
            .and_then(|path| path.parent().map(Path::to_path_buf))
    } else {
        None
    };
    let (tools, target) = tools(here, arguments);
    Fences {
        named,
        descriptors,
        password_list,
        chooses_a_password: arguments.verb == "protect",
        outputs,
        to_stdout: output == Some("-"),
        beside,
        tools,
        target,
    }
}

/// The press the configuration's `[profile] press` names, resolved as the worker resolves it, so
/// that a file the person named once in their configuration is one the worker may read
/// (`doc/adr/2704`). None where the configuration names none or cannot be read, which the worker
/// then reports in its own words.
fn configured_press_file(here: &mut Here, arguments: &Arguments) -> Option<PathBuf> {
    let file = arguments.value(&["--config"])?;
    let target = arguments
        .value(&["--to"])
        .and_then(pdf_archive::Target::parse)?;
    let Ok(Some((_, text))) = configuration_text(here, arguments) else {
        return None;
    };
    let named = Contribution::read(&text, target).ok()?.press?;
    Some(super::press_path(file, &named))
}

/// The tools the configuration names, each with the site it answers: its `derive` remedies and its
/// `preserve` remedies that fetch what a stream keeps outside the file, the two kinds that run a
/// program. None where it cannot be read, which the worker then reports in its own words.
fn tools(
    here: &mut Here,
    arguments: &Arguments,
) -> (Vec<(String, pdf_transform::tool::Tool)>, String) {
    let Some(target) = arguments
        .value(&["--to"])
        .and_then(pdf_archive::Target::parse)
    else {
        return (Vec::new(), String::new());
    };
    let read = match configuration_text(here, arguments) {
        Ok(Some((_, text))) => Contribution::read(&text, target).ok(),
        Ok(None) | Err(_) => None,
    };
    let tools = read.map_or_else(Vec::new, |read| {
        let derived = read
            .derivations
            .into_iter()
            .map(|derivation| (derivation.site, derivation.tool));
        let fetched = read
            .resolutions
            .into_iter()
            .map(|resolution| (resolution.site, resolution.tool));
        derived.chain(fetched).collect()
    });
    (tools, target.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh directory under the system's temporary one, removed by the caller.
    fn directory(label: &str) -> PathBuf {
        let at = std::env::temp_dir().join(format!(
            "quorra-transform-route-{label}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(&at).expect("a temporary directory");
        at
    }

    /// The guard a run of `given` holds, built as [`route`] builds it.
    fn guarded(given: &[String]) -> Guard {
        let arguments = Arguments::parse(given.to_vec()).expect("the command line reads");
        let mut here = Here::default();
        let read = read_files(&mut here, &arguments);
        guard(&arguments, &read)
    }

    /// Review 2472's T04 and A1413: a file read through a flag — an attachment, a configuration,
    /// an output intent's profile, a font, a pack's file — is an input, and an output named as it
    /// is refused without `--replace-input`, as a document named as the output is. One case per
    /// class of flag that `read_files` reads a file from.
    #[test]
    fn a_file_a_flag_reads_is_an_input_the_output_may_not_replace() {
        let at = directory("flags");
        let file = |name: &str| {
            let path = at.join(name);
            std::fs::write(&path, b"mine").expect("writable");
            path.to_string_lossy().into_owned()
        };
        let document = file("in.pdf");
        let attached = file("notes.txt");
        let configuration = file("c.toml");
        let profile = file("intent.icc");
        let font = file("face.otf");
        let font_stated = format!("F1={font}");
        let cjk = at.join("cjk");
        std::fs::create_dir_all(&cjk).expect("a pack directory");
        let packed = cjk.join(
            pdf_archive_convert::Collection::ALL
                .into_iter()
                .next()
                .expect("a collection")
                .file(),
        );
        std::fs::write(&packed, b"mine").expect("writable");
        let packed = packed.to_string_lossy().into_owned();
        let cjk = cjk.to_string_lossy().into_owned();
        let cases: [(&str, Vec<&str>, &str); 5] = [
            (
                "--attach",
                vec!["attachments", &document, "--attach", &attached],
                &attached,
            ),
            (
                "--config",
                vec!["archive", &document, "--config", &configuration],
                &configuration,
            ),
            (
                "--output-intent-profile",
                vec!["archive", &document, "--output-intent-profile", &profile],
                &profile,
            ),
            (
                "--font",
                vec!["archive", &document, "--font", &font_stated],
                &font,
            ),
            (
                "--cjk-pack",
                vec!["archive", &document, "--cjk-pack", &cjk],
                &packed,
            ),
        ];
        for (flag, mut given, read) in cases {
            given.extend(["-o", read]);
            let given: Vec<String> = given.into_iter().map(str::to_owned).collect();
            let refused = guarded(&given).admits(Path::new(read));
            assert!(
                refused
                    .as_ref()
                    .is_err_and(|error| error.to_string().contains("is an input")),
                "{flag}: {refused:?}"
            );
            let mut replacing = given.clone();
            replacing.push("--replace-input".to_owned());
            assert!(
                guarded(&replacing).admits(Path::new(read)).is_ok(),
                "{flag} under --replace-input"
            );
        }
        // A file no flag reads is the operator's to replace by naming it.
        let other = file("other.pdf");
        let given: Vec<String> = ["optimize", &document, "-o", &other]
            .into_iter()
            .map(str::to_owned)
            .collect();
        assert!(guarded(&given).admits(Path::new(&other)).is_ok());
        let _ = std::fs::remove_dir_all(&at);
    }
}
