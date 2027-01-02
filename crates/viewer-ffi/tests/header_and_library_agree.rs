//! `include/quorra.h` against `src/abi.rs` and `src/abi/`, read back as text.
//!
//! **This is what buys back the one thing `cbindgen` would have given.** The header is
//! hand-written on purpose — it is the artefact a C programmer reads, with the reason for each
//! shape beside it, rather than a derivative of Rust types that a person then has to read anyway
//! — and the price of that choice is that it can drift. So it is checked instead of generated:
//!
//! - every `#[unsafe(no_mangle)]` entry point is declared exactly once in the header, and every
//!   `quorra_` function the header declares exists in the Rust. A missing declaration is a symbol a
//!   caller cannot reach; an extra one is a link error in somebody else's build;
//! - every `QUORRA_` constant is the number the Rust enumeration gives it. **This is the one that
//!   would fail silently**: a `#define QUORRA_EVENT_SAVED 12u` beside a Rust `Saved = 11` produces
//!   a program that compiles, links, runs, and quietly acts on the wrong events.
//!
//! `tests/a_c_program_drives_the_abi.rs` is the other half and catches a different class: this one
//! reads text, that one hands the header to a compiler and the symbols to a linker.

#![expect(
    clippy::expect_used,
    reason = "test code: a source file that cannot be read must fail loudly rather than pass by \
              doing nothing"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use viewer_ffi::{
    AcceptKind, ActKind, AlertButtonKind, AlertButtonsKind, AlertIconKind, AlignmentKind,
    AnsweredKind, AttachKind, BoundaryKind, BoxKind, CollectionViewKind, ColumnKind,
    ColumnTextKind, ControlKind, DataFormatKind, DecorationKind, DelegateKind, DirectionKind,
    DuplexKind, ElementKind, EventKind, FocusKind, FolderTextKind, InitialKind, KeyKind, LevelKind,
    MarkupKind, MeasurePart, MethodKind, NavigatorKind, NoteKind, OrderKind, OversizeKind,
    PageModeKind, PageTargetKind, PixelFormat, PointerKind, PolicyKind, PositionKind,
    PreferenceKey, PresentKind, PrintScalingKind, PurposeKind, RestrictKind, RowKind, ScopeKind,
    ScriptAnswerKind, ScriptQuestionKind, ScriptTextKind, ScriptsKind, SelectKind, ShortfallKind,
    Status, TextKind,
};

/// The header, with every comment removed.
///
/// Comments name functions and constants in prose — "`quorra_frame_info()` below" — and a check
/// that counted those would be checking the documentation rather than the declarations.
fn header_without_comments() -> String {
    let text =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("include/quorra.h"))
            .expect("this crate has a header");
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("/*") {
        out.push_str(&rest[..at]);
        let after = &rest[at.saturating_add(2)..];
        let Some(end) = after.find("*/") else {
            rest = "";
            break;
        };
        rest = &after[end.saturating_add(2)..];
    }
    out.push_str(rest);
    out
}

/// Every `quorra_…` name the argument calls as a function.
fn called_names(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let bytes: Vec<char> = text.chars().collect();
    let mut at = 0usize;
    while at < bytes.len() {
        if text[at..].starts_with("quorra_") {
            let mut end = at;
            while end < bytes.len() && (bytes[end].is_alphanumeric() || bytes[end] == '_') {
                end = end.saturating_add(1);
            }
            // Only a name immediately followed by `(` is a declaration or a definition; a name
            // followed by ` *` is a type and a bare one is an argument.
            if bytes.get(end) == Some(&'(') {
                found.insert(text[at..end].to_owned());
            }
            at = end;
        } else {
            at = at.saturating_add(1);
        }
    }
    found
}

/// The text of `src/abi.rs` and of every module under `src/abi/`, joined: the entry points are
/// spread over the children by concern, and the module root holds none of them (ADR 2272).
fn abi_source() -> String {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut names: Vec<_> = std::fs::read_dir(src.join("abi"))
        .expect("this crate has an abi directory")
        .flatten()
        .map(|entry| entry.path())
        .collect();
    names.sort();
    let mut text =
        std::fs::read_to_string(src.join("abi.rs")).expect("this crate has an abi module");
    for path in names {
        text.push_str(&std::fs::read_to_string(&path).expect("an abi child reads"));
    }
    text
}

/// Every entry point the Rust exports, taken from the attribute rather than from a list.
fn exported_names() -> BTreeSet<String> {
    let abi = abi_source();
    let mut found = BTreeSet::new();
    let mut lines = abi.lines();
    while let Some(line) = lines.next() {
        if line.trim() != "#[unsafe(no_mangle)]" {
            continue;
        }
        let declaration = lines.next().unwrap_or_default();
        let name = declaration
            .split("fn ")
            .nth(1)
            .and_then(|rest| rest.split(['(', '<']).next())
            .unwrap_or_default()
            .trim();
        assert!(
            name.starts_with("quorra_"),
            "an exported function not called quorra_…: {declaration}"
        );
        found.insert(name.to_owned());
    }
    found
}

/// Every `#define QUORRA_NAME value` in the header.
fn defined_constants(text: &str) -> BTreeMap<String, i64> {
    let mut found = BTreeMap::new();
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix("#define QUORRA_") else {
            continue;
        };
        let mut parts = rest.split_whitespace();
        let (Some(name), Some(value)) = (parts.next(), parts.next()) else {
            continue;
        };
        let value = value.trim_end_matches('u');
        if let Ok(number) = value.parse::<i64>() {
            found.insert(format!("QUORRA_{name}"), number);
        }
    }
    found
}

/// Every identifier of the shape `quorra_…` the text names, a family written with a trailing
/// underscore (`quorra_panel_*`) excluded: it names no one function.
fn identifiers(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(at) = rest.find("quorra_") {
        let after = rest.get(at..).unwrap_or_default();
        let length = after
            .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
            .unwrap_or(after.len());
        let name = after.get(..length).unwrap_or_default();
        if !name.ends_with('_') {
            found.insert(name.to_owned());
        }
        rest = after.get(length..).unwrap_or_default();
    }
    found
}

/// The header's comments only, joined: [`header_without_comments`]'s complement.
fn header_comments() -> String {
    let text =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("include/quorra.h"))
            .expect("this crate has a header");
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("/*") {
        let after = rest.get(at.saturating_add(2)..).unwrap_or_default();
        let Some(end) = after.find("*/") else {
            break;
        };
        out.push_str(after.get(..end).unwrap_or_default());
        out.push('\n');
        rest = after.get(end.saturating_add(2)..).unwrap_or_default();
    }
    out
}

/// The first check on the header's *prose*: `every_entry_point_…` reads declarations and says
/// nothing of a comment, so `quorra_events_bytes` stood in four places for a function that is
/// `quorra_event_bytes`. A name a comment gives must be one the header declares.
#[test]
fn every_function_or_type_a_header_comment_names_is_declared() {
    let declared = identifiers(&header_without_comments());
    let named = identifiers(&header_comments());
    let unknown: Vec<&String> = named.difference(&declared).collect();
    assert!(
        unknown.is_empty(),
        "named in a header comment and declared nowhere in the header: {unknown:?}"
    );
}

#[test]
fn every_entry_point_is_declared_once_in_the_header_and_nowhere_else() {
    let header = header_without_comments();
    let declared = called_names(&header);
    let exported = exported_names();
    assert_eq!(
        exported.len(),
        719,
        "the count `unsafe_position.rs` also states"
    );
    let missing: Vec<&String> = exported.difference(&declared).collect();
    assert!(
        missing.is_empty(),
        "exported by the library and not declared in the header: {missing:?}"
    );
    let extra: Vec<&String> = declared.difference(&exported).collect();
    assert!(
        extra.is_empty(),
        "declared in the header and not exported by the library: {extra:?}"
    );
    // And each appears exactly once: `called_names` is a set, so a duplicate declaration would be
    // invisible to the comparison above.
    for name in &exported {
        let occurrences = header.matches(&format!("{name}(")).count();
        assert_eq!(occurrences, 1, "{name} is declared {occurrences} times");
    }
}

#[test]
fn every_constant_in_the_header_is_the_number_the_library_gives_it() {
    let defined = defined_constants(&header_without_comments());
    let mut expected: BTreeMap<String, i64> = BTreeMap::new();
    the_identity_and_the_statuses(&mut expected);
    the_event_kinds(&mut expected);
    the_argument_enumerations(&mut expected);
    the_answered_enumerations(&mut expected);
    the_field_flags(&mut expected);
    the_other_half_of_the_queries(&mut expected);
    the_eight_commands(&mut expected);
    the_keyboard(&mut expected);
    expected.insert("QUORRA_ACT_COUNT".to_owned(), i64::from(ActKind::COUNT));
    the_window(&mut expected);
    the_menus_and_the_tools(&mut expected);
    the_ribbon(&mut expected);
    the_box_of_a_note(&mut expected);
    what_is_told(&mut expected);
    the_comments(&mut expected);
    the_finds(&mut expected);
    the_smaller(&mut expected);
    the_errands(&mut expected);
    the_settings(&mut expected);
    the_tabs(&mut expected);
    the_print_job(&mut expected);

    assert_eq!(
        defined, expected,
        "the header's numbers and the library's have come apart"
    );
}

/// `QUORRA_ABI_VERSION`, the event-kind count, and every `quorra_status`.
fn the_identity_and_the_statuses(expected: &mut BTreeMap<String, i64>) {
    expected.insert(
        "QUORRA_ABI_VERSION".to_owned(),
        i64::from(viewer_ffi::abi::QUORRA_ABI_VERSION),
    );
    expected.insert(
        "QUORRA_EVENT_KIND_COUNT".to_owned(),
        i64::from(EventKind::COUNT),
    );
    for (name, status) in [
        ("QUORRA_OK", Status::Ok),
        ("QUORRA_NULL_ARGUMENT", Status::NullArgument),
        ("QUORRA_OUT_OF_RANGE", Status::OutOfRange),
        ("QUORRA_WRONG_KIND", Status::WrongKind),
        ("QUORRA_BUFFER_TOO_SMALL", Status::BufferTooSmall),
        ("QUORRA_NO_ANSWER", Status::NoAnswer),
        ("QUORRA_NOT_UTF8", Status::NotUtf8),
        ("QUORRA_RENDER_REFUSED", Status::RenderRefused),
        ("QUORRA_NUMBER_OUT_OF_RANGE", Status::OutOfRange64),
        ("QUORRA_UNREADABLE", Status::Unreadable),
        ("QUORRA_NO_WORKER", Status::NoWorker),
        ("QUORRA_NOT_YET", Status::NotYet),
        ("QUORRA_WORKER_ENDED", Status::WorkerEnded),
        ("QUORRA_NOT_THE_DOCUMENT", Status::NotTheDocument),
    ] {
        expected.insert(name.to_owned(), i64::from(status.code()));
    }
}

/// The sixteen kinds an event arrives as, which is the one enumeration `quorra_abi_check` counts.
fn the_event_kinds(expected: &mut BTreeMap<String, i64>) {
    for (name, kind) in [
        ("QUORRA_EVENT_OPENED", EventKind::Opened),
        ("QUORRA_EVENT_OPEN_FAILED", EventKind::OpenFailed),
        (
            "QUORRA_EVENT_PASSWORD_REQUIRED",
            EventKind::PasswordRequired,
        ),
        ("QUORRA_EVENT_CLOSED", EventKind::Closed),
        ("QUORRA_EVENT_PAGE_CHANGED", EventKind::PageChanged),
        ("QUORRA_EVENT_NEEDS_RENDER", EventKind::NeedsRender),
        ("QUORRA_EVENT_DAMAGE", EventKind::Damage),
        ("QUORRA_EVENT_OPEN_URI", EventKind::OpenUri),
        ("QUORRA_EVENT_NEEDS_FILE", EventKind::NeedsFile),
        ("QUORRA_EVENT_TRANSITION", EventKind::Transition),
        ("QUORRA_EVENT_DIRTY", EventKind::Dirty),
        ("QUORRA_EVENT_SAVED", EventKind::Saved),
        ("QUORRA_EVENT_EXTRACTED", EventKind::Extracted),
        ("QUORRA_EVENT_REFUSED", EventKind::Refused),
        ("QUORRA_EVENT_REPORTED", EventKind::Reported),
        // **Every event kind has a `#define` and a row here** (ADR 0346): without the constant a C
        // caller switching on kinds writes the number by hand, and this test cannot see a missing
        // one, because it compares the constants the header *has* against the ones it is told to
        // expect. A table of expectations is only as complete as the person who wrote it.
        ("QUORRA_EVENT_SEARCHED", EventKind::Searched),
        // `CLAUDE.md`'s *ask* and *warn* levels, and §7.11.4's list moving, each written here in
        // the same commit as its `#define` for the row above's reason (ADR 0814).
        ("QUORRA_EVENT_ASKING", EventKind::Asking),
        ("QUORRA_EVENT_WARNED", EventKind::Warned),
        (
            "QUORRA_EVENT_ATTACHMENTS_CHANGED",
            EventKind::AttachmentsChanged,
        ),
        // §12.7.6.2's composed submission, written here in the same commit as the `#define`, for
        // the reason the paragraph above records.
        ("QUORRA_EVENT_SUBMIT", EventKind::Submit),
        // `quorra_copy` granted: §7.6.4.2 bit 5's operation, written here in the same commit as
        // the `#define` for the reason the paragraph above records (ADR 1144).
        ("QUORRA_EVENT_COPIED", EventKind::Copied),
        // `quorra_print` granted: §7.6.4.2 bit 3's operation, written here in the same commit as
        // the `#define` for the reason the paragraph above records (ADR 1180).
        ("QUORRA_EVENT_PRINTING", EventKind::Printing),
        (
            "QUORRA_EVENT_ASKING_TO_RUN_SCRIPTS",
            EventKind::AskingToRunScripts,
        ),
        // A script's `app.alert` or `app.response`, written here in the same commit as the
        // `#define` for the reason the paragraph above records (ADR 1628).
        ("QUORRA_EVENT_SCRIPT_ASKING", EventKind::ScriptAsking),
        (
            "QUORRA_EVENT_SCRIPT_QUESTION_WITHDRAWN",
            EventKind::ScriptQuestionWithdrawn,
        ),
        // A script's `app.beep` (ADR 1702).
        ("QUORRA_EVENT_BEEP", EventKind::Beep),
        // §12.8.3.4.4's published policy copies (ADR 1738).
        (
            "QUORRA_EVENT_SIGNATURE_POLICIES_PUBLISHED",
            EventKind::SignaturePoliciesPublished,
        ),
        // A script's `console.show`, `hide` and `clear` (ADR 1771).
        ("QUORRA_EVENT_CONSOLE", EventKind::Console),
        // §13.2.4.2's clip handed over (ADR 1961).
        ("QUORRA_EVENT_MEDIA", EventKind::Media),
        // `quorra_archive` granted: Table 22 bit 11's operation, the conversion run (ADR 1954).
        ("QUORRA_EVENT_ARCHIVING", EventKind::Archiving),
        // `quorra_opening_list` granted: a drop-down list displayed (ADR 2791).
        ("QUORRA_EVENT_LIST_OPENS", EventKind::ListOpens),
        // §7.6.5.1's prompt: no recipient list names the certificate supplied (ADR 2822).
        (
            "QUORRA_EVENT_RECIPIENT_REQUIRED",
            EventKind::RecipientRequired,
        ),
        // §12.6.4.14's stop, pause or resume of an associated rendition (ADR 3433).
        ("QUORRA_EVENT_OPERATE_MEDIA", EventKind::OperateMedia),
        // §13.4's poster retrieved from the movie file (ADR 3609).
        ("QUORRA_EVENT_POSTER", EventKind::Poster),
        (
            "QUORRA_EVENT_FRESH_COPY_OFFERED",
            EventKind::FreshCopyOffered,
        ),
        ("QUORRA_EVENT_FRESH_COPY", EventKind::FreshCopy),
        ("QUORRA_EVENT_LAYERS_CHANGED", EventKind::LayersChanged),
        ("QUORRA_EVENT_APPENDED", EventKind::Appended),
        ("QUORRA_EVENT_PASSED_NO_EDIT", EventKind::PassedNoEdit),
        ("QUORRA_EVENT_PAGES_REARRANGED", EventKind::PagesRearranged),
    ] {
        expected.insert(name.to_owned(), i64::from(kind.code()));
    }
}

/// The enumerations this ABI *takes*, which refuse a number they do not define.
#[expect(
    clippy::too_many_lines,
    reason = "one block per enumeration a caller passes in, and the count is the ABI's. Splitting \
              it would put half the header's constants in another function and lose what this \
              hand-written map is for: a second statement of every number, made independently"
)]
fn the_argument_enumerations(expected: &mut BTreeMap<String, i64>) {
    for (name, kind) in [
        ("QUORRA_PAGE_INDEX", PageTargetKind::Index),
        ("QUORRA_PAGE_FIRST", PageTargetKind::First),
        ("QUORRA_PAGE_LAST", PageTargetKind::Last),
        ("QUORRA_PAGE_NEXT", PageTargetKind::Next),
        ("QUORRA_PAGE_PREVIOUS", PageTargetKind::Previous),
        ("QUORRA_PAGE_RELATIVE", PageTargetKind::Relative),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_ZOOM_FIT_PAGE", viewer_ffi::ZoomKind::FitPage),
        ("QUORRA_ZOOM_FIT_WIDTH", viewer_ffi::ZoomKind::FitWidth),
        ("QUORRA_ZOOM_FIT_HEIGHT", viewer_ffi::ZoomKind::FitHeight),
        ("QUORRA_ZOOM_SCALE", viewer_ffi::ZoomKind::Scale),
        ("QUORRA_ZOOM_IN", viewer_ffi::ZoomKind::In),
        ("QUORRA_ZOOM_OUT", viewer_ffi::ZoomKind::Out),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    // The enumerations of ADR 0346, each read off its own discriminant rather than written twice.
    for (name, kind) in [
        ("QUORRA_POINTER_MOVED", PointerKind::Moved),
        ("QUORRA_POINTER_PRESSED", PointerKind::Pressed),
        ("QUORRA_POINTER_DRAGGED", PointerKind::Dragged),
        ("QUORRA_POINTER_RELEASED", PointerKind::Released),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_SELECT_ALL", SelectKind::All),
        ("QUORRA_SELECT_NONE", SelectKind::None),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_FOCUS_NEXT", FocusKind::Next),
        ("QUORRA_FOCUS_PREVIOUS", FocusKind::Previous),
        ("QUORRA_FOCUS_NONE", FocusKind::None),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_RESTRICT_ON", RestrictKind::On),
        ("QUORRA_RESTRICT_OFF", RestrictKind::Off),
        // `CLAUDE.md`'s other two levels, each with the event and the entry point that answer it
        // (ADR 0814).
        ("QUORRA_RESTRICT_ASK", RestrictKind::Ask),
        ("QUORRA_RESTRICT_WARN", RestrictKind::Warn),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    // And the one value in that space that is *not* a level: the absence of one, taken by the
    // document-scoped entry point alone (ADR 1145). Written here in the same commit as the
    // `#define`, for the reason the `QUORRA_EVENT_SEARCHED` row above records.
    expected.insert(
        "QUORRA_RESTRICT_INHERIT".to_owned(),
        i64::from(viewer_ffi::abi::QUORRA_RESTRICT_INHERIT),
    );
    // Chapter 27's `text-align` on a rich note's paragraph, as `quorra_rich_paragraph` carries it
    // (ADR 1655).
    for (name, value) in [
        (
            "QUORRA_RICH_ALIGN_NONE",
            viewer_ffi::abi::QUORRA_RICH_ALIGN_NONE,
        ),
        (
            "QUORRA_RICH_ALIGN_LEFT",
            viewer_ffi::abi::QUORRA_RICH_ALIGN_LEFT,
        ),
        (
            "QUORRA_RICH_ALIGN_CENTRE",
            viewer_ffi::abi::QUORRA_RICH_ALIGN_CENTRE,
        ),
        (
            "QUORRA_RICH_ALIGN_RIGHT",
            viewer_ffi::abi::QUORRA_RICH_ALIGN_RIGHT,
        ),
        (
            "QUORRA_RICH_ALIGN_JUSTIFY",
            viewer_ffi::abi::QUORRA_RICH_ALIGN_JUSTIFY,
        ),
        (
            "QUORRA_RICH_TAB_LEFT",
            viewer_ffi::abi::QUORRA_RICH_TAB_LEFT,
        ),
        (
            "QUORRA_RICH_TAB_CENTRE",
            viewer_ffi::abi::QUORRA_RICH_TAB_CENTRE,
        ),
        (
            "QUORRA_RICH_TAB_RIGHT",
            viewer_ffi::abi::QUORRA_RICH_TAB_RIGHT,
        ),
        (
            "QUORRA_RICH_TAB_DECIMAL",
            viewer_ffi::abi::QUORRA_RICH_TAB_DECIMAL,
        ),
        (
            "QUORRA_RICH_TAB_AFTER",
            viewer_ffi::abi::QUORRA_RICH_TAB_AFTER,
        ),
        (
            "QUORRA_RICH_TAB_BEFORE",
            viewer_ffi::abi::QUORRA_RICH_TAB_BEFORE,
        ),
        (
            "QUORRA_RICH_LEADER_NONE",
            viewer_ffi::abi::QUORRA_RICH_LEADER_NONE,
        ),
        (
            "QUORRA_RICH_LEADER_DOTS",
            viewer_ffi::abi::QUORRA_RICH_LEADER_DOTS,
        ),
        (
            "QUORRA_RICH_LEADER_RULE",
            viewer_ffi::abi::QUORRA_RICH_LEADER_RULE,
        ),
        (
            "QUORRA_RICH_LEADER_CONTENT",
            viewer_ffi::abi::QUORRA_RICH_LEADER_CONTENT,
        ),
        (
            "QUORRA_RICH_RULE_SOLID",
            viewer_ffi::abi::QUORRA_RICH_RULE_SOLID,
        ),
        (
            "QUORRA_RICH_RULE_DASHED",
            viewer_ffi::abi::QUORRA_RICH_RULE_DASHED,
        ),
        (
            "QUORRA_RICH_RULE_DOTTED",
            viewer_ffi::abi::QUORRA_RICH_RULE_DOTTED,
        ),
    ] {
        expected.insert(name.to_owned(), i64::from(value));
    }
    // Which operation a level is being set for: `CLAUDE.md`'s four levels, one restriction at a
    // time (ADR 1144).
    for (name, kind) in [
        ("QUORRA_RESTRICTED_COPY", viewer_ffi::RestrictedKind::Copy),
        (
            "QUORRA_RESTRICTED_ANNOTATE",
            viewer_ffi::RestrictedKind::Annotate,
        ),
        (
            "QUORRA_RESTRICTED_FILL",
            viewer_ffi::RestrictedKind::FillInForm,
        ),
        ("QUORRA_RESTRICTED_PRINT", viewer_ffi::RestrictedKind::Print),
        (
            "QUORRA_RESTRICTED_MODIFY",
            viewer_ffi::RestrictedKind::Modify,
        ),
        (
            "QUORRA_RESTRICTED_ASSEMBLE",
            viewer_ffi::RestrictedKind::Assemble,
        ),
        (
            "QUORRA_RESTRICTED_PROCESS",
            viewer_ffi::RestrictedKind::Process,
        ),
        (
            "QUORRA_RESTRICTED_PRINT_QUALITY",
            viewer_ffi::RestrictedKind::PrintFaithfully,
        ),
        // Table 286's /TF (ADR 1961).
        ("QUORRA_RESTRICTED_MEDIA", viewer_ffi::RestrictedKind::Media),
        // XFA 3.3 page 402's `cancelAction` under `preSave` (ADR 2763).
        ("QUORRA_RESTRICTED_SAVE", viewer_ffi::RestrictedKind::Save),
        (
            "QUORRA_RESTRICTED_ENFORCE",
            viewer_ffi::RestrictedKind::Enforce,
        ),
        // Table 227's and Table 167's `ReadOnly`, and Table 99's `/Locked` (ADRs 4007, 4008).
        (
            "QUORRA_RESTRICTED_READ_ONLY",
            viewer_ffi::RestrictedKind::ReadOnly,
        ),
        (
            "QUORRA_RESTRICTED_LOCKED_LAYER",
            viewer_ffi::RestrictedKind::LockedLayer,
        ),
        (
            "QUORRA_RESTRICTED_CERTIFIED",
            viewer_ffi::RestrictedKind::Certified,
        ),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    // §12.8.1's third question: what a reader does where §12.8.4's material settles nothing about
    // revocation, which `quorra_trust_anchors` takes beside the anchors themselves (ADR 1076).
    for (name, kind) in [
        (
            "QUORRA_ACCEPT_REVOCATION_MUST_BE_GOOD",
            AcceptKind::RevocationMustBeGood,
        ),
        (
            "QUORRA_ACCEPT_UNKNOWN_REVOCATION",
            AcceptKind::UnknownRevocationAccepted,
        ),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    // §7.11.4.1's two homes, which is what `quorra_attach` chooses between.
    for (name, kind) in [
        ("QUORRA_ATTACH_DOCUMENT", AttachKind::Document),
        ("QUORRA_ATTACH_PAGE", AttachKind::Page),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_PRESENT_OFF", PresentKind::Off),
        ("QUORRA_PRESENT_ON", PresentKind::On),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    // Table 29's six arrangements, in the order that table states them.
    for (name, kind) in [
        (
            "QUORRA_LAYOUT_SINGLE_PAGE",
            viewer_ffi::LayoutKind::SinglePage,
        ),
        (
            "QUORRA_LAYOUT_ONE_COLUMN",
            viewer_ffi::LayoutKind::OneColumn,
        ),
        (
            "QUORRA_LAYOUT_TWO_COLUMN_LEFT",
            viewer_ffi::LayoutKind::TwoColumnLeft,
        ),
        (
            "QUORRA_LAYOUT_TWO_COLUMN_RIGHT",
            viewer_ffi::LayoutKind::TwoColumnRight,
        ),
        (
            "QUORRA_LAYOUT_TWO_PAGE_LEFT",
            viewer_ffi::LayoutKind::TwoPageLeft,
        ),
        (
            "QUORRA_LAYOUT_TWO_PAGE_RIGHT",
            viewer_ffi::LayoutKind::TwoPageRight,
        ),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_DELEGATE_DRAWN", DelegateKind::Drawn),
        ("QUORRA_DELEGATE_DELEGATED", DelegateKind::Delegated),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_MARKUP_HIGHLIGHT", MarkupKind::Highlight),
        ("QUORRA_MARKUP_UNDERLINE", MarkupKind::Underline),
        ("QUORRA_MARKUP_STRIKE_OUT", MarkupKind::StrikeOut),
        ("QUORRA_MARKUP_SQUIGGLY", MarkupKind::Squiggly),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_PURPOSE_IMPORT_DATA", PurposeKind::ImportData),
        ("QUORRA_PURPOSE_TARGET_ROOT", PurposeKind::TargetRoot),
        (
            "QUORRA_PURPOSE_REMOTE_DOCUMENT",
            PurposeKind::RemoteDocument,
        ),
        ("QUORRA_PURPOSE_NAMED_PAGE", PurposeKind::NamedPage),
        (
            "QUORRA_PURPOSE_THREAD_DOCUMENT",
            PurposeKind::ThreadDocument,
        ),
        (
            "QUORRA_PURPOSE_LAUNCH_DOCUMENT",
            PurposeKind::LaunchDocument,
        ),
    ] {
        expected.insert(name.to_owned(), i64::from(kind.code()));
    }
    // Table 164's two two-valued entries, which `quorra_event_transition` answers as numbers.
    for (name, value) in [
        ("QUORRA_DIMENSION_HORIZONTAL", 0),
        ("QUORRA_DIMENSION_VERTICAL", 1),
        ("QUORRA_MOTION_INWARD", 0),
        ("QUORRA_MOTION_OUTWARD", 1),
    ] {
        expected.insert(name.to_owned(), value);
    }
}

/// The enumerations this ABI *answers with*, each named and each with a count of its own.
fn the_answered_enumerations(expected: &mut BTreeMap<String, i64>) {
    expected.insert(
        "QUORRA_FORMAT_RGBA8".to_owned(),
        i64::from(PixelFormat::Rgba8.code()),
    );
    for (name, kind) in [
        ("QUORRA_CONTROL_ENTRY", ControlKind::Entry),
        ("QUORRA_CONTROL_CHECK", ControlKind::Check),
        ("QUORRA_CONTROL_RADIO", ControlKind::Radio),
        ("QUORRA_CONTROL_PUSH", ControlKind::Push),
        ("QUORRA_CONTROL_COMBO", ControlKind::Combo),
        ("QUORRA_CONTROL_LIST", ControlKind::List),
        ("QUORRA_CONTROL_SIGNATURE", ControlKind::Signature),
        ("QUORRA_CONTROL_UNSTATED", ControlKind::Unstated),
    ] {
        expected.insert(name.to_owned(), i64::from(kind.code()));
    }
    expected.insert(
        "QUORRA_CONTROL_KIND_COUNT".to_owned(),
        i64::from(ControlKind::COUNT),
    );
    for (name, kind) in [
        ("QUORRA_ROW_ACTIVATE", RowKind::Activate),
        ("QUORRA_ROW_TOGGLE", RowKind::Toggle),
        ("QUORRA_ROW_EXTRACT", RowKind::Extract),
        ("QUORRA_ROW_INERT", RowKind::Inert),
        ("QUORRA_ROW_SHOW_CHANGE", RowKind::ShowChange),
        ("QUORRA_ROW_BACK_TO", RowKind::BackTo),
        ("QUORRA_ROW_TAKE_OUT", RowKind::TakeOut),
        ("QUORRA_ROW_COPY_CHANGES", RowKind::CopyChanges),
        ("QUORRA_ROW_TYPE", RowKind::Type),
        ("QUORRA_ROW_SAY", RowKind::Say),
        ("QUORRA_ROW_SAVE_KNOWN", RowKind::SaveKnown),
    ] {
        expected.insert(name.to_owned(), i64::from(kind.code()));
    }
    expected.insert(
        "QUORRA_ROW_KIND_COUNT".to_owned(),
        i64::from(RowKind::COUNT),
    );
    // §14.8.2.5's two content orders, and there is deliberately no `_COUNT` beside them: the
    // clause defines exactly two, so the guard the other answered enumerations carry against
    // growing under a compiled caller has nothing here to guard (ADR 0519).
    for (name, kind) in [
        ("QUORRA_ORDER_LOGICAL", OrderKind::Logical),
        ("QUORRA_ORDER_PAGE_CONTENT", OrderKind::PageContent),
    ] {
        expected.insert(name.to_owned(), i64::from(kind.code()));
    }
    for (name, kind) in [
        ("QUORRA_TEXT_QUALIFIED", TextKind::Qualified),
        ("QUORRA_TEXT_SHOWN", TextKind::Shown),
        ("QUORRA_TEXT_PARTIAL", TextKind::Partial),
        ("QUORRA_TEXT_LABEL", TextKind::Label),
        ("QUORRA_TEXT_EXPORT", TextKind::Export),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
}

/// What the eight commands RFC 0010 section 3.1 priced take, and what the events they answer are
/// read as (ADRs 2060, 2061).
///
/// **No `_COUNT` beside any of them**, for the content orders' reason: Table 240 bit 4 states two
/// methods, and Adobe's reference states `app.alert`'s four icons, four button sets and four
/// buttons as fixed numbers, so there is nothing for a count to guard; the enumerations a caller
/// *passes* refuse a number they do not define with `QUORRA_WRONG_KIND`.
fn the_eight_commands(expected: &mut BTreeMap<String, i64>) {
    let mut put = |name: &str, value: i64| {
        expected.insert(name.to_owned(), value);
    };
    put("QUORRA_OVERSIZE_REFUSED", OversizeKind::Refused as i64);
    put("QUORRA_OVERSIZE_LISTED", OversizeKind::Listed as i64);
    put(
        "QUORRA_ANSWERED_SUBMISSION",
        AnsweredKind::Submission as i64,
    );
    put("QUORRA_ANSWERED_IMPORT", AnsweredKind::Import as i64);
    put("QUORRA_DATA_FDF", DataFormatKind::Fdf as i64);
    put("QUORRA_DATA_XFDF", DataFormatKind::Xfdf as i64);
    put("QUORRA_DATA_OTHER", DataFormatKind::Other as i64);
    put("QUORRA_METHOD_GET", MethodKind::Get as i64);
    put("QUORRA_METHOD_POST", MethodKind::Post as i64);
    put("QUORRA_SCRIPTS_OFF", ScriptsKind::Off as i64);
    put("QUORRA_SCRIPTS_ASK", ScriptsKind::Ask as i64);
    put("QUORRA_SCRIPTS_WARN", ScriptsKind::Warn as i64);
    put("QUORRA_SCRIPTS_ON", ScriptsKind::On as i64);
    put(
        "QUORRA_SCRIPT_QUESTION_ALERT",
        ScriptQuestionKind::Alert as i64,
    );
    put(
        "QUORRA_SCRIPT_QUESTION_RESPONSE",
        ScriptQuestionKind::Response as i64,
    );
    put("QUORRA_SCRIPT_TEXT_MESSAGE", ScriptTextKind::Message as i64);
    put("QUORRA_SCRIPT_TEXT_TITLE", ScriptTextKind::Title as i64);
    put("QUORRA_SCRIPT_TEXT_DEFAULT", ScriptTextKind::Default as i64);
    put("QUORRA_SCRIPT_TEXT_LABEL", ScriptTextKind::Label as i64);
    put("QUORRA_ALERT_ICON_ERROR", AlertIconKind::Error as i64);
    put("QUORRA_ALERT_ICON_WARNING", AlertIconKind::Warning as i64);
    put("QUORRA_ALERT_ICON_QUESTION", AlertIconKind::Question as i64);
    put("QUORRA_ALERT_ICON_STATUS", AlertIconKind::Status as i64);
    put("QUORRA_ALERT_BUTTONS_OK", AlertButtonsKind::Ok as i64);
    put(
        "QUORRA_ALERT_BUTTONS_OK_CANCEL",
        AlertButtonsKind::OkCancel as i64,
    );
    put(
        "QUORRA_ALERT_BUTTONS_YES_NO",
        AlertButtonsKind::YesNo as i64,
    );
    put(
        "QUORRA_ALERT_BUTTONS_YES_NO_CANCEL",
        AlertButtonsKind::YesNoCancel as i64,
    );
    put("QUORRA_ALERT_BUTTON_OK", AlertButtonKind::Ok as i64);
    put("QUORRA_ALERT_BUTTON_CANCEL", AlertButtonKind::Cancel as i64);
    put("QUORRA_ALERT_BUTTON_NO", AlertButtonKind::No as i64);
    put("QUORRA_ALERT_BUTTON_YES", AlertButtonKind::Yes as i64);
    put(
        "QUORRA_SCRIPT_ANSWER_PRESSED",
        ScriptAnswerKind::Pressed as i64,
    );
    put("QUORRA_SCRIPT_ANSWER_TYPED", ScriptAnswerKind::Typed as i64);
    put(
        "QUORRA_SCRIPT_ANSWER_UNANSWERABLE",
        ScriptAnswerKind::Unanswerable as i64,
    );
}

/// `quorra_key_press`'s keys and the acts it answers with, each with its count (ADR 2072).
///
/// The names are spelled out here, as every enumeration above is, rather than derived from the
/// library's: what is being checked is that the *published* name carries the library's number.
#[expect(
    clippy::too_many_lines,
    reason = "one line for each name the header publishes"
)]
fn the_keyboard(expected: &mut BTreeMap<String, i64>) {
    for (name, kind) in [
        ("A", KeyKind::A),
        ("C", KeyKind::C),
        ("F", KeyKind::F),
        ("H", KeyKind::H),
        ("K", KeyKind::K),
        ("L", KeyKind::L),
        ("M", KeyKind::M),
        ("O", KeyKind::O),
        ("P", KeyKind::P),
        ("R", KeyKind::R),
        ("S", KeyKind::S),
        ("T", KeyKind::T),
        ("W", KeyKind::W),
        ("Y", KeyKind::Y),
        ("Z", KeyKind::Z),
        ("ZERO", KeyKind::Zero),
        ("PLUS", KeyKind::Plus),
        ("MINUS", KeyKind::Minus),
        ("EQUALS", KeyKind::Equals),
        ("SLASH", KeyKind::Slash),
        ("QUESTION", KeyKind::Question),
        ("ESCAPE", KeyKind::Escape),
        ("TAB", KeyKind::Tab),
        ("SPACE", KeyKind::Space),
        ("ENTER", KeyKind::Enter),
        ("HOME", KeyKind::Home),
        ("END", KeyKind::End),
        ("LEFT", KeyKind::Left),
        ("RIGHT", KeyKind::Right),
        ("UP", KeyKind::Up),
        ("DOWN", KeyKind::Down),
        ("PAGE_UP", KeyKind::PageUp),
        ("PAGE_DOWN", KeyKind::PageDown),
        ("B", KeyKind::B),
        ("E", KeyKind::E),
        ("DELETE", KeyKind::Delete),
        ("D", KeyKind::D),
        ("G", KeyKind::G),
        ("U", KeyKind::U),
        ("ONE", KeyKind::One),
        ("TWO", KeyKind::Two),
        ("NINE", KeyKind::Nine),
        ("COMMA", KeyKind::Comma),
        ("F3", KeyKind::F3),
        ("F4", KeyKind::F4),
        ("F5", KeyKind::F5),
        ("F7", KeyKind::F7),
        ("F9", KeyKind::F9),
        ("Q", KeyKind::Q),
        ("N", KeyKind::N),
        ("J", KeyKind::J),
        ("V", KeyKind::V),
    ] {
        expected.insert(format!("QUORRA_KEY_{name}"), kind as i64);
    }
    expected.insert("QUORRA_KEY_COUNT".to_owned(), i64::from(KeyKind::COUNT));
    for (name, kind) in [
        ("NOTHING", ActKind::Nothing),
        ("SAY", ActKind::Say),
        ("SCROLL_BY", ActKind::ScrollBy),
        ("COPY", ActKind::Copy),
        ("FIND", ActKind::Find),
        ("PANEL", ActKind::Panel),
        ("RESTRICTIONS", ActKind::Restrictions),
        ("NOTICES", ActKind::Notices),
        ("PRESENT", ActKind::Present),
        ("PRINT", ActKind::Print),
        ("ARCHIVE", ActKind::Archive),
        ("CHOOSE_ARCHIVE", ActKind::ChooseArchive),
        ("LEAVE_FULL_SCREEN", ActKind::LeaveFullScreen),
        ("NEXT_LAYOUT", ActKind::NextLayout),
        ("FIT_CONTROLS", ActKind::FitControls),
        ("FREE_TEXT", ActKind::FreeText),
        ("MEASURE", ActKind::Measure),
        ("ABORT_DRAWING", ActKind::AbortDrawing),
        ("NEXT_DOCUMENT", ActKind::NextDocument),
        ("CLOSE_DOCUMENT", ActKind::CloseDocument),
        ("OPEN_DOCUMENT", ActKind::OpenDocument),
        ("SEPARATIONS", ActKind::Separations),
        ("GUIDELINES", ActKind::Guidelines),
        ("TRUSTED_LISTS", ActKind::TrustedLists),
        ("SIGNED_REVISION", ActKind::SignedRevision),
        ("PREFERENCES", ActKind::Preferences),
        ("FETCH_REVOCATION", ActKind::FetchRevocation),
        ("SAVE_REVOCATION", ActKind::SaveRevocation),
        ("STOP_ARCHIVE", ActKind::StopArchive),
        ("ARRANGE", ActKind::Arrange),
        ("DELETE_HELD", ActKind::DeleteHeld),
        ("ATTACH_TO_DOCUMENT", ActKind::AttachToDocument),
        ("ATTACH_TO_PAGE", ActKind::AttachToPage),
        ("DETACH", ActKind::Detach),
        ("FIND_NEXT", ActKind::FindNext),
        ("FIND_PREVIOUS", ActKind::FindPrevious),
        ("SHOW_PANEL", ActKind::ShowPanel),
        ("LAYOUT", ActKind::Layout),
        ("FIND_COMMAND", ActKind::FindCommand),
        ("SAVE_COPY", ActKind::SaveCopy),
        ("SAID", ActKind::Said),
        ("GO_TO_PAGE", ActKind::GoToPage),
        ("SHOW_CHANGES", ActKind::ShowChanges),
        ("CLEAN_COPY", ActKind::CleanCopy),
        ("EARLIER_STATES", ActKind::EarlierStates),
        ("LOCKED_COPY", ActKind::LockedCopy),
        ("UNLOCKED_COPY", ActKind::UnlockedCopy),
        ("OPEN_RECENT", ActKind::OpenRecent),
        ("COPY_FOR_PEOPLE", ActKind::CopyForPeople),
        ("MAKE_SMALLER", ActKind::MakeSmaller),
        ("NEXT_ERRAND", ActKind::NextErrand),
        ("PAGE_RANGE", ActKind::PageRange),
    ] {
        expected.insert(format!("QUORRA_ACT_{name}"), i64::from(kind.code()));
    }
}

/// What is read of the menus, the row of buttons and its fields, and the bits of their states (ADRs
/// 11172, 11173).
fn the_menus_and_the_tools(expected: &mut BTreeMap<String, i64>) {
    use viewer_ffi::{
        AskedKind, CommandsTextKind, FieldTextKind, ListTextKind, MenuFlags, MenuTextKind,
        MessageKind, MessageTextKind, NoticeTextKind, PlaceKind, ToolsKind, ToolsTextKind,
    };
    for (name, value) in [
        ("MENU_HEADING", MenuTextKind::Heading as i64),
        ("MENU_LABEL", MenuTextKind::Label as i64),
        ("MENU_TIP", MenuTextKind::Tip as i64),
        ("MENU_SUBMENU", MenuTextKind::Submenu as i64),
        ("MENU_SUBMENU_TIP", MenuTextKind::SubmenuTip as i64),
        ("MENU_CHORD", MenuTextKind::Chord as i64),
        ("MENU_PICTURE", MenuTextKind::Picture as i64),
        ("MENU_LARGE_PICTURE", MenuTextKind::LargePicture as i64),
        ("MENU_LINES", MenuTextKind::Lines as i64),
        ("MENU_SUBMENU_PICTURE", MenuTextKind::SubmenuPicture as i64),
        (
            "MENU_SUBMENU_LARGE_PICTURE",
            MenuTextKind::SubmenuLargePicture as i64,
        ),
        ("MENU_SUBMENU_LINES", MenuTextKind::SubmenuLines as i64),
        ("MENU_LINE", i64::from(MenuFlags::LINE)),
        ("MENU_SWITCH", i64::from(MenuFlags::SWITCH)),
        ("MENU_WORDS", i64::from(MenuFlags::WORDS)),
        ("MENU_TOOL", i64::from(MenuFlags::TOOL)),
        ("MENU_HOLDS", i64::from(MenuFlags::HOLDS)),
        ("MENU_STEPS", i64::from(MenuFlags::STEPS)),
        ("MENU_DIMMED", i64::from(MenuFlags::DIMMED)),
        ("MENU_TICKED", i64::from(MenuFlags::TICKED)),
        ("MENU_LIT", i64::from(MenuFlags::LIT)),
        ("TOOLS_ROW", ToolsKind::Row as i64),
        ("TOOLS_BAR", ToolsKind::Bar as i64),
        ("TOOLS_BEHIND", ToolsKind::Behind as i64),
        ("TOOLS_FOOT", ToolsKind::Foot as i64),
        ("PLACE_COMMAND", PlaceKind::Command as i64),
        ("PLACE_MENU", PlaceKind::Menu as i64),
        ("PLACE_PAGE", PlaceKind::Page as i64),
        ("PLACE_SIZE", PlaceKind::Size as i64),
        ("PLACE_TASK", PlaceKind::Task as i64),
        ("PLACE_HAND", PlaceKind::Hand as i64),
        ("PLACE_LINE", PlaceKind::Line as i64),
        ("PLACE_SPACE", PlaceKind::Space as i64),
        ("PLACE_FILE", PlaceKind::File as i64),
        ("PLACE_TABS", PlaceKind::Tabs as i64),
        ("PLACE_SEARCH", PlaceKind::Search as i64),
        ("TOOLS_TEXT_PAGE_TIP", ToolsTextKind::PageTip as i64),
        ("TOOLS_TEXT_SIZE_TIP", ToolsTextKind::SizeTip as i64),
        ("TOOLS_TEXT_TASK_TIP", ToolsTextKind::TaskTip as i64),
        ("TOOLS_TEXT_TASK_NAME", ToolsTextKind::TaskName as i64),
        ("TOOLS_TEXT_TASK_MEANS", ToolsTextKind::TaskMeans as i64),
        ("TOOLS_TEXT_SIZE_NAME", ToolsTextKind::SizeName as i64),
        ("FIELD_PAGE", FieldTextKind::Page as i64),
        ("FIELD_OF", FieldTextKind::Of as i64),
        ("FIELD_SIZE", FieldTextKind::Size as i64),
        ("FIELD_REFUSED", FieldTextKind::Refused as i64),
        ("COMMANDS_BENEATH", CommandsTextKind::Beneath as i64),
        ("COMMANDS_NOTHING", CommandsTextKind::Nothing as i64),
        ("COMMANDS_PROMPT", CommandsTextKind::Prompt as i64),
        ("COMMANDS_KEYS", CommandsTextKind::Keys as i64),
        ("ASKED_AT_POINT", AskedKind::AtPoint as i64),
        ("ASKED_WITH_THE_KEYBOARD", AskedKind::WithTheKeyboard as i64),
        ("ASKED_AT_TAB", AskedKind::AtTab as i64),
        ("ASKED_IN_A_FIELD", AskedKind::InAField as i64),
        ("ASKED_IN_THE_PAGES", AskedKind::InThePages as i64),
        ("MESSAGE_SENTENCE", MessageTextKind::Sentence as i64),
        ("MESSAGE_ALOUD", MessageTextKind::Aloud as i64),
        ("MESSAGE_PICTURE", MessageTextKind::Picture as i64),
        ("MESSAGE_ACT", MessageTextKind::Act as i64),
        ("MESSAGE_MORE", MessageTextKind::More as i64),
        ("MESSAGE_KIND_DECIDE", MessageKind::Decide as i64),
        ("MESSAGE_KIND_MAY_BE_WRONG", MessageKind::MayBeWrong as i64),
        ("MESSAGE_KIND_CAN_BE_DONE", MessageKind::CanBeDone as i64),
        ("MESSAGE_KIND_DONE", MessageKind::Done as i64),
        ("STANDS_DONE", viewer_ffi::StandsKind::Done as i64),
        (
            "STANDS_TAKEN_BACK",
            viewer_ffi::StandsKind::TakenBack as i64,
        ),
        ("STANDS_TAKEN_OUT", viewer_ffi::StandsKind::TakenOut as i64),
        ("CAME_NOT_HERE", viewer_ffi::CameKind::NotHere as i64),
        ("CAME_HERE", viewer_ffi::CameKind::Here as i64),
        (
            "CAME_BACK_TO_THE_PAGE",
            viewer_ffi::CameKind::BackToThePage as i64,
        ),
        ("NOTICE_DOCUMENT", NoticeTextKind::Document as i64),
        ("NOTICE_SENTENCE", NoticeTextKind::Sentence as i64),
        ("NOTICE_WORDS", NoticeTextKind::Words as i64),
        ("LIST_TITLE", ListTextKind::Title as i64),
        ("LIST_ABOUT", ListTextKind::About as i64),
        ("LIST_GO", ListTextKind::Go as i64),
        ("LIST_ROW", ListTextKind::Row as i64),
        ("LIST_ROW_SENTENCE", ListTextKind::RowSentence as i64),
    ] {
        expected.insert(format!("QUORRA_{name}"), value);
    }
}

/// What is read of a list of settings, what its rows are (ADR 11419), and what is read of a window without
/// a document (ADR 11443).
fn the_settings(expected: &mut BTreeMap<String, i64>) {
    use viewer_ffi::{ListTextKind, ListedKind, StartTextKind};
    for (name, value) in [
        ("LIST_ROW_VALUE", ListTextKind::RowValue as i64),
        ("LIST_ROW_FIXED", ListTextKind::RowFixed as i64),
        ("LIST_ROW_TEXT", ListTextKind::RowText as i64),
        ("LIST_ROW_EMPTY", ListTextKind::RowEmpty as i64),
        ("LIST_HEADING", ListTextKind::Heading as i64),
        (
            "LIST_HEADING_SENTENCE",
            ListTextKind::HeadingSentence as i64,
        ),
        ("LIST_REFUSED", ListTextKind::Refused as i64),
        ("LIST_PAGE", ListTextKind::Page as i64),
        ("LIST_BACK", ListTextKind::Back as i64),
        ("LIST_BACK_TIP", ListTextKind::BackTip as i64),
        ("LIST_LEADS", ListTextKind::Leads as i64),
        ("LIST_CHOOSE", ListTextKind::Choose as i64),
        ("LIST_CHOOSE_TITLE", ListTextKind::ChooseTitle as i64),
        ("LISTED_CHOICE", ListedKind::Choice as i64),
        ("LISTED_TICK", ListedKind::Tick as i64),
        ("LISTED_PASSWORD", ListedKind::Password as i64),
        ("LISTED_SHOWS", ListedKind::Shows as i64),
        ("LISTED_MORE", ListedKind::More as i64),
        ("LISTED_WORDS", ListedKind::Words as i64),
        ("LISTED_SWITCH", ListedKind::Switch as i64),
        ("LISTED_TEXT", ListedKind::Text as i64),
        ("LISTED_NUMBER", ListedKind::Number as i64),
        ("LISTED_FOLDER", ListedKind::Folder as i64),
        ("LIST_OTHER", ListTextKind::Other as i64),
        ("LIST_CHOOSE_ENDINGS", ListTextKind::ChooseEndings as i64),
        ("LISTED_GONE", ListedKind::Gone as i64),
        ("START_OPEN", StartTextKind::Open as i64),
        ("START_DROP_HERE", StartTextKind::DropHere as i64),
        ("START_SAYS", StartTextKind::Says as i64),
        ("START_LAST_FILES", StartTextKind::LastFiles as i64),
        ("START_LAST_TIME", StartTextKind::LastTime as i64),
        ("START_FORGET_ONE", StartTextKind::ForgetOne as i64),
        ("START_FORGET_ALL", StartTextKind::ForgetAll as i64),
        ("START_ROW", StartTextKind::Row as i64),
        ("START_ROW_SENTENCE", StartTextKind::RowSentence as i64),
        ("START_ROW_PLACE", StartTextKind::RowPlace as i64),
        ("START_SAID", StartTextKind::Said as i64),
        ("START_DO_NOT_REMEMBER", StartTextKind::DoNotRemember as i64),
        ("START_LOOK_FOR_IT", StartTextKind::LookForIt as i64),
        ("START_LOOK_TITLE", StartTextKind::LookTitle as i64),
        ("START_LOOK_FOLDER", StartTextKind::LookFolder as i64),
        ("START_SEARCH", StartTextKind::Search as i64),
        ("START_NONE_FOUND", StartTextKind::NoneFound as i64),
    ] {
        expected.insert(format!("QUORRA_{name}"), value);
    }
}

/// What an element told to an assistive technology is, what holds of it, and what can be read and asked of
/// it (ADR 11634).
fn what_is_told(expected: &mut BTreeMap<String, i64>) {
    use viewer_accessibility::told::Kind;
    use viewer_ffi::{Accessible, AccessibleActKind, AccessibleTextKind, AccessibleUnitKind};
    for (name, value) in [
        ("KIND_GROUP", Kind::Group as i64),
        ("KIND_PAGE", Kind::Page as i64),
        ("KIND_STATUS", Kind::Status as i64),
        ("KIND_REGION", Kind::Region as i64),
        ("KIND_HEADING", Kind::Heading as i64),
        ("KIND_PARAGRAPH", Kind::Paragraph as i64),
        ("KIND_WORDS", Kind::Words as i64),
        ("KIND_LINK", Kind::Link as i64),
        ("KIND_PICTURE", Kind::Picture as i64),
        ("KIND_FORMULA", Kind::Formula as i64),
        ("KIND_LIST", Kind::List as i64),
        ("KIND_LIST_ITEM", Kind::ListItem as i64),
        ("KIND_TABLE", Kind::Table as i64),
        ("KIND_ROW", Kind::Row as i64),
        ("KIND_CELL", Kind::Cell as i64),
        ("KIND_ROW_HEADER", Kind::RowHeader as i64),
        ("KIND_COLUMN_HEADER", Kind::ColumnHeader as i64),
        ("KIND_BUTTON", Kind::Button as i64),
        ("KIND_CHECK_BOX", Kind::CheckBox as i64),
        ("KIND_RADIO_BUTTON", Kind::RadioButton as i64),
        ("KIND_TEXT_FIELD", Kind::TextField as i64),
        ("KIND_PASSWORD", Kind::Password as i64),
        ("KIND_LIST_BOX", Kind::ListBox as i64),
        ("KIND_COMBO_BOX", Kind::ComboBox as i64),
        ("KIND_CHOICE", Kind::Choice as i64),
        ("KIND_COUNT", i64::from(Kind::COUNT)),
        ("IS_PLACED", i64::from(Accessible::PLACED)),
        ("IS_PRESSES", i64::from(Accessible::PRESSES)),
        ("IS_TICKS", i64::from(Accessible::TICKS)),
        ("IS_TICKED", i64::from(Accessible::TICKED)),
        ("IS_NEITHER", i64::from(Accessible::NEITHER)),
        ("IS_READ_ONLY", i64::from(Accessible::READ_ONLY)),
        ("IS_REQUIRED", i64::from(Accessible::REQUIRED)),
        ("IS_MANY", i64::from(Accessible::MANY)),
        ("IS_CHOICE", i64::from(Accessible::CHOICE)),
        ("IS_CHOSEN", i64::from(Accessible::CHOSEN)),
        ("IS_REPEATED", i64::from(Accessible::REPEATED)),
        ("IS_ANNOTATION", i64::from(Accessible::ANNOTATION)),
        ("NAME", AccessibleTextKind::Name as i64),
        ("VALUE", AccessibleTextKind::Value as i64),
        ("DESCRIPTION", AccessibleTextKind::Description as i64),
        ("LANGUAGE", AccessibleTextKind::Language as i64),
        ("ADDRESS", AccessibleTextKind::Address as i64),
        ("TEXT", AccessibleTextKind::Text as i64),
        ("BY_WORD", AccessibleUnitKind::Word as i64),
        ("BY_LINE", AccessibleUnitKind::Line as i64),
        ("BY_PARAGRAPH", AccessibleUnitKind::Paragraph as i64),
        ("ACT_PRESS", AccessibleActKind::Press as i64),
        ("ACT_SHOW", AccessibleActKind::Show as i64),
    ] {
        expected.insert(format!("QUORRA_ACCESSIBLE_{name}"), value);
    }
}

/// The texts, fields and buttons of a note's box, what becomes of the bar at the marked words
/// (ADR 11421), and the texts and lines of the strip of signatures (ADR 11471). The fields are what `NoteBox::field` answers.
fn the_box_of_a_note(expected: &mut BTreeMap<String, i64>) {
    use viewer_ffi::{BarKind, BoxButtonKind, BoxTextKind, SignaturesLineKind, SignaturesTextKind};
    for (name, value) in [
        ("BOX_NAME", BoxTextKind::Name as i64),
        ("BOX_WHO", BoxTextKind::Who as i64),
        ("BOX_WHEN", BoxTextKind::When as i64),
        ("BOX_WORDS", BoxTextKind::Words as i64),
        ("BOX_STATES", BoxTextKind::States as i64),
        ("BOX_MORE", BoxTextKind::More as i64),
        ("BOX_FIELD_LABEL", BoxTextKind::FieldLabel as i64),
        ("BOX_FIELD_TEXT", BoxTextKind::FieldText as i64),
        ("BOX_ANSWER_WHO", BoxTextKind::AnswerWho as i64),
        ("BOX_ANSWER_WHEN", BoxTextKind::AnswerWhen as i64),
        ("BOX_ANSWER_WORDS", BoxTextKind::AnswerWords as i64),
        ("BOX_ANSWER_STATES", BoxTextKind::AnswerStates as i64),
        ("BOX_BUTTON_LABEL", BoxTextKind::ButtonLabel as i64),
        ("BOX_BUTTON_TIP", BoxTextKind::ButtonTip as i64),
        ("BOX_FIELD_NONE", 0),
        ("BOX_FIELD_LINES", 1),
        ("BOX_FIELD_LINE", 2),
        ("BOX_BUTTON_REPLY", BoxButtonKind::Reply as i64),
        ("BOX_BUTTON_DONE", BoxButtonKind::Done as i64),
        ("BOX_BUTTON_CHANGE", BoxButtonKind::Change as i64),
        ("BOX_BUTTON_KEEP", BoxButtonKind::Keep as i64),
        ("BOX_BUTTON_CLOSE", BoxButtonKind::Close as i64),
        ("BOX_BUTTON_SHOW_SIGNED", BoxButtonKind::ShowSigned as i64),
        ("MARKED_BAR_GOES", BarKind::Goes as i64),
        ("MARKED_BAR_COMES", BarKind::Comes as i64),
        ("MARKED_BAR_ENTERED", BarKind::Entered as i64),
        ("SIGNATURE_STRIP_NAME", SignaturesTextKind::Name as i64),
        (
            "SIGNATURE_STRIP_HEADING",
            SignaturesTextKind::Heading as i64,
        ),
        ("SIGNATURE_STRIP_UNDER", SignaturesTextKind::Under as i64),
        (
            "SIGNATURE_STRIP_SENTENCE",
            SignaturesTextKind::Sentence as i64,
        ),
        ("SIGNATURE_STRIP_NEWS", SignaturesTextKind::News as i64),
        (
            "SIGNATURE_STRIP_LINES_EDGE",
            SignaturesLineKind::Edge as i64,
        ),
        (
            "SIGNATURE_STRIP_LINES_SYMBOL",
            SignaturesLineKind::Symbol as i64,
        ),
        (
            "SIGNATURE_STRIP_LINES_OVER",
            SignaturesLineKind::Over as i64,
        ),
    ] {
        expected.insert(format!("QUORRA_{name}"), value);
    }
}

/// A page that is not drawn yet.
fn a_page_to_come() -> viewer_host::smaller::Picture {
    viewer_host::smaller::Picture {
        number: 0,
        drawn: None,
        original: false,
    }
}

/// What is read of the dialogue of *Make Smaller…*, and what its rows are (ADR 11588).
fn the_smaller(expected: &mut BTreeMap<String, i64>) {
    use viewer_ffi::SmallerTextKind;
    use viewer_host::smaller::Kind;
    let shade = (0, 0, 0);
    for (name, value) in [
        ("TITLE", SmallerTextKind::Title as i64),
        ("ABOUT", SmallerTextKind::About as i64),
        ("SAYS", SmallerTextKind::Says as i64),
        ("GO", SmallerTextKind::Go as i64),
        ("STOP", SmallerTextKind::Stop as i64),
        ("CLOSE", SmallerTextKind::Close as i64),
        ("ROW", SmallerTextKind::Row as i64),
        ("VALUE", SmallerTextKind::Value as i64),
        ("SENTENCE", SmallerTextKind::Sentence as i64),
        ("TYPED", SmallerTextKind::Typed as i64),
        ("ALOUD", SmallerTextKind::Aloud as i64),
    ] {
        expected.insert(format!("QUORRA_SMALLER_{name}"), value);
    }
    for (name, kind) in [
        ("BAR", Kind::Bar(Vec::new())),
        ("PART", Kind::Part { open: false, shade }),
        ("REST", Kind::Rest { shade }),
        ("ONE", Kind::One),
        ("CHOICE", Kind::Choice { on: false, of: 0 }),
        ("LINE", Kind::Line(String::new())),
        ("TICK", Kind::Tick(false)),
        ("MORE", Kind::More(false)),
        ("WORDS", Kind::Words),
        ("BARRED", Kind::Barred),
        ("OPENS", Kind::Opens { back: false }),
        ("PICTURE", Kind::Picture(a_page_to_come())),
    ] {
        expected.insert(
            format!("QUORRA_SMALLER_KIND_{name}"),
            i64::from(kind.number()),
        );
    }
}

/// What is read of an errand, and what the caller's program can do with a written file (ADR 11659).
fn the_errands(expected: &mut BTreeMap<String, i64>) {
    use viewer_ffi::{ErrandTextKind, HAND_GOES_ON, HAND_SENDS, HAND_SHOWS, OwedKind, WorkKind};
    for (name, value) in [
        ("ERRAND_SENTENCE", ErrandTextKind::Sentence as i64),
        ("ERRAND_ASKS_FOR", ErrandTextKind::AsksFor as i64),
        ("ERRAND_WORD", ErrandTextKind::Word as i64),
        ("ERRAND_HEADING", ErrandTextKind::Heading as i64),
        ("ERRAND_WORKS", ErrandTextKind::Works as i64),
        ("ERRAND_STOP", ErrandTextKind::Stop as i64),
        ("ERRAND_ONE_AT_A_TIME", ErrandTextKind::OneAtATime as i64),
        ("WORK_NOTHING", WorkKind::Nothing as i64),
        ("WORK_ARCHIVE", WorkKind::Archive as i64),
        ("WORK_COPY", WorkKind::Copy as i64),
        ("HAND_SHOWS", i64::from(HAND_SHOWS)),
        ("HAND_SENDS", i64::from(HAND_SENDS)),
        ("HAND_GOES_ON", i64::from(HAND_GOES_ON)),
    ] {
        expected.insert(format!("QUORRA_{name}"), value);
    }
    for (name, kind) in [
        ("SHOW_FILE", OwedKind::ShowFile),
        ("SEND_FILE", OwedKind::SendFile),
        ("BEGIN_ERRAND", OwedKind::BeginErrand),
    ] {
        expected.insert(format!("QUORRA_OWED_{name}"), i64::from(kind.code()));
    }
}

/// What is read of the find bar, of the list of finds and of a row of it (ADR 11513).
fn the_finds(expected: &mut BTreeMap<String, i64>) {
    use viewer_ffi::{FindBarTextKind, FindTextKind, FindsTextKind};
    for (name, value) in [
        ("FIND_BAR_WHOLE_WORDS", FindBarTextKind::WholeWords as i64),
        (
            "FIND_BAR_WHOLE_WORDS_TIP",
            FindBarTextKind::WholeWordsTip as i64,
        ),
        (
            "FIND_BAR_SAME_CAPITALS",
            FindBarTextKind::SameCapitals as i64,
        ),
        (
            "FIND_BAR_SAME_CAPITALS_TIP",
            FindBarTextKind::SameCapitalsTip as i64,
        ),
        ("FIND_BAR_LIST", FindBarTextKind::List as i64),
        ("FIND_BAR_LIST_TIP", FindBarTextKind::ListTip as i64),
        ("FINDS_STATUS", FindsTextKind::Status as i64),
        ("FINDS_LAST_LINE", FindsTextKind::LastLine as i64),
        ("FIND_BEFORE", FindTextKind::Before as i64),
        ("FIND_FOUND", FindTextKind::Found as i64),
        ("FIND_AFTER", FindTextKind::After as i64),
        ("FIND_SPOKEN", FindTextKind::Spoken as i64),
    ] {
        expected.insert(format!("QUORRA_{name}"), value);
    }
}

/// What is read of the list of comments and of a row of it, and what is done to the chosen ones (ADR
/// 11422).
fn the_comments(expected: &mut BTreeMap<String, i64>) {
    use viewer_ffi::{CommentActKind, CommentTextKind, CommentsTextKind};
    for (name, value) in [
        ("COMMENTS_HINT", CommentsTextKind::Hint as i64),
        ("COMMENTS_PIN", CommentsTextKind::Pin as i64),
        ("COMMENTS_PIN_TIP", CommentsTextKind::PinTip as i64),
        ("COMMENTS_PALE", CommentsTextKind::Pale as i64),
        ("COMMENTS_PALE_TIP", CommentsTextKind::PaleTip as i64),
        ("COMMENTS_STATUS", CommentsTextKind::Status as i64),
        ("COMMENTS_SOUGHT", CommentsTextKind::Sought as i64),
        ("COMMENTS_OFFER_LABEL", CommentsTextKind::OfferLabel as i64),
        ("COMMENTS_OFFER_TEXT", CommentsTextKind::OfferText as i64),
        ("COMMENTS_ACT_LABEL", CommentsTextKind::ActLabel as i64),
        ("COMMENTS_ACT_TIP", CommentsTextKind::ActTip as i64),
        ("COMMENT_HEAD", CommentTextKind::Head as i64),
        ("COMMENT_WORDS", CommentTextKind::Words as i64),
        ("COMMENT_MARKED", CommentTextKind::Marked as i64),
        ("COMMENT_SAID", CommentTextKind::Said as i64),
        ("COMMENT_SPOKEN", CommentTextKind::Spoken as i64),
        ("COMMENT_ACT_REPLY", CommentActKind::Reply as i64),
        ("COMMENT_ACT_DONE", CommentActKind::Done as i64),
        ("COMMENT_ACT_CHANGE", CommentActKind::Change as i64),
        ("COMMENT_ACT_DELETE", CommentActKind::Delete as i64),
        ("COMMENT_ACT_ACCEPT", CommentActKind::Accept as i64),
        ("COMMENT_ACT_REJECT", CommentActKind::Reject as i64),
        ("COMMENT_ACT_YELLOW", CommentActKind::Yellow as i64),
        ("COMMENT_ACT_GREEN", CommentActKind::Green as i64),
        ("COMMENT_ACT_BLUE", CommentActKind::Blue as i64),
        ("COMMENT_ACT_RED", CommentActKind::Red as i64),
    ] {
        expected.insert(format!("QUORRA_{name}"), value);
    }
}

/// The ribbon's lists, words, shapes, steps and what its letters reach (ADR 11204).
fn the_ribbon(expected: &mut BTreeMap<String, i64>) {
    use viewer_ffi::{ReachKind, RibbonKind, RibbonStep, RibbonTextKind, ShapeKind};
    for (name, value) in [
        ("RIBBON_LINE", RibbonKind::Line as i64),
        ("RIBBON_FILE", RibbonKind::File as i64),
        ("RIBBON_LARGE", RibbonKind::Large as i64),
        ("RIBBON_SMALL", RibbonKind::Small as i64),
        ("RIBBON_BEHIND", RibbonKind::Behind as i64),
        ("RIBBON_WHOLE", RibbonKind::Whole as i64),
        ("RIBBON_TEXT_TAB_NAME", RibbonTextKind::TabName as i64),
        ("RIBBON_TEXT_TAB_MEANS", RibbonTextKind::TabMeans as i64),
        ("RIBBON_TEXT_TAB_LETTERS", RibbonTextKind::TabLetters as i64),
        ("RIBBON_TEXT_GROUP_NAME", RibbonTextKind::GroupName as i64),
        ("RIBBON_TEXT_GROUP_LINES", RibbonTextKind::GroupLines as i64),
        ("RIBBON_TEXT_FILE_NAME", RibbonTextKind::FileName as i64),
        ("RIBBON_TEXT_FILE_MEANS", RibbonTextKind::FileMeans as i64),
        (
            "RIBBON_TEXT_FILE_LETTERS",
            RibbonTextKind::FileLetters as i64,
        ),
        ("SHAPE_LARGE", ShapeKind::Large as i64),
        ("SHAPE_SMALL", ShapeKind::Small as i64),
        ("SHAPE_ONE", ShapeKind::One as i64),
        ("SHAPE_MORE", ShapeKind::More as i64),
        ("REACH_COMMAND", ReachKind::Command as i64),
        ("REACH_MENU", ReachKind::Menu as i64),
        ("REACH_GROUP", ReachKind::Group as i64),
        ("STEP_PRESS_TAB", RibbonStep::PressTab as i64),
        ("STEP_REACH_TAB", RibbonStep::ReachTab as i64),
        ("STEP_FOLD", RibbonStep::Fold as i64),
        ("STEP_PUT_AWAY", RibbonStep::PutAway as i64),
        ("STEP_BEGIN", RibbonStep::Begin as i64),
    ] {
        expected.insert(format!("QUORRA_{name}"), value);
    }
}

/// The panels a window offers, `QUORRA_TAB_*` and their count, by `viewer_ffi::TABS`' own order
/// (RFC 0010 section 5, ADR 2104).
fn the_tabs(expected: &mut BTreeMap<String, i64>) {
    use viewer_host::Tab;
    for (name, tab) in [
        ("CONTENTS", Tab::Contents),
        ("PAGES", Tab::Pages),
        ("LAYERS", Tab::Layers),
        ("FILES", Tab::Files),
        ("ARTICLES", Tab::Articles),
        ("DOCUMENT", Tab::Document),
        ("COMMENTS", Tab::Comments),
        ("FINDS", Tab::Finds),
    ] {
        expected.insert(
            format!("QUORRA_TAB_{name}"),
            i64::try_from(viewer_ffi::number_of_a_tab(tab)).expect("a small number"),
        );
    }
    expected.insert(
        "QUORRA_TAB_COUNT".to_owned(),
        i64::try_from(viewer_ffi::TABS.len()).unwrap_or(i64::MAX),
    );
}

/// What a `quorra_window` owes its caller, `QUORRA_OWED_*` and its count (ADRs 2088, 2104).
fn the_window(expected: &mut BTreeMap<String, i64>) {
    use viewer_ffi::OwedKind;
    for (name, kind) in [
        ("SAID", OwedKind::Said),
        ("REPAINT", OwedKind::Repaint),
        ("TITLE", OwedKind::Title),
        ("PASSWORD", OwedKind::Password),
        ("QUESTION", OwedKind::Question),
        ("CLIPBOARD", OwedKind::Clipboard),
        ("BEEP", OwedKind::Beep),
        ("PANELS", OwedKind::Panels),
        ("CHROME", OwedKind::Chrome),
        ("PLACE", OwedKind::Place),
        ("CONTROLS", OwedKind::Controls),
        ("POPUPS", OwedKind::Popups),
        ("STRIP", OwedKind::Strip),
        ("ARCHIVE", OwedKind::Archive),
        ("SCRIPT", OwedKind::Script),
        ("SCRIPT_WITHDRAWN", OwedKind::ScriptWithdrawn),
        ("PRINT", OwedKind::Print),
        ("LIST_OPENS", OwedKind::ListOpens),
        ("OPEN_FILE", OwedKind::OpenFile),
        ("OPEN_URI", OwedKind::OpenUri),
        ("PREFERENCES", OwedKind::Preferences),
        ("FRESH_COPY", OwedKind::FreshCopy),
        ("TYPING_LANGUAGE", OwedKind::TypingLanguage),
        ("FREE_TEXT", OwedKind::FreeText),
        ("CLOSE", OwedKind::Close),
        ("SETTINGS", OwedKind::Settings),
        ("NOTE_BOX", OwedKind::NoteBox),
        ("SIGNATURE_STRIP", OwedKind::Signatures),
        ("MARKED_BAR", OwedKind::MarkedBar),
        ("COMMENTS", OwedKind::Comments),
        ("FINDS", OwedKind::Finds),
        ("SMALLER", OwedKind::Smaller),
        ("FILE_OPENED", OwedKind::FileOpened),
        ("FILE_FORGOTTEN", OwedKind::FileForgotten),
    ] {
        expected.insert(format!("QUORRA_OWED_{name}"), i64::from(kind.code()));
    }
    expected.insert(
        "QUORRA_OWED_KIND_COUNT".to_owned(),
        i64::from(OwedKind::COUNT),
    );
    // What a repaint changed, `quorra_owed_repaint`'s bits (ADR 2168).
    for (name, bit) in [
        ("FRAMES", viewer_ffi::Repainted::FRAMES),
        ("PLACES", viewer_ffi::Repainted::PLACES),
        ("MARKS", viewer_ffi::Repainted::MARKS),
        // A clip's picture (ADR 3578).
        ("PICTURE", viewer_ffi::Repainted::PICTURE),
    ] {
        expected.insert(format!("QUORRA_REPAINT_{name}"), i64::from(bit));
    }
    // The levels a window opens under, `quorra_settings_set`'s two arguments (ADR 2120).
    for (name, policy) in [
        ("LINKS", PolicyKind::Links),
        ("REMOTE_DOCUMENTS", PolicyKind::RemoteDocuments),
        ("EMBEDDED_DOCUMENTS", PolicyKind::EmbeddedDocuments),
        ("SUBMISSIONS", PolicyKind::Submissions),
        ("SCRIPTS", PolicyKind::Scripts),
        ("SEPARATIONS", PolicyKind::Separations),
        ("LAUNCHED_DOCUMENTS", PolicyKind::LaunchedDocuments),
        ("MEDIA_FILES", PolicyKind::MediaFiles),
        ("IMPORT_DATA", PolicyKind::ImportData),
        ("FULL_SCREEN", PolicyKind::FullScreen),
        ("PRINT_LOSSES", PolicyKind::PrintLosses),
    ] {
        expected.insert(format!("QUORRA_POLICY_{name}"), policy as i64);
    }
    for (name, level) in [
        ("REFUSE", LevelKind::Refuse),
        ("ASK", LevelKind::Ask),
        ("WARN", LevelKind::Warn),
        ("PROCEED", LevelKind::Proceed),
    ] {
        expected.insert(format!("QUORRA_LEVEL_{name}"), level as i64);
    }
    // The reader's words with a value, `quorra_settings_reader`'s (ADR 2156).
    for (name, word) in [
        ("TRUST_ANCHORS", viewer_ffi::ReaderKind::TrustAnchors),
        ("REFERENCE_FILES", viewer_ffi::ReaderKind::ReferenceFiles),
        ("NAME", viewer_ffi::ReaderKind::Name),
        ("TITLE", viewer_ffi::ReaderKind::Title),
        ("ORGANISATION", viewer_ffi::ReaderKind::Organisation),
        ("LANGUAGE", viewer_ffi::ReaderKind::Language),
        (
            "RECIPIENT_CERTIFICATE",
            viewer_ffi::ReaderKind::RecipientCertificate,
        ),
        ("RECIPIENT_KEY", viewer_ffi::ReaderKind::RecipientKey),
        (
            "ANNOTATION_AUTHOR",
            viewer_ffi::ReaderKind::AnnotationAuthor,
        ),
        ("DOCUMENT_MEMO", viewer_ffi::ReaderKind::DocumentMemo),
    ] {
        expected.insert(format!("QUORRA_READER_{name}"), word as i64);
    }
    // Control and the wheel's travel, in the unit the caller's toolkit reports (ADR 2152).
    for (name, unit) in [
        ("LINES", viewer_ffi::WheelKind::Lines),
        ("PIXELS", viewer_ffi::WheelKind::Pixels),
    ] {
        expected.insert(format!("QUORRA_WHEEL_{name}"), unit as i64);
    }
}

/// `quorra_field_control`'s flag word.
fn the_field_flags(expected: &mut BTreeMap<String, i64>) {
    // Written out here rather than derived, because the numbers
    // *are* the ABI: a bit that moved would be a caller acting on the wrong flag, and a loop over
    // `1 << n` would agree with whatever the source said rather than with what was published.
    for (name, bit) in [
        ("QUORRA_FIELD_READ_ONLY", viewer_ffi::form::FLAG_READ_ONLY),
        ("QUORRA_FIELD_REQUIRED", viewer_ffi::form::FLAG_REQUIRED),
        ("QUORRA_FIELD_NO_EXPORT", viewer_ffi::form::FLAG_NO_EXPORT),
        ("QUORRA_FIELD_MULTILINE", viewer_ffi::form::FLAG_MULTILINE),
        ("QUORRA_FIELD_PASSWORD", viewer_ffi::form::FLAG_PASSWORD),
        (
            "QUORRA_FIELD_FILE_SELECT",
            viewer_ffi::form::FLAG_FILE_SELECT,
        ),
        (
            "QUORRA_FIELD_DO_NOT_SPELL_CHECK",
            viewer_ffi::form::FLAG_DO_NOT_SPELL_CHECK,
        ),
        (
            "QUORRA_FIELD_DO_NOT_SCROLL",
            viewer_ffi::form::FLAG_DO_NOT_SCROLL,
        ),
        ("QUORRA_FIELD_COMB", viewer_ffi::form::FLAG_COMB),
        ("QUORRA_FIELD_RICH_TEXT", viewer_ffi::form::FLAG_RICH_TEXT),
        (
            "QUORRA_FIELD_NO_TOGGLE_TO_OFF",
            viewer_ffi::form::FLAG_NO_TOGGLE_TO_OFF,
        ),
        (
            "QUORRA_FIELD_RADIOS_IN_UNISON",
            viewer_ffi::form::FLAG_RADIOS_IN_UNISON,
        ),
        ("QUORRA_FIELD_ON", viewer_ffi::form::FLAG_ON),
        ("QUORRA_FIELD_EDITABLE", viewer_ffi::form::FLAG_EDITABLE),
        (
            "QUORRA_FIELD_MULTI_SELECT",
            viewer_ffi::form::FLAG_MULTI_SELECT,
        ),
        (
            "QUORRA_FIELD_COMMIT_ON_SEL",
            viewer_ffi::form::FLAG_COMMIT_ON_SELECTION,
        ),
        ("QUORRA_FIELD_OBSCURED", viewer_ffi::form::FLAG_OBSCURED),
        ("QUORRA_FIELD_MAX_LEN", viewer_ffi::form::FLAG_MAX_LEN),
        (
            "QUORRA_FIELD_CHANGE_WAITS",
            viewer_ffi::form::FLAG_CHANGE_WAITS,
        ),
    ] {
        expected.insert(name.to_owned(), i64::from(bit));
    }
}

/// The constants the other half of the queries brought with it (ADR 0576).
///
/// Every `Query` variant reaches a symbol (ADR 0576), and sixteen small enumerations come with
/// them. Every one is read off its own discriminant here rather than written twice — except the two
/// flag words, which are literals for [`the_field_flags`]'s reason: a bit that moved would be a
/// caller acting on the wrong flag, and a loop over `1 << n` would agree with whatever the source
/// said rather than with what was published.
#[expect(
    clippy::too_many_lines,
    reason = "one block per enumeration, and the count is the ABI's. Splitting it would put half \
              of one round's constants in another function and lose what this hand-written map is \
              for: a second statement of every number, made independently"
)]
fn the_other_half_of_the_queries(expected: &mut BTreeMap<String, i64>) {
    for (name, part) in [
        ("QUORRA_MEASURE_SENTENCE", MeasurePart::Sentence),
        ("QUORRA_MEASURE_VIEWPORT", MeasurePart::Viewport),
        ("QUORRA_MEASURE_RATIO", MeasurePart::Ratio),
        ("QUORRA_MEASURE_LENGTH", MeasurePart::Length),
        ("QUORRA_MEASURE_AREA", MeasurePart::Area),
        ("QUORRA_MEASURE_ANGLE", MeasurePart::Angle),
        ("QUORRA_MEASURE_SLOPE", MeasurePart::Slope),
    ] {
        expected.insert(name.to_owned(), i64::from(part.code()));
    }
    for (name, kind) in [
        ("QUORRA_PAGE_MODE_USE_NONE", PageModeKind::UseNone),
        ("QUORRA_PAGE_MODE_USE_OUTLINES", PageModeKind::UseOutlines),
        ("QUORRA_PAGE_MODE_USE_THUMBS", PageModeKind::UseThumbs),
        ("QUORRA_PAGE_MODE_FULL_SCREEN", PageModeKind::FullScreen),
        ("QUORRA_PAGE_MODE_USE_OC", PageModeKind::UseOptionalContent),
        (
            "QUORRA_PAGE_MODE_USE_ATTACHMENTS",
            PageModeKind::UseAttachments,
        ),
    ] {
        expected.insert(name.to_owned(), i64::from(kind.code()));
    }
    expected.insert(
        "QUORRA_PAGE_MODE_COUNT".to_owned(),
        i64::from(PageModeKind::COUNT),
    );
    for (name, key) in [
        ("QUORRA_PREF_HIDE_TOOLBAR", PreferenceKey::HideToolbar),
        ("QUORRA_PREF_HIDE_MENUBAR", PreferenceKey::HideMenubar),
        ("QUORRA_PREF_HIDE_WINDOW_UI", PreferenceKey::HideWindowUi),
        ("QUORRA_PREF_FIT_WINDOW", PreferenceKey::FitWindow),
        ("QUORRA_PREF_CENTER_WINDOW", PreferenceKey::CenterWindow),
        (
            "QUORRA_PREF_DISPLAY_DOC_TITLE",
            PreferenceKey::DisplayDocTitle,
        ),
        (
            "QUORRA_PREF_NON_FULL_SCREEN_PAGE_MODE",
            PreferenceKey::NonFullScreenPageMode,
        ),
        ("QUORRA_PREF_DIRECTION", PreferenceKey::Direction),
        ("QUORRA_PREF_VIEW_AREA", PreferenceKey::ViewArea),
        ("QUORRA_PREF_VIEW_CLIP", PreferenceKey::ViewClip),
        ("QUORRA_PREF_PRINT_AREA", PreferenceKey::PrintArea),
        ("QUORRA_PREF_PRINT_CLIP", PreferenceKey::PrintClip),
        ("QUORRA_PREF_PRINT_SCALING", PreferenceKey::PrintScaling),
        ("QUORRA_PREF_DUPLEX", PreferenceKey::Duplex),
        (
            "QUORRA_PREF_PICK_TRAY_BY_PDF_SIZE",
            PreferenceKey::PickTrayByPdfSize,
        ),
        ("QUORRA_PREF_NUM_COPIES", PreferenceKey::NumCopies),
        (
            "QUORRA_PREF_ENFORCE_PRINT_SCALING",
            PreferenceKey::EnforcePrintScaling,
        ),
        (
            "QUORRA_PREF_PRINT_PAGE_RANGE",
            PreferenceKey::PrintPageRange,
        ),
    ] {
        expected.insert(name.to_owned(), i64::from(key.code()));
    }
    expected.insert(
        "QUORRA_PREF_KEY_COUNT".to_owned(),
        i64::from(PreferenceKey::COUNT),
    );
    for (name, kind) in [
        ("QUORRA_DIRECTION_L2R", DirectionKind::LeftToRight),
        ("QUORRA_DIRECTION_R2L", DirectionKind::RightToLeft),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_BOUNDARY_MEDIA", BoundaryKind::Media),
        ("QUORRA_BOUNDARY_CROP", BoundaryKind::Crop),
        ("QUORRA_BOUNDARY_BLEED", BoundaryKind::Bleed),
        ("QUORRA_BOUNDARY_TRIM", BoundaryKind::Trim),
        ("QUORRA_BOUNDARY_ART", BoundaryKind::Art),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        (
            "QUORRA_PRINT_SCALING_APP_DEFAULT",
            PrintScalingKind::AppDefault,
        ),
        ("QUORRA_PRINT_SCALING_NONE", PrintScalingKind::NoScaling),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_DUPLEX_SIMPLEX", DuplexKind::Simplex),
        ("QUORRA_DUPLEX_FLIP_SHORT_EDGE", DuplexKind::FlipShortEdge),
        ("QUORRA_DUPLEX_FLIP_LONG_EDGE", DuplexKind::FlipLongEdge),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    expected.insert(
        "QUORRA_DUPLEX_INHERIT".to_owned(),
        i64::from(viewer_ffi::abi::QUORRA_DUPLEX_INHERIT),
    );
    for (name, kind) in [
        (
            "QUORRA_SHORTFALL_EMPTY_MAPPING",
            ShortfallKind::EmptyMapping,
        ),
        (
            "QUORRA_SHORTFALL_INCOMPLETE_TO_UNICODE",
            ShortfallKind::IncompleteToUnicode,
        ),
        (
            "QUORRA_SHORTFALL_UNLISTED_NAME",
            ShortfallKind::UnlistedName,
        ),
        ("QUORRA_SHORTFALL_UNNAMED_CID", ShortfallKind::UnnamedCid),
        (
            "QUORRA_SHORTFALL_UNADDRESSABLE_CID",
            ShortfallKind::UnaddressableCid,
        ),
        (
            "QUORRA_SHORTFALL_UNNAMED_GLYPH",
            ShortfallKind::UnnamedGlyph,
        ),
        (
            "QUORRA_SHORTFALL_UNNAMED_TOTAL",
            ShortfallKind::UnnamedTotal,
        ),
        (
            "QUORRA_SHORTFALL_WITHOUT_A_GLYPH",
            ShortfallKind::WithoutAGlyph,
        ),
        (
            "QUORRA_SHORTFALL_BLANK_GLYPH",
            ShortfallKind::ReachingABlankGlyph,
        ),
        (
            "QUORRA_SHORTFALL_UPRIGHT_VERTICAL_FORM",
            ShortfallKind::WithoutAVerticalForm,
        ),
    ] {
        expected.insert(name.to_owned(), i64::from(kind.code()));
    }
    expected.insert(
        "QUORRA_SHORTFALL_KIND_COUNT".to_owned(),
        i64::from(ShortfallKind::COUNT),
    );
    for (name, kind) in [
        ("QUORRA_NOTE_TITLE", NoteKind::Title),
        ("QUORRA_NOTE_CONTENTS", NoteKind::Contents),
        ("QUORRA_NOTE_MODIFIED", NoteKind::Modified),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_ELEMENT_ROLE", ElementKind::Role),
        ("QUORRA_ELEMENT_NAME", ElementKind::Name),
        ("QUORRA_ELEMENT_LANGUAGE", ElementKind::Language),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_BOX_STATED", BoxKind::Stated),
        ("QUORRA_BOX_DRAWN", BoxKind::Drawn),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_SCOPE_ROW", ScopeKind::Row),
        ("QUORRA_SCOPE_COLUMN", ScopeKind::Column),
        ("QUORRA_SCOPE_BOTH", ScopeKind::Both),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_DECORATION_NONE", DecorationKind::None),
        ("QUORRA_DECORATION_UNDERLINE", DecorationKind::Underline),
        ("QUORRA_DECORATION_OVERLINE", DecorationKind::Overline),
        (
            "QUORRA_DECORATION_LINE_THROUGH",
            DecorationKind::LineThrough,
        ),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_POSITION_NORMAL", PositionKind::Normal),
        ("QUORRA_POSITION_SUPERSCRIPT", PositionKind::Superscript),
        ("QUORRA_POSITION_SUBSCRIPT", PositionKind::Subscript),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_ALIGNMENT_NONE", AlignmentKind::None),
        ("QUORRA_ALIGNMENT_LEFT", AlignmentKind::Left),
        ("QUORRA_ALIGNMENT_RIGHT", AlignmentKind::Right),
        ("QUORRA_ALIGNMENT_CENTER", AlignmentKind::Center),
        ("QUORRA_ALIGNMENT_JUSTIFY", AlignmentKind::Justify),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    // Bits rather than an enumeration: several bounds may cut one page (ADR 8974).
    for (name, bit) in [
        (
            "QUORRA_STRUCTURE_CUT_DEPTH",
            viewer_ffi::answers::STRUCTURE_CUT_DEPTH,
        ),
        (
            "QUORRA_STRUCTURE_CUT_NODES",
            viewer_ffi::answers::STRUCTURE_CUT_NODES,
        ),
        (
            "QUORRA_STRUCTURE_CUT_CHILDREN",
            viewer_ffi::answers::STRUCTURE_CUT_CHILDREN,
        ),
        (
            "QUORRA_STRUCTURE_CUT_PAGE_ROUTE",
            viewer_ffi::answers::STRUCTURE_CUT_PAGE_ROUTE,
        ),
        (
            "QUORRA_STRUCTURE_CUT_RECOVERED",
            viewer_ffi::answers::STRUCTURE_CUT_RECOVERED,
        ),
        (
            "QUORRA_STRUCTURE_CUT_OPTIONS",
            viewer_ffi::answers::STRUCTURE_CUT_OPTIONS,
        ),
        (
            "QUORRA_STRUCTURE_CUT_TABLE_ROWS",
            viewer_ffi::answers::STRUCTURE_CUT_TABLE_ROWS,
        ),
        (
            "QUORRA_STRUCTURE_CUT_FIELD_TEXT",
            viewer_ffi::answers::STRUCTURE_CUT_FIELD_TEXT,
        ),
        (
            "QUORRA_STRUCTURE_CUT_CELL_HEADERS",
            viewer_ffi::answers::STRUCTURE_CUT_CELL_HEADERS,
        ),
        (
            "QUORRA_STRUCTURE_CUT_STATED_TEXT",
            viewer_ffi::answers::STRUCTURE_CUT_STATED_TEXT,
        ),
    ] {
        expected.insert(name.to_owned(), i64::from(bit));
    }
    for (name, order) in [
        ("QUORRA_DRAWN_NONE", viewer_ffi::answers::DRAWN_NONE),
        (
            "QUORRA_DRAWN_PAGE_CONTENT",
            viewer_ffi::answers::DRAWN_PAGE_CONTENT,
        ),
        (
            "QUORRA_DRAWN_ARTICLE_THREADS",
            viewer_ffi::answers::DRAWN_ARTICLE_THREADS,
        ),
    ] {
        expected.insert(name.to_owned(), i64::from(order));
    }
    for (name, kind) in [
        ("QUORRA_COLLECTION_DETAILS", CollectionViewKind::Details),
        ("QUORRA_COLLECTION_TILE", CollectionViewKind::Tile),
        ("QUORRA_COLLECTION_HIDDEN", CollectionViewKind::Hidden),
        ("QUORRA_COLLECTION_NAVIGATOR", CollectionViewKind::Navigator),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    // Table 160's named layouts, which §12.3.6's navigator presents a collection with (ADR 1168).
    for (name, kind) in [
        ("QUORRA_NAVIGATOR_DETAILS", NavigatorKind::Details),
        ("QUORRA_NAVIGATOR_TILE", NavigatorKind::Tile),
        ("QUORRA_NAVIGATOR_HIDDEN", NavigatorKind::Hidden),
        ("QUORRA_NAVIGATOR_FILM_STRIP", NavigatorKind::FilmStrip),
        ("QUORRA_NAVIGATOR_FREE_FORM", NavigatorKind::FreeForm),
        ("QUORRA_NAVIGATOR_LINEAR", NavigatorKind::Linear),
        ("QUORRA_NAVIGATOR_TREE", NavigatorKind::Tree),
        ("QUORRA_NAVIGATOR_CUSTOM", NavigatorKind::Custom),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_INITIAL_CONTAINER", InitialKind::Container),
        ("QUORRA_INITIAL_EMBEDDED", InitialKind::Embedded),
        ("QUORRA_INITIAL_FIRST_FILE", InitialKind::FirstFile),
        ("QUORRA_INITIAL_EMPTY", InitialKind::Empty),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_COLLECTION_FIELD_TEXT", ColumnKind::Text),
        ("QUORRA_COLLECTION_FIELD_DATE", ColumnKind::Date),
        ("QUORRA_COLLECTION_FIELD_NUMBER", ColumnKind::Number),
        ("QUORRA_COLLECTION_FIELD_FILE_NAME", ColumnKind::FileName),
        (
            "QUORRA_COLLECTION_FIELD_DESCRIPTION",
            ColumnKind::Description,
        ),
        (
            "QUORRA_COLLECTION_FIELD_MODIFICATION_DATE",
            ColumnKind::ModificationDate,
        ),
        (
            "QUORRA_COLLECTION_FIELD_CREATION_DATE",
            ColumnKind::CreationDate,
        ),
        ("QUORRA_COLLECTION_FIELD_SIZE", ColumnKind::Size),
        (
            "QUORRA_COLLECTION_FIELD_COMPRESSED_SIZE",
            ColumnKind::CompressedSize,
        ),
        ("QUORRA_COLLECTION_FIELD_OTHER", ColumnKind::Other),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_COLUMN_NAME", ColumnTextKind::Name),
        ("QUORRA_COLUMN_KEY", ColumnTextKind::Key),
        ("QUORRA_COLUMN_SUBTYPE", ColumnTextKind::Subtype),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    for (name, kind) in [
        ("QUORRA_FOLDER_NAME", FolderTextKind::Name),
        ("QUORRA_FOLDER_DESCRIPTION", FolderTextKind::Description),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    // The two flag words, written out for `the_field_flags`'s reason: the numbers *are* the ABI.
    for (name, bit) in [
        ("QUORRA_THUMBNAIL_COLOUR_SPACE_UNPERMITTED", 1),
        ("QUORRA_THUMBNAIL_SUBTYPE_UNPERMITTED", 2),
        ("QUORRA_COLUMN_VISIBLE", 1),
        ("QUORRA_COLUMN_EDITABLE", 2),
    ] {
        expected.insert(name.to_owned(), bit);
    }
}

/// `quorra_print_*`'s numbers (ADR 4586): each exit status is the library's own `Status::code`, the
/// stages `Stage`'s discriminants, and the findings `PrintFindingKind`'s.
fn the_print_job(expected: &mut BTreeMap<String, i64>) {
    use print_windows::job::{Stage, Status};
    use viewer_ffi::PrintFindingKind;
    for (name, status) in [
        ("QUORRA_PRINT_PRINTED", Status::Printed),
        ("QUORRA_PRINT_WARNED", Status::Warned),
        ("QUORRA_PRINT_USAGE", Status::Usage),
        ("QUORRA_PRINT_UNOPENED", Status::Unopened),
        ("QUORRA_PRINT_RESTRICTED", Status::Restricted),
        ("QUORRA_PRINT_REFUSED", Status::Refused),
        ("QUORRA_PRINT_SPOOL_TOO_LARGE", Status::SpoolTooLarge),
        ("QUORRA_PRINT_UNSENT", Status::Unsent),
        ("QUORRA_PRINT_CANCELLED", Status::Cancelled),
        ("QUORRA_PRINT_NOT_BUILT", Status::NotBuilt),
        ("QUORRA_PRINT_STILL_QUEUED", Status::StillQueued),
    ] {
        expected.insert(name.to_owned(), i64::from(status.code()));
    }
    for (name, stage) in [
        ("QUORRA_PRINT_STAGE_OPENED", Stage::Opened),
        ("QUORRA_PRINT_STAGE_CHOSEN", Stage::Chosen),
        ("QUORRA_PRINT_STAGE_ASKING", Stage::Asking),
        ("QUORRA_PRINT_STAGE_READY", Stage::Ready),
        ("QUORRA_PRINT_STAGE_DELIVERED", Stage::Delivered),
        ("QUORRA_PRINT_STAGE_STOPPED", Stage::Stopped),
    ] {
        expected.insert(name.to_owned(), stage as i64);
    }
    for (name, kind) in [
        ("QUORRA_PRINT_FINDING_LOSS", PrintFindingKind::Loss),
        (
            "QUORRA_PRINT_FINDING_RESTRICTION_WARNED",
            PrintFindingKind::RestrictionWarned,
        ),
        (
            "QUORRA_PRINT_FINDING_RESTRICTION_ASKED",
            PrintFindingKind::RestrictionAsked,
        ),
        (
            "QUORRA_PRINT_FINDING_RESTRICTION_REFUSED",
            PrintFindingKind::RestrictionRefused,
        ),
    ] {
        expected.insert(name.to_owned(), kind as i64);
    }
    // ADR 4797's hold of a dialogue's job on its losses.
    for (name, verdict) in [
        ("PRINT", viewer_ffi::PrintHoldKind::Print),
        ("ASK", viewer_ffi::PrintHoldKind::Ask),
        ("REFUSE", viewer_ffi::PrintHoldKind::Refuse),
    ] {
        expected.insert(format!("QUORRA_PRINT_HOLD_{name}"), verdict as i64);
    }
    for (name, part) in [
        ("SAID", viewer_ffi::PrintHeldKind::Said),
        ("REASONS", viewer_ffi::PrintHeldKind::Reasons),
        ("CHOICE", viewer_ffi::PrintHeldKind::Choice),
        ("DECLINED", viewer_ffi::PrintHeldKind::Declined),
        ("TITLE", viewer_ffi::PrintHeldKind::Title),
        ("EACH", viewer_ffi::PrintHeldKind::Each),
    ] {
        expected.insert(format!("QUORRA_PRINT_HELD_{name}"), part as i64);
    }
    for (name, part) in [
        ("TITLE", viewer_ffi::QuestionLabelKind::Title),
        ("GO_AHEAD", viewer_ffi::QuestionLabelKind::GoAhead),
        ("DO_NOT", viewer_ffi::QuestionLabelKind::DoNot),
        ("INSTEAD", viewer_ffi::QuestionLabelKind::Instead),
    ] {
        expected.insert(format!("QUORRA_QUESTION_LABEL_{name}"), part as i64);
    }
}
