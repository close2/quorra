//! The command line, and the two helpers every module of this window says a message or a path with.
//!
//! Moved out of the dispatch file with `Host`'s methods (ADR 2352).

use std::path::PathBuf;

/// The command line: a document, optionally `--trace[=topics]`, `--cpu` and two levels.
pub(crate) struct Arguments {
    /// The file to open.
    pub(crate) path: PathBuf,
    /// Which trace topics to print.
    pub(crate) topics: u8,
    /// `--cpu`: no graphics device — the flagship's flag with the flagship's meaning (ADR
    /// 0221): no instance is created, so no driver is loaded, and the window presents through
    /// the processor.
    pub(crate) processor: bool,
    /// `--machine-fonts`: `doc/todo/59`'s resource port, off unless it is asked for.
    ///
    /// It gives the worker no capability at all — the descriptor is opened *here* — and what it
    /// buys is a page that names an uninstalled face drawn in that face rather than in a
    /// compiled-in Latin one (ADRs 0870, 0880).
    pub(crate) faces: bool,
    /// §12.8.1's anchors, §8.10.4's target documents and §8.11.4.4's reader, in the words every
    /// window takes (ADRs 1580, 1581).
    pub(crate) reader: viewer_host::ReaderWords,
    /// §12.6.4.8: what this window does when a link asks for a URI, per [`viewer_host::LINKS`].
    pub(crate) links: viewer_host::Links,
    /// §12.6.4.3: what it does when a document names another PDF file, per
    /// [`viewer_host::REMOTE_DOCUMENTS`].
    pub(crate) remote_documents: viewer_host::RemoteDocuments,
    /// §12.7.6.2's form and an import named by an absolute URI, per [`viewer_host::SUBMISSIONS`]
    /// (ADR 2076).
    pub(crate) submissions: viewer_host::Submissions,
    /// §12.6.4.6's launched document that is not a PDF, per [`viewer_host::LAUNCHED_DOCUMENTS`]
    /// (ADR 2171).
    pub(crate) launched_documents: viewer_host::LaunchedDocuments,
    /// Clause 13's media file handed to this machine's player, per [`viewer_host::MEDIA_FILES`]
    /// (ADR 3201).
    pub(crate) media_files: viewer_host::MediaFiles,
    /// The level a print job that would leave out a mark is held at, per
    /// `viewer_host::printing::PRINT_LOSSES` (ADRs 4797, 9110).
    pub(crate) print_losses: viewer_host::printing::PrintLosses,
    /// `CLAUDE.md`'s four levels for a document's restrictions, per [`viewer_host::RESTRICTIONS`]
    /// and [`viewer_host::IGNORE_RESTRICTIONS`]: `Off` for every operation where neither is typed
    /// (ADR 3042).
    pub(crate) restrictions: viewer_core::RestrictionPolicy,
}

/// What the usage line names, after the program's name.
const USAGE: &str = "[--trace[=topics]] [--cpu] [--links=L] [--remote-documents=R] \
                     [--submissions=S] [--launched-documents=D] [--media-files=M] \
                     [--print-losses=P] \
                     [--restrictions=LEVELS] \
                     [--ignore-restrictions]";

/// A message's `Debug` form cut to a line, for the trace.
///
/// The cut is what the other hosts apply, and it was load-bearing here before it was cosmetic:
/// `Command::Open` used to carry the whole document as a `Vec<u8>` whose `Debug` is five
/// characters a byte, and the first run of this program wrote three quarters of a megabyte of
/// trace for one open. `pdf_syntax::FileBytes` prints its length and how it is held now, and a
/// `Secret` prints no password whatever the length, so what the cut protects is a long event.
pub(crate) fn brief(message: &impl std::fmt::Debug) -> String {
    let whole = format!("{message:?}");
    if whole.chars().count() > 120 {
        let mut cut: String = whole.chars().take(120).collect();
        cut.push('…');
        return cut;
    }
    whole
}

/// The settings words this window carries out: a link, a file the document names, a form sent to
/// a server, a launched document handed to this machine's own handler and a media file handed to
/// its player, each put to the reader on a card (ADRs 2040, 2076, 2171, 3201), a print job that
/// would leave out a mark (ADR 9110) — and the levels of a document's restrictions, which the
/// worker is told before its document because this window fills, commits and saves forms (ADR
/// 3042).
pub(crate) const CARRIED: [&str; 8] = [
    viewer_host::LINKS,
    viewer_host::REMOTE_DOCUMENTS,
    viewer_host::SUBMISSIONS,
    viewer_host::LAUNCHED_DOCUMENTS,
    viewer_host::MEDIA_FILES,
    viewer_host::printing::PRINT_LOSSES,
    viewer_host::RESTRICTIONS,
    viewer_host::IGNORE_RESTRICTIONS,
];

/// The words about the window itself and the person's file of settings, which this side reads and
/// the worker never sees (ADR 11240).
const OF_THE_WINDOW: [&str; 7] = [
    viewer_host::kept_settings::WINDOW_SIZE,
    viewer_host::kept_settings::TOOLS,
    viewer_host::kept_settings::PAGE_LAYOUT,
    viewer_host::kept_settings::REMEMBER_FILES,
    viewer_host::kept_settings::PRIVATE,
    viewer_host::kept_settings::AS_DELIVERED,
    viewer_host::kept_settings::SETTINGS,
];

/// What this window says of a file dropped on it (ADRs 4149, 9175).
///
/// ADR 4149's rule first, as every window holds a drop to it: a path that is not absolute is
/// refused with `viewer_host::dropped_path`'s own sentence. A file it would open is refused by
/// name as well, because this window holds one document and opens none beside it — the answer its
/// arguments give a second path — and opening the drop in that document's place would put away
/// what the reader has open, edits included, on a gesture that asked for no such thing.
pub(crate) fn dropped(path: &std::path::Path) -> String {
    match viewer_host::dropped_path(path) {
        Ok(path) => format!(
            "{} was dropped, and this window holds one document and opens none beside it, so it \
             is not opened; start another window for it",
            path.display()
        ),
        Err(refused) => refused,
    }
}

/// Why a settings word this window does not carry is refused: what the window does instead.
pub(crate) fn not_carried(word: &str) -> &'static str {
    if word == viewer_host::EMBEDDED_DOCUMENTS {
        "this window holds one document and opens none beside it, so an embedded document is \
         refused at every level"
    } else if word == viewer_host::SEPARATIONS {
        "this window asks for no separation simulation: its pages are drawn in the worker as \
         the screen shows them"
    } else {
        "this window carries no such setting"
    }
}

/// Reads the process's arguments or says why not, and leaves with status 2 where it cannot; with
/// them, where what the person changes is kept.
///
/// The person's file of settings is read here, before the worker is started and on the side that
/// has the filesystem.
pub(crate) fn arguments() -> (Arguments, viewer_host::kept_settings::Keeper) {
    let typed: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let start = viewer_host::kept_settings::at_launch(&typed, viewer_ui::window_size::DELIVERED);
    let read = start
        .list(&typed)
        .map_err(|refused| refused.to_string())
        .and_then(|list| match list {
            Some(list) => {
                for line in list.lines() {
                    viewer_host::tell!("{line}");
                }
                std::process::exit(0);
            }
            None => read(start.words(), std::env::args().skip(1)),
        });
    let arguments = read.unwrap_or_else(|refusal| {
        viewer_host::say!("{refusal}");
        std::process::exit(2);
    });
    (arguments, start.keeper())
}

/// The usage line, which is the refusal for a command line this window cannot read.
fn usage() -> String {
    format!(
        "usage: quorra-confined {USAGE} [{}] {} document.pdf",
        viewer_host::MACHINE_FONTS,
        viewer_host::ReaderWords::USAGE
    )
}

/// Reads a command line, the program's name already taken off, onto `typed`, or answers the sentence that says
/// why not.
///
/// Apart from [`arguments`] so that a test reads a command line the way a launch does, without a
/// process to start.
pub(crate) fn read(
    mut typed: viewer_host::policy::Words,
    words: impl Iterator<Item = String>,
) -> Result<Arguments, String> {
    let mut path = None;
    let mut topics = 0u8;
    let mut processor = false;
    let mut faces = false;
    let mut scripts_typed = false;
    let mut arguments = words;
    while let Some(argument) = arguments.next() {
        // Read as every window reads them (ADRs 1581, 2120, 2156): the reader's words on this
        // side, which has the filesystem, carried across the wire; a settings word this window
        // has no level for refused by name rather than taken and not obeyed.
        let taken = typed
            .take(std::ffi::OsStr::new(&argument), &mut arguments)
            .map_err(|complaint| complaint.to_string())?;
        scripts_typed |= argument == viewer_host::SCRIPTS;
        if let Some(viewer_host::policy::Taken::Setting(word)) = taken
            && !CARRIED.contains(&word)
            && !OF_THE_WINDOW.contains(&word)
        {
            return Err(format!("{argument}: {}", not_carried(word)));
        }
        if taken.is_some() {
            // Taken, and in force.
        } else if argument == "--trace" {
            topics = u8::MAX;
        } else if argument == "--cpu" {
            processor = true;
        } else if argument == viewer_host::MACHINE_FONTS {
            faces = true;
        } else if let Some(list) = argument.strip_prefix("--trace=") {
            topics = viewer_host::parse_topics(list)?;
        } else if argument.starts_with("--") {
            return Err(format!("{argument} is not an option this program has"));
        } else if path.is_none() {
            path = Some(PathBuf::from(argument));
        } else {
            return Err(usage());
        }
    }
    let path = path.ok_or_else(usage)?;
    // RFC 0008 section 6.3's level is pinned here, and a person who asked for another is told so
    // rather than given a word this window would not obey (`doc/questions/A193`, ADR 1616). A level
    // kept from another window is not one asked of this one.
    let asked = typed.reader().scripts;
    if scripts_typed && asked != viewer_host::Scripts::Off {
        viewer_host::say!(
            "note: {} {}: {}",
            viewer_host::SCRIPTS,
            asked.as_str(),
            viewer_host::SCRIPTS_PINNED
        );
    }
    typed.scripts(viewer_host::Scripts::Off);
    let (settings, reader) = typed.into_parts();
    Ok(Arguments {
        path,
        topics,
        processor,
        // The word, or the environment for a window nobody typed a command line at.
        faces: viewer_host::offers_machine_fonts(faces),
        reader,
        links: settings.links,
        remote_documents: settings.remote_documents,
        submissions: settings.submissions,
        launched_documents: settings.launched_documents,
        media_files: settings.media_files,
        print_losses: settings.print_losses,
        restrictions: settings.restrictions,
    })
}
