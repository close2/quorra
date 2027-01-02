//! Where this crate's `unsafe` is, checked by reading the crate's own sources back.
//!
//! `doc/todo/30` reserves the permission for this crate: *"the **only** crate in the tree
//! permitted `unsafe`. Every crate touching PDF bytes keeps `#![forbid(unsafe_code)]`; the FFI
//! crate touches messages, not documents, so the compiler-enforced rule survives."* Being the
//! crate the rule names is not a licence to stop counting — it is the reason the count has to
//! exist, because a permission nobody measures is a permission that spreads.
//!
//! `viewer-qt` took one token of it a round early, with a test on its position (ADR 0246). This
//! file is that test's twin, and the position it fixes is:
//!
//! - the crate root **denies** `unsafe_code` and lifts it **once**, on `mod abi`;
//! - every `unsafe` token in the crate is in `src/abi.rs`, and every one of them is of one of
//!   three forms: the `#![allow(unsafe_op_in_unsafe_fn)]` that module argues for, an
//!   `#[unsafe(no_mangle)]` attribute, or the `unsafe` in a `pub unsafe extern "C" fn` or an
//!   `unsafe fn` helper's signature;
//! - **no `unsafe` block appears anywhere**, which is what the module-level lift buys and is the
//!   thing that would otherwise be uncounted;
//! - the number of entry points is stated here, so that one added without a header declaration is
//!   a failure rather than a symbol nobody knows about.
//!
//! Reading source text is a blunt instrument and is the right one: the property is about what a
//! person wrote, and no compiler-visible fact distinguishes an author's `unsafe` from a macro's.

#![deny(unsafe_code)]
#![expect(
    clippy::expect_used,
    reason = "test code: a source file that cannot be read must fail loudly rather than pass by \
              doing nothing"
)]

use std::path::{Path, PathBuf};

/// Every `.rs` file compiled into this crate's library.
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

/// A line with its comments and the lint's own name removed, so that only code is left.
///
/// The lints are called `unsafe_code` and `unsafe_op_in_unsafe_fn`, and an attribute mentioning
/// either is the *statement of the rule* rather than a use of the permission — except for the one
/// lift, which is counted separately below. Documentation goes for the same reason: this crate's
/// prose says the word on nearly every page.
fn code_only(line: &str) -> String {
    let without_comment = match line.find("//") {
        Some(at) => &line[..at],
        None => line,
    };
    without_comment.replace("unsafe_code", "")
}

/// Every source line of this crate that uses the permission, with the file it is in.
fn lines_using_the_permission() -> Vec<(String, String)> {
    let mut found = Vec::new();
    for path in sources() {
        let text = std::fs::read_to_string(&path).expect("a source file of this crate");
        let named = path
            .strip_prefix(Path::new(env!("CARGO_MANIFEST_DIR")).join("src"))
            .map_or_default(|relative| relative.to_string_lossy().replace('\\', "/"));
        for line in text.lines() {
            if code_only(line).contains("unsafe") {
                found.push((named.clone(), line.trim().to_owned()));
            }
        }
    }
    found
}

#[test]
fn every_unsafe_token_in_this_crate_is_in_one_file_and_is_one_of_three_forms() {
    let found = lines_using_the_permission();
    let mut elsewhere = Vec::new();
    let mut lift = 0usize;
    let mut no_mangle = 0usize;
    let mut signatures = 0usize;
    let mut blocks = Vec::new();
    for (file, line) in &found {
        if file != "abi.rs" && !file.starts_with("abi/") {
            elsewhere.push(format!("{file}: {line}"));
            continue;
        }
        if line.starts_with("#![allow(unsafe_op_in_unsafe_fn)]") {
            lift = lift.saturating_add(1);
        } else if line.starts_with("#[unsafe(no_mangle)]") {
            no_mangle = no_mangle.saturating_add(1);
        } else if line.starts_with("pub unsafe extern \"C\" fn")
            || line.starts_with("unsafe fn ")
            || line.starts_with("pub(super) unsafe fn ")
        {
            signatures = signatures.saturating_add(1);
        } else {
            blocks.push(format!("{file}: {line}"));
        }
    }

    assert_eq!(
        elsewhere,
        Vec::<String>::new(),
        "the permission is used outside `src/abi.rs` and `src/abi/`"
    );
    assert!(
        blocks.is_empty(),
        "an `unsafe` of a form this crate does not use: {blocks:?}"
    );
    assert_eq!(lift, 1, "the module lifts `unsafe_op_in_unsafe_fn` once");
    // One `#[unsafe(no_mangle)]` per exported entry point, and one `unsafe fn` per entry point
    // that takes a pointer plus the helpers they share. The numbers are here so that a
    // function added without a line in `include/quorra.h` fails a test rather than becoming a
    // symbol nobody has declared — `header_and_library_agree.rs` is the other half of that. An
    // entry point added moves these two numbers and nothing else: a `Command` and a `Query` are
    // symbols, and only an `Event` kind moves `QUORRA_EVENT_KIND_COUNT`. `QUORRA_ABI_VERSION`
    // stays where it is, because a caller compiled before an entry point existed calls nothing of
    // that shape — which holds for a struct crossing by value through a new entry point too
    // (ADR 0737). An entry point that takes no pointer is not `unsafe`: the `_count`/`_name`
    // pairs that let a caller print a number this build does not define are the example
    // (ADR 0576). Which entry points serve which clause is each one's ADR — 0357, 0519, 0576,
    // 0737, 0814, 1090, 1101, 1106, 1144, 1145, 1167, 1168, 1180, 1191, 1203, 1204, 1228, 1251,
    // 1252, 1263, 1335, 1553, 1602, 1604, 1655, 1667, 1702, 1726, 1753, 1954, 1966, 2060, 2072,
    // 2088, 2104, 2120, 2121, 2152, 2156, 2168, 2169, 2185, 2300, 2308, 2316, 2422, 2510 and
    // 2732; 2755 and 2756 add four for a commit made by Enter and a typing abandoned, and 2764
    // one for a transmitted submission that ended with no form data. The thumbnail page selection
    // and the permissions menu add four pointer-taking entry points, checked by the C driver, and
    // 2791 four for a drop-down list's opening and its display, each on a viewer and a window;
    // 2822 one for §7.6.5.1's certificate and key, 2844 three for §9.10.1's text of a page, and
    // 2856 one for whether text is under a point, 2879 one for a caller's trusted lists, 2908
    // two for a print's held scaling, on an event and on a window's record, and 2919 one for a
    // printed page's size, 2936 two for the trusted lists a signature policy references, and
    // 3169 one for a caller's copy of a signature policy handed to the document's validation,
    // and 3217 one for a platform opener's failure to open what a window handed its host, and
    // 3278 one for Table 379's alignment and Table 378's background on an element's text, and
    // 3499 one for an outline row's colour and style, and 3538 one for where a screen annotation
    // is on the window, and 3578 three for a clip's picture: the host's word that it draws one,
    // its facts and its copy, and 3595 one for a clip's controller bar, and 3627 one for an
    // outline row's language, and 3633 two for the runs of language an outline row's title and a
    // panel row's label are in, and 3901 one for the wheel over a clip's picture, and 3992 two
    // for a document's signatures, named, and 4012 two for the suite constraint and the real-time
    // rule set a window's settings state, and 4175 one for Table 172's annotation author, and
    // 4171 one for the document memo's budget, and 4191 one for a window's preferences dialogue,
    // and 4201 three for a signer's revocation locations and the material fetched from them, and
    // 4220 two for the whole copy a refused save offers, and 4243 one for the caller's idle
    // notice, which reads the next page ahead, and 4331 two for the same copy at revision 6, and
    // 4586 twenty-nine for the print job (RFC 0017 section 4.1's `quorra_print_*`), and 4625 one
    // for its native colour, and 4709 one for its spool budget, and 4741 four for a page's field
    // names as links, and 4797 two for a dialogue's job held on its losses, and 4903 four for
    // where a print job's pages land: its scale, pages a sheet, collation and tray. ADR 4933 adds
    // a fourth helper and no entry point: a qualified name written from its link. ADR 4957 adds
    // one for the language the reader types in, and ADR 4973 one for the trays a print job's
    // queue offers, and ADR 4997 two for its `--raster` and `--no-fallback`, and ADR 5039 one
    // for the preferences dialogue's third entry, the language the reader types in, and ADR 5082
    // one for its `--route`, and ADR 5125 two for the language question: whether a save reads
    // the language, and a window's answer. ADR 5254 adds two for where a print job's document is
    // read: a job opened in a named worker, and the line saying what confines it. ADR 8389 adds
    // two for the annotation a person takes hold of: under a point, and by object, and ADR 8398
    // one for the window's outline of the annotation it holds, and ADR 8430 two for the free text
    // editor's answer and the file a caller's chooser named. ADR 8415 adds one for the host's word
    // that a save's bytes are on disk, and ADR 8494 three for a removal's list offered, one of its
    // names, and the one chosen. ADR 8950 adds two for the runs of language inside a structure
    // node's name and inside one of its lines, and ADR 8974 one for the bounds that cut a page's
    // structure. ADR 9053 adds a fifth helper and no entry point: a text parameter read as UTF-8 or
    // refused. ADR 9202 adds one for the store save `QUORRA_ACT_SAVE_REVOCATION` names. Review
    // 2313's S11 adds a sixth helper and no entry point: pixels or a file's bytes copied into a
    // caller's buffer through a slice built at the length written, never at the capacity. ADR 9401
    // adds two for an untagged page's drawn text and one of its lines, ADR 9750 one that makes a
    // form control again, and ADR 9837 two for the number of the question an event asks and the one
    // the next answer is to. ADR 9793 adds one for a question's title and its buttons' words, and
    // ADR 9794 a seventh helper and no entry point: a caller's array as a slice, or its refusal.
    // ADR 9827 adds one that names the panels to be built again, and ADR 10011 two for a file chosen
    // over one document: which document is in front, and the file attached to that one alone. ADR
    // 10054 adds one for whether a window may close, and ADR 10055 one for the annotations no
    // structure element names. ADR 10158 adds one for how much of the document's own file a save's
    // update follows. ADR 10548 adds two, for the number of the save an event hands over and the word
    // that that save is on disk, and ADR 10549 an eighth helper: a file's bytes out, one of none
    // among them. ADR 10656 adds one for every mark a window's waiting print would leave out. ADR
    // 11172 adds twelve for the menus, the find bar and the place of a copy, and ADR 11173 twelve
    // for the row of buttons, the bar of the task and its fields. ADR 11204 adds eight for the ribbon
    // and ADR 11205 six for the list of commands. ADR 11232 adds seven for the menu under the pointer,
    // and ADR 11251 one for the words that lie turned. ADR 11272 adds twelve for the line above the
    // page and the list of notices, ADR 11274 one for an empty panel, and ADR 11275 six for the
    // settings a window keeps. ADR 11314 adds one for the line to offer as a title. ADR 11322 adds five
    // for the list of what was changed and the words of undo and redo, and ADR 11323 one for the bar of a
    // task. ADR 11388 adds one for the fields of About and ADR
    // 11389 six for the two dialogues that are a list. ADR 11419 adds seven for the rows of the
    // settings and for hearing of them from another window. ADR 11421 adds eighteen for the box of a
    // note and the bar at marked words, and ADR 11422 twenty-one for the list of comments. ADR 11442 adds
    // four for the second button of a list and for the settings without a document, and ADR 11443 nine for
    // what a window without one shows. ADR 11471 adds eight for the strip that says who signed, ADR 11488
    // two for the list of the last files, and ADR 11509 one for a held key let go. ADR 11513 adds fifteen
    // for the list of finds and the switches of the find bar, ADR 11520 one for the third answer to a question,
    // ADR 11535 three for the small pictures beside what was changed, and ADR 11536 one for those of the last
    // files. ADR 11588 adds twelve for *Make Smaller…*,
    // ADR 11634 nine for what an assistive technology is told of the pages, ADR 11659 six for the errands,
    // ADR 11685 one for what a window is making, ADR 11667 two for the steps of an archive copy, ADR 11695
    // three for the page that is looked at in them and ADR 11725 one for the row the keyboard begins on.
    // ADR 11705 adds eight for choosing pages, ADR 11757 six for printing what a window shows, ADRs 11747 and
    // 11748 seven for the pages' pictures and their grid and ADR 11749 four for moving them.
    assert_eq!(no_mangle, 723, "one `#[unsafe(no_mangle)]` per entry point");
    assert_eq!(
        signatures, 707,
        "699 `unsafe` entry points and eight helpers"
    );
}

/// A caller's array becomes a slice in one place, which refuses a length no array has before the
/// slice is made (ADR 9794): `abi/shared.rs`'s `caller_array`.
#[test]
fn a_callers_array_becomes_a_slice_in_one_place() {
    let mut found = Vec::new();
    for path in sources() {
        let text = std::fs::read_to_string(&path).expect("a source file of this crate");
        for line in text.lines() {
            if code_only(line).contains("from_raw_parts(") {
                found.push((
                    path.file_name().map(std::ffi::OsStr::to_owned),
                    line.trim().to_owned(),
                ));
            }
        }
    }
    assert_eq!(
        found,
        [(
            Some("shared.rs".into()),
            "Ok(core::slice::from_raw_parts(values, count))".to_owned()
        )]
    );
}

#[test]
fn the_crate_root_denies_the_permission_and_lifts_it_once_on_the_abi() {
    let root = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs"))
        .expect("this crate has a lib.rs");
    let code: Vec<String> = root.lines().map(code_only).collect();
    let joined = code.join("\n");
    assert_eq!(
        joined.matches("#![deny()]").count(),
        1,
        "the root denies it"
    );
    assert_eq!(
        joined.matches("#[expect()]").count(),
        1,
        "and lifts the denial exactly once"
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
    assert_eq!(next, "pub mod abi;", "the exemption names the ABI module");
}

/// And the crates that touch PDF bytes still forbid it, which is the rule this one is an
/// exception to.
///
/// Named rather than swept, because the list is the claim: `doc/todo/30` says the compiler-enforced
/// rule survives this crate's arrival, and the way to know is to check the crates it is about.
#[test]
fn the_crates_that_touch_pdf_bytes_still_forbid_the_permission() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for name in [
        "pdf-syntax",
        "pdf-model",
        "pdf-font",
        "pdf-render",
        "render-cpu",
        "viewer-core",
        "viewer-host",
    ] {
        let root = crates.join(name).join("src/lib.rs");
        let text = std::fs::read_to_string(&root)
            .unwrap_or_else(|_| panic!("{name} has a lib.rs at {}", root.display()));
        assert!(
            text.contains("#![forbid(unsafe_code)]"),
            "{name} no longer forbids `unsafe`"
        );
    }
}
