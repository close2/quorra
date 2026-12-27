//! Where this crate's `unsafe` is, checked by reading the crate's own sources back (ADR 4525).
//!
//! `viewer-ffi`'s `tests/unsafe_position.rs` is the pattern, and the position fixed here is its
//! twin for a crate that calls Windows rather than being called from C:
//!
//! - the library's root **denies** `unsafe_code` and lifts it **once**, on `mod abi`, which is
//!   compiled for Windows alone;
//! - every `unsafe` token is in `src/abi/` (ADRs 4525 and 4541), and each is one of four forms:
//!   the one `#![allow(unsafe_op_in_unsafe_fn)]` its `mod.rs` argues for, which covers its child
//!   modules, the one function-pointer type of a function looked up at run time (`TaskDialog`,
//!   ADR 4641), an `unsafe fn` signature (private, or `pub(super)` for a child's call its parent
//!   makes), or an `unsafe {` block in one of the six safe functions that are the crate's way in
//!   or in the status sink's one method — and each block has a `// SAFETY:` comment on the line
//!   above;
//! - the two places that read the document — the `job` module, which is the print job as a
//!   library (ADR 4585), and the executable over it — **forbid** the permission outright, and no
//!   other module names a crate that reads a document, so no byte of
//!   a PDF is ever in a function that may hold an `unsafe` operation (RFC 0017 section 4.1).
//!
//! The counts are stated, so that a Windows call added without a test moving is a failure rather
//! than an `unsafe` nobody counted. Reading source text is a blunt instrument and is the right
//! one: the property is about what a person wrote.
#![deny(unsafe_code)]
#![expect(
    clippy::expect_used,
    reason = "test code: a source file that cannot be read must fail loudly rather than pass by \
              doing nothing"
)]

use std::path::{Path, PathBuf};

/// Every `.rs` file under `src/`: the library's and the executable's.
fn sources() -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            let Ok(entries) = std::fs::read_dir(&path) else {
                continue;
            };
            for entry in entries.flatten() {
                stack.push(entry.path());
            }
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
    found.sort();
    found
}

/// A line with its comment and the lint's own name removed, so that only code is left.
fn code_only(line: &str) -> String {
    let without_comment = match line.find("//") {
        Some(at) => &line[..at],
        None => line,
    };
    without_comment.replace("unsafe_code", "")
}

/// The source of `relative` under `src/`.
fn source(relative: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join(relative),
    )
    .expect("a source file of this crate")
}

#[test]
fn every_unsafe_token_is_in_the_abi_and_is_one_of_four_forms() {
    let mut elsewhere = Vec::new();
    let mut lift = 0_usize;
    let mut pointer_types = 0_usize;
    let mut signatures = 0_usize;
    let mut blocks = 0_usize;
    let mut unexplained = Vec::new();
    let mut other = Vec::new();
    for path in sources() {
        let text = std::fs::read_to_string(&path).expect("a source file of this crate");
        let named = path
            .strip_prefix(Path::new(env!("CARGO_MANIFEST_DIR")).join("src"))
            .map_or_default(|relative| relative.to_string_lossy().replace('\\', "/"));
        let lines: Vec<&str> = text.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            let code = code_only(line);
            if !code.contains("unsafe") {
                continue;
            }
            let trimmed = code.trim();
            if !named.starts_with("abi/") {
                elsewhere.push(format!("{named}: {trimmed}"));
            } else if trimmed == "#![allow(unsafe_op_in_unsafe_fn)]" {
                lift = lift.saturating_add(1);
            } else if trimmed.starts_with("type ")
                && trimmed.contains("= unsafe extern \"system\" fn(")
            {
                pointer_types = pointer_types.saturating_add(1);
            } else if trimmed.starts_with("unsafe fn ")
                || trimmed.starts_with("pub(super) unsafe fn ")
            {
                signatures = signatures.saturating_add(1);
            } else if trimmed.starts_with("unsafe {") {
                blocks = blocks.saturating_add(1);
                let above = lines[..at]
                    .iter()
                    .rev()
                    .take_while(|line| line.trim().starts_with("//"))
                    .any(|line| line.trim().starts_with("// SAFETY:"));
                if !above {
                    unexplained.push(trimmed.to_owned());
                }
            } else {
                other.push(trimmed.to_owned());
            }
        }
    }
    assert_eq!(elsewhere, Vec::<String>::new(), "unsafe outside src/abi/");
    assert_eq!(
        other,
        Vec::<String>::new(),
        "an unsafe of a form this crate does not use"
    );
    assert_eq!(
        unexplained,
        Vec::<String>::new(),
        "a block with no SAFETY comment"
    );
    assert_eq!(lift, 1, "the module lifts unsafe_op_in_unsafe_fn once");
    assert_eq!(
        pointer_types, 1,
        "`ask.rs` types the one function it looks up"
    );
    // `mod.rs` 23: `EnumPrinters`, `GetDefaultPrinter`, the queue's reads (the queue, its
    // `DEVMODE`, its names, its resolutions, its driver), the `DEVMODE` mirror's three, the driver's
    // validation, the apartment, the job, its pages, its ticket, the target's types, the memory
    // stream, the string helper, and the capabilities' apartment and read (ADR 4949),
    // a `DEVMODE` received whole (ADR 9672), a part's stated ticket (ADR 9670) and the cancelled
    // job. `dialog.rs` 10: the window station, the apartment, the seeded dialog, the seeded
    // `DEVMODE`, the one converted from a tray's ticket (ADR 4974), the two global-block helpers,
    // the owner window, the dialog and its answer.
    // `ask.rs` 3: the lookup, `TaskDialog` and, for a process with no manifest, `MessageBoxW`. `status.rs` 5: the
    // record, connecting, disconnecting, following and `GetJob`. `gdi.rs` 11 (ADR 5054): the device
    // context, the PNG check and its escapes, the papers a device answers with (ADR 9671), the
    // job's `DEVMODE` with the queue opened for it and without, the job, the document, a sheet's
    // paper, a sheet and a strip. `confine.rs` none: the confined worker's layers are `windows-sandbox`'s (ADR 5285), and
    // that module is their face in this crate's error type.
    assert_eq!(
        signatures, 52,
        "one unsafe fn per Windows call group and helper"
    );
    // `printers`, `default_printer`, `queue_defaults`, `print_capabilities`, `spool`,
    // `dialog::choose`, `ask::ask`, `gdi::spool`, `gdi::papers` and `gdi::takes_png`: the crate's
    // ten ways in;
    // and the status sink's `PackageStatusUpdated`, which Windows calls.
    assert_eq!(
        blocks, 11,
        "one block in each of the ten safe functions and the sink's method"
    );
}

#[test]
fn the_library_denies_the_permission_and_lifts_it_once_on_the_abi() {
    let code: Vec<String> = source("lib.rs").lines().map(code_only).collect();
    let joined = code.join("\n");
    assert_eq!(
        joined.matches("#![deny()]").count(),
        1,
        "the root denies it"
    );
    assert_eq!(
        joined.matches("#[expect()]").count(),
        1,
        "and lifts it once"
    );
    let at = code
        .iter()
        .position(|line| line.contains("#[expect()]"))
        .expect("the count above found one");
    let next = code
        .iter()
        .skip(at.saturating_add(1))
        .map(|line| line.trim().to_owned())
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    assert_eq!(next, "mod abi;", "the exemption names the abi module");
}

#[test]
fn the_job_and_the_executable_that_read_the_document_forbid_the_permission() {
    for file in [
        "bin/quorra-print/main.rs",
        "bin/quorra-print/worker.rs",
        "job/mod.rs",
    ] {
        assert!(
            source(file)
                .lines()
                .any(|line| line.trim() == "#![forbid(unsafe_code)]"),
            "{file} forbids unsafe"
        );
    }
}

/// The body of `name` in `text`: from its `fn` to the first line that closes it at the margin.
fn body<'a>(text: &'a str, name: &str) -> &'a str {
    let from = text
        .find(&format!("unsafe fn {name}("))
        .expect("the function");
    let rest = &text[from..];
    &rest[..rest.find("\n}\n").expect("its closing brace")]
}

/// Three calls only a Windows queue runs, read where they are made. `AddPage` copies a page and
/// not its ticket, so the page's own paper reaches the queue only as its fifth argument (ADR
/// 9670). A package writer or a document that fails part way leaves a job in the queue until it is
/// cancelled or aborted (ADR 9673).
#[test]
fn a_page_goes_with_its_ticket_and_a_failed_job_is_taken_back() {
    let package = source("abi/mod.rs");
    let pages = body(&package, "write_pages");
    assert!(
        pages.contains(".AddPage(&page, &raw const size, None, None, ticket.as_ref(), None)"),
        "{pages}"
    );
    assert!(pages.contains("reference.GetPrintTicketResource()"));
    assert!(pages.contains("document.GetPrintTicketResource()"));
    assert!(body(&package, "spool_package").contains("Err(error) => return Err(cancelled("));
    assert!(body(&package, "cancelled").contains(".Cancel()"));
    let bands = source("abi/gdi.rs");
    let document = body(&bands, "print_document");
    assert_eq!(
        document.matches("AbortDoc(context)").count(),
        2,
        "{document}"
    );
}

/// The dialog's answer, read where only Windows runs it: the `DEVMODE` a person chose is the one
/// `devmode::from_dialog` makes of the block, whose tests run on every system, and nothing beside it
/// reads that block (3433-C06).
#[test]
fn the_dialogs_devmode_is_the_one_every_system_tests() {
    let dialog = source("abi/dialog.rs");
    let answer = body(&dialog, "read_answer");
    assert!(
        answer.contains("crate::devmode::from_dialog(global_bytes(dialog.hDevMode))"),
        "{answer}"
    );
    assert_eq!(answer.matches("dialog.hDevMode").count(), 1, "{answer}");
    assert!(answer.contains("devmode: chosen,"), "{answer}");
}

/// The library's other modules never name a document's reader, so no PDF byte can reach a
/// function that may hold an `unsafe` operation: only the job module and the executable use
/// `viewer-core` and `pdf-model` (ADR 4585).
#[test]
fn the_library_names_no_crate_that_reads_a_document_outside_the_job() {
    for path in sources() {
        let relative = path.to_string_lossy().replace('\\', "/");
        if relative.contains("/src/bin/") || relative.contains("/src/job/") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a source file of this crate");
        for line in text.lines().map(code_only) {
            for reader in ["viewer_core", "pdf_model", "pdf_syntax", "pdf_render"] {
                assert!(!line.contains(reader), "{relative}: {line}");
            }
        }
    }
}

/// `TaskDialog` and `TaskDialogIndirect` are exported by version 6 of the common controls alone,
/// and a binding imported through `windows` is a static import, which stops a process whose
/// manifest does not name that version before its first line — `viewer_ffi.dll`'s host among
/// them, since this library is linked there too (ADR 4641). So no `use windows::…` names either;
/// `src/abi/ask.rs` looks `TaskDialog` up when it asks.
#[test]
fn no_function_only_a_manifest_provides_is_imported_statically() {
    let mut imported = Vec::new();
    for path in sources() {
        let text = std::fs::read_to_string(&path).expect("a source file of this crate");
        let code: String = text.lines().map(code_only).collect::<Vec<_>>().join("\n");
        let mut rest = code.as_str();
        while let Some(at) = rest.find("use windows::") {
            let statement = &rest[at..];
            let end = statement.find(';').unwrap_or(statement.len());
            let names = statement[..end]
                .split(|character: char| !(character.is_alphanumeric() || character == '_'));
            for name in names {
                if name == "TaskDialog" || name == "TaskDialogIndirect" {
                    imported.push(format!("{}: {name}", path.display()));
                }
            }
            rest = &statement[end..];
        }
    }
    assert_eq!(imported, Vec::<String>::new(), "a version-6-only import");
}

/// `std::thread::spawn` and a thread scope's own `spawn` panic where the system gives no thread, and
/// this library is linked into the host's own process, so it starts a thread by a `Builder`, whose
/// refusal is an error the caller reads.
#[test]
fn nothing_here_starts_a_thread_that_panics_where_none_is_given() {
    for path in sources() {
        let relative = path.to_string_lossy().replace('\\', "/");
        if relative.contains("/src/bin/") || relative.ends_with("/tests.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a source file of this crate");
        for line in text.lines().map(code_only) {
            // `.spawn()` is a process's, which answers an error already.
            let bare = line.contains(".spawn(")
                && !line.contains(".spawn()")
                && !line.contains("Builder::new()");
            assert!(
                !bare && !line.contains("thread::spawn"),
                "{relative}: {line}"
            );
        }
    }
}
