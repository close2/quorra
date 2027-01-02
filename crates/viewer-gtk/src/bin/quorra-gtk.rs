//! The GTK4 viewer: `quorra-gtk [--trace[=topics]] <file.pdf[#fragment]>...`.
//!
//! A second program beside `quorra`, and deliberately not a flag on it: the two differ in
//! their *toolkit* and in nothing else, which is the claim `viewer-core` exists to make and which
//! a single binary linking both would stop making.
//!
//! `CLAUDE.md` makes the launch path a measured thing, so `--trace=launch` prints the same shape
//! of timeline `quorra` does: arguments read, window built, first allocation, document
//! opened, first frame on the screen.

#![forbid(unsafe_code)]

use std::time::Instant;

use pdf_model::view::WidgetAppearances;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use viewer_gtk::{Host, Opening};
use viewer_host::errand::{self, Errand};
use viewer_host::kept_settings::at_launch;
use viewer_host::native_window::NativeWindow;
use viewer_host::policy::NO_MACHINE_FONTS;
use viewer_host::{IGNORE_RESTRICTIONS, Topic, Trace, parse_topics};

/// What the command line asked for.
#[derive(Debug)]
struct Arguments {
    /// The document, with Annex O's fragment where the word carried one.
    document: viewer_host::Named,
    /// Every document named after the first, each to open as a tab of its own behind it once the
    /// first page is on the screen (ADR 1275).
    also: Vec<viewer_host::Named>,
    /// The topics `--trace` asked for, zero for a run without it.
    topics: u8,
    /// Who draws §12.7's widgets, per `--draw-widget-appearances`.
    widget_appearances: WidgetAppearances,
    /// The reader's levels over what a document asserts and asks, read from the words every
    /// window takes ([`viewer_host::policy::Words::take`], ADRs 2120, 2156): `CLAUDE.md`'s four
    /// levels per restriction, all `off` unless a person said otherwise, and the acts a document
    /// asks of this machine at `ask`. Its `scripts` is the level `--scripts` named, the one
    /// [`viewer_host::ReaderWords`] holds as well.
    settings: viewer_host::Settings,
    /// §12.8.1's anchors, §8.10.4's target documents and §8.11.4.4's reader, in the words
    /// `quorra` takes and read by the same [`viewer_host::ReaderWords`] (ADRs 1580, 1581).
    reader: viewer_host::ReaderWords,
    /// How many pages the window keeps a small picture of, per
    /// [`viewer_host::stand_in::RETAINED_PAGES_WORD`] (ADR 1866).
    proxy_pages: usize,
    /// `--cpu`: every page on the processor and no graphics device brought up, the word `quorra`
    /// takes for the same thing; the device draws otherwise (ADRs 2049, 2070).
    processor: bool,
    /// `--errand`: what is done with the document, from a file manager's menu say (ADR 11657).
    errand: Option<Errand>,
    /// [`FORMER_WINDOW`]: the window that was written for the confined boundary alone.
    former_window: bool,
}

/// The documents are read by confined workers, in the window this program always opens
/// (`doc/questions/A2871`). Off unless it is said.
const CONFINED: &str = "--confined";

/// The window that was written for the confined boundary alone and does less, until it is taken out
/// (ADR 11640).
const FORMER_WINDOW: &str = "--former-confined-window";

/// Why a command line opens no document.
#[derive(Debug, PartialEq, Eq)]
enum Stops {
    /// It names none, which is no mistake: what this program takes, for the terminal it was typed in.
    NoDocument(String),
    /// It has this wrong with it.
    Wrong(String),
}

impl From<String> for Stops {
    fn from(wrong: String) -> Self {
        Self::Wrong(wrong)
    }
}

/// Reads the command line onto what the person's file of settings says, or says what is wrong
/// with it.
fn arguments(
    mut said: viewer_host::policy::Words,
    words: impl Iterator<Item = String>,
) -> Result<Arguments, Stops> {
    let mut documents: Vec<viewer_host::Named> = Vec::new();
    let mut topics = 0;
    let mut widget_appearances = WidgetAppearances::Delegated;
    let mut proxy_pages = viewer_host::stand_in::RETAINED_PAGES;
    let mut processor = false;
    let mut errand = None;
    let (mut confined, mut former_window, mut machine_faces) = (false, false, true);
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        if said
            .take(std::ffi::OsStr::new(&word), &mut words)
            // This reading's answer is the sentence printed before the program exits.
            .map_err(|refused| refused.to_string())?
            .is_some()
        {
            // One of the reader's words, with its value taken from the words after it, or one of
            // the words a window's settings are read from — the reading every window shares (ADRs
            // 1581, 2120, 2156).
        } else if word == "--draw-widget-appearances" {
            widget_appearances = WidgetAppearances::Drawn;
        } else if word == viewer_host::stand_in::RETAINED_PAGES_WORD {
            proxy_pages = viewer_host::stand_in::retained_pages(words.next().as_deref())?;
        } else if word == viewer_host::start::CHOSEN {
            // What follows was chosen in the window without a document (ADR 11488).
        } else if word == errand::WORD {
            errand = Some(Errand::named(words.next().as_deref())?);
        } else if word == "--cpu" {
            processor = true;
        } else if word == CONFINED {
            confined = true;
        } else if word == FORMER_WINDOW {
            former_window = true;
        } else if word == NO_MACHINE_FONTS {
            machine_faces = false;
        } else if word == "--trace" {
            topics = parse_topics("")?;
        } else if let Some(list) = word.strip_prefix("--trace=") {
            topics = parse_topics(list)
                .map_err(|unknown| format!("--trace: {unknown} names no topic"))?;
        } else if word.starts_with("--") {
            return Err(format!("{word} is not an option this program has").into());
        } else {
            // `viewer_host::Named` is the one reading of a document word for three windows,
            // Annex O's fragment and a file with a `#` in its name included.
            documents.push(viewer_host::Named::from_argument(std::ffi::OsStr::new(
                &word,
            )));
        }
    }
    if !machine_faces && !confined {
        return Err(
            format!("{NO_MACHINE_FONTS} is about the workers that {CONFINED} starts").into(),
        );
    }
    let mut documents = documents.into_iter();
    if let Some(errand) = errand
        && (confined || former_window || documents.len() == 0)
    {
        let without = format!("{} {} needs a file after it", errand::WORD, errand.word());
        let with = |window: &str| format!("{} is not done with {window}", errand::WORD);
        return Err(Stops::Wrong(if former_window {
            with(FORMER_WINDOW)
        } else if confined {
            with(CONFINED)
        } else {
            without
        }));
    }
    let document = documents.next().ok_or_else(|| {
        let usage = format!(
            "usage: quorra-gtk [--trace[=topics]] [--draw-widget-appearances] \
             [{IGNORE_RESTRICTIONS}] [--links=refuse|ask|warn|open] \
             [--remote-documents=refuse|ask|warn|open] \
             [--embedded-documents=refuse|ask|warn|open] \
             [--submissions=refuse|ask|warn|send] \
             [--launched-documents=refuse|ask|warn|open] \
             [--media-files=refuse|ask|warn|open] [--separations=on|off] {} \
             [--proxy-pages N] [--cpu] [{CONFINED} [{NO_MACHINE_FONTS}]] [--errand <{}>] <file.pdf>...",
            viewer_host::ReaderWords::USAGE,
            Errand::ALL.map(Errand::word).join("|")
        );
        // The former window is asked for by the word that names it, and has no window of this kind.
        if former_window {
            Stops::Wrong(usage)
        } else {
            Stops::NoDocument(usage)
        }
    })?;
    let (settings, mut reader) = said.into_parts();
    if confined {
        reader.side = viewer_gtk::confined_side(machine_faces);
    }
    Ok(Arguments {
        document,
        also: documents.collect(),
        topics,
        widget_appearances,
        settings,
        reader,
        proxy_pages,
        processor,
        errand,
        former_window,
    })
}

/// Nothing was named: a window to choose it in, and then this program again with what was chosen
/// (ADR 11405). An errand that is `begun` is done in it.
fn without_a_document(
    keeper: viewer_host::kept_settings::Keeper,
    typed: &[std::ffi::OsString],
    settings: viewer_host::Settings,
    begun: Option<(Errand, std::path::PathBuf)>,
) -> glib::ExitCode {
    let over_workers = typed
        .iter()
        .any(|word| word == CONFINED || word == FORMER_WINDOW);
    let mut window = viewer_host::start::Start::new(keeper)
        .under(settings)
        .over_workers(over_workers);
    if let Some((errand, path)) = begun {
        // It is none on the pages, so the window is not done with it.
        let _not_done = window.takes_up(errand, path);
    }
    let start = std::rc::Rc::new(std::cell::RefCell::new(window));
    let shown = viewer_gtk::start::choose(&start);
    let refused = start.borrow().goes_on(typed);
    if let Some(refused) = refused {
        viewer_host::say!("{refused}");
        return glib::ExitCode::FAILURE;
    }
    shown
}

fn main() -> glib::ExitCode {
    let began = Instant::now();
    // What the person changed, read once and before the words that are nearer than it (ADR 11240).
    let typed: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let delivered = if typed.iter().any(|word| word == FORMER_WINDOW) {
        viewer_gtk::CONFINED_AS_DELIVERED
    } else {
        viewer_gtk::DELIVERED
    };
    let start = at_launch(&typed, delivered);
    match start.list(&typed) {
        Ok(None) => {}
        Ok(Some(list)) => {
            for line in list.lines() {
                viewer_host::tell!("{line}");
            }
            return glib::ExitCode::SUCCESS;
        }
        Err(refused) => {
            viewer_host::say!("{refused}");
            return glib::ExitCode::FAILURE;
        }
    }
    let arguments = match arguments(start.words(), std::env::args().skip(1)) {
        Ok(arguments) => arguments,
        Err(Stops::NoDocument(usage)) => {
            viewer_host::say!("{usage}");
            let settings = start.words().into_parts().0;
            return without_a_document(start.keeper(), &typed, settings, None);
        }
        Err(Stops::Wrong(complaint)) => {
            viewer_host::say!("{complaint}");
            return glib::ExitCode::FAILURE;
        }
    };
    if let Some(errand) = arguments.errand.filter(|errand| !errand.needs_the_pages()) {
        let path = arguments.document.path;
        let typed = errand::without_it(&typed, Some(&path));
        let named = Some((errand, path));
        return without_a_document(start.keeper(), &typed, arguments.settings, named);
    }
    let trace = if arguments.topics == 0 {
        Trace::off(began)
    } else {
        Trace::of(arguments.topics, began)
    };
    trace.say(Topic::Launch, format_args!("arguments read"));
    if arguments.former_window {
        return former_window(&arguments, start.keeper(), trace);
    }
    let settings = arguments.settings;
    // **The document opens, and page one is interpreted, before GTK is asked for anything**
    // (ADR 1539): the display, the theme and the window take longer than the open does, and
    // neither needs the other until the first allocation joins them.
    let opening = match Opening::start(
        &arguments.document.path,
        arguments.document.fragment.clone(),
        arguments.widget_appearances,
        settings,
        arguments.reader.clone(),
    ) {
        Ok(opening) => std::cell::Cell::new(Some(opening)),
        Err(error) => {
            viewer_host::say!("{error}");
            return glib::ExitCode::FAILURE;
        }
    };
    // The graphics device comes up beside the document's read, off this thread, and page one is
    // drawn on it once it exists; nothing waits for its pipelines (ADR 2070).
    let lane = std::cell::Cell::new((!arguments.processor).then(viewer_gtk::device_lane));
    // `NON_UNIQUE` because this is a document viewer and two documents are two windows; without
    // it a second invocation would hand its file to the first process and exit, which is a
    // decision about how a desktop works rather than about how a PDF is read.
    let app = gtk4::Application::new(Some("org.pdfviewer.gtk"), gio::ApplicationFlags::NON_UNIQUE);
    // Every callback in the host holds itself *weakly*, so something has to hold it strongly for
    // as long as the application runs; this is that something.
    let held: std::cell::RefCell<Vec<std::rc::Rc<std::cell::RefCell<Host>>>> =
        std::cell::RefCell::new(Vec::new());
    app.connect_activate(move |app| {
        trace.say(Topic::Launch, format_args!("GTK ready"));
        // A non-unique application is activated once, so the document is taken the one time.
        let Some(opening) = opening.take() else {
            return;
        };
        let host = Host::open(app, opening, trace);
        host.borrow_mut().state_mut().keeper = start.keeper();
        host.borrow_mut().state_mut().shelf = start.keeper().shelf(viewer_gtk::CODEC);
        host.borrow_mut().state_mut().files = start.keeper().files();
        host.borrow_mut().state_mut().errand = arguments.errand;
        host.borrow_mut().retain_pages(arguments.proxy_pages);
        if let Some(lane) = lane.take() {
            host.borrow_mut().draw_on_the_device(lane);
        }
        host.borrow_mut().open_behind(arguments.also.clone());
        held.borrow_mut().push(host);
    });
    // GTK's own argument parsing is deliberately not given ours: `--trace` is this program's and
    // a document is a path rather than a GTK option.
    let ended = app.run_with_args::<&str>(&[]);
    // The window goes with what the application held.
    drop(app);
    if let Some(refused) = viewer_host::start::goes_back() {
        viewer_host::say!("{refused}");
        return glib::ExitCode::FAILURE;
    }
    ended
}

/// [`FORMER_WINDOW`]: nothing of the document is read on this side, so there is
/// no opening to start before GTK, and the worker's start overlaps GTK's own on the courier's
/// thread instead (ADR 5005). Every document named after the first opens behind it in a worker
/// and a tab of its own (ADR 5166).
fn former_window(
    arguments: &Arguments,
    keeper: viewer_host::kept_settings::Keeper,
    trace: Trace,
) -> glib::ExitCode {
    let path = arguments.document.path.clone();
    let also = arguments.also.clone();
    let confining = viewer_gtk::Confining {
        reader: arguments.reader.clone(),
        restrictions: arguments.settings.restrictions,
        links: arguments.settings.links,
        remote_documents: arguments.settings.remote_documents,
        import_data: arguments.settings.import_data,
        launched_documents: arguments.settings.launched_documents,
        embedded_documents: arguments.settings.embedded_documents,
        submissions: arguments.settings.submissions,
        print_losses: arguments.settings.print_losses,
        media_files: arguments.settings.media_files,
        fragment: arguments.document.fragment.clone(),
    };
    // The graphics device comes up beside the worker's start and GTK's, and the marks that cross
    // are offered to it first, as the in-process window's pages are (ADR 5023).
    let device =
        std::cell::Cell::new((!arguments.processor).then(viewer_gtk::ConfinedDevice::bring_up));
    let app = gtk4::Application::new(Some("org.pdfviewer.gtk"), gio::ApplicationFlags::NON_UNIQUE);
    let held = std::cell::RefCell::new(Vec::new());
    app.connect_activate(move |app| {
        trace.say(Topic::Launch, format_args!("GTK ready"));
        let window =
            viewer_gtk::ConfinedWindow::open(app, &path, confining.clone(), device.take(), trace);
        window.borrow_mut().keeps_in(keeper.clone());
        window.borrow().open_behind(also.clone());
        held.borrow_mut().push(window);
    });
    app.run_with_args::<&str>(&[])
}

#[cfg(test)]
mod tests {
    /// The command line on its own, over no file of settings.
    fn arguments(words: impl Iterator<Item = String>) -> Result<super::Arguments, String> {
        super::arguments(viewer_host::policy::Words::default(), words).map_err(
            |stops| match stops {
                super::Stops::Wrong(complaint) => complaint,
                super::Stops::NoDocument(usage) => usage,
            },
        )
    }

    /// A command line with no document is no mistake: it shows the window to choose one in.
    #[test]
    fn a_command_line_without_a_document_is_told_from_a_wrong_one() {
        let read = |word: &str| {
            let words = [word.to_owned()].into_iter();
            super::arguments(viewer_host::policy::Words::default(), words).expect_err("no document")
        };
        assert!(matches!(read("--cpu"), super::Stops::NoDocument(_)));
        assert!(matches!(read("--no-such-word"), super::Stops::Wrong(_)));
    }

    /// An errand is one of the table's and has its file (ADR 11657).
    #[test]
    fn an_errand_is_named_with_its_file() {
        let read = |words: &[&str]| arguments(words.iter().map(|&word| word.to_owned()));
        let smaller = read(&["--errand", "smaller", "a.pdf"]).expect("an errand and its file");
        assert_eq!(smaller.errand, Some(viewer_host::errand::Errand::Smaller));
        assert_eq!(smaller.document.path.to_string_lossy(), "a.pdf");
        assert!(read(&["--errand", "a.pdf"]).is_err());
        assert!(read(&["--errand", "smaller"]).is_err());
        assert!(read(&["--confined", "--errand", "smaller", "a.pdf"]).is_err());
    }

    #[test]
    fn a_fragment_is_split_off_the_path_undecoded() {
        // Annex O, and ADR 0209's rule: the text after `#` crosses exactly as it was written,
        // because percent-decoding belongs to whoever knows which component it is decoding.
        let read = arguments(["doc/x.pdf#nameddest=A%26B".to_owned()].into_iter())
            .expect("a path with a fragment is a document");
        assert_eq!(read.document.path.to_string_lossy(), "doc/x.pdf");
        assert_eq!(read.document.fragment.as_deref(), Some("nameddest=A%26B"));
    }

    /// Every document word after the first is a tab of its own, in the order it was typed.
    #[test]
    fn every_path_after_the_first_is_a_document_beside_it() {
        let read = arguments(
            [
                "a.pdf".to_owned(),
                "--trace".to_owned(),
                "b.pdf#page=2".to_owned(),
                "c.pdf".to_owned(),
            ]
            .into_iter(),
        )
        .expect("three documents");
        assert_eq!(read.document.path.to_string_lossy(), "a.pdf");
        let also: Vec<_> = read
            .also
            .iter()
            .map(|named| {
                (
                    named.path.to_string_lossy().into_owned(),
                    named.fragment.clone(),
                )
            })
            .collect();
        assert_eq!(
            also,
            [
                ("b.pdf".to_owned(), Some("page=2".to_owned())),
                ("c.pdf".to_owned(), None)
            ]
        );
    }

    /// Who reads the documents is this process unless the person says otherwise, and a worker is lent this
    /// machine's faces unless they say that too.
    #[test]
    fn the_documents_are_read_by_whom_the_person_says() {
        let read = |words: &[&str]| arguments(words.iter().map(|word| (*word).to_owned()));
        assert_eq!(
            read(&["x.pdf"]).expect("one document").reader.side,
            viewer_host::Side::Here
        );
        for (words, lent) in [
            (&["--confined", "x.pdf"][..], true),
            (&["--confined", "--no-machine-fonts", "x.pdf"][..], false),
        ] {
            let read = read(words).expect("one document");
            assert_eq!(read.reader.side, viewer_gtk::confined_side(lent));
            assert!(!read.former_window);
        }
        assert!(
            read(&["--no-machine-fonts", "x.pdf"]).is_err(),
            "this process has the faces already"
        );
        assert!(
            read(&["--former-confined-window", "x.pdf"])
                .expect("one document")
                .former_window
        );
    }

    /// `--proxy-pages` is the word `quorra` takes for the same setting, read by the one parser
    /// both toolkit windows share, and a count it cannot read is refused (ADR 1866).
    #[test]
    fn the_retained_pages_are_a_count_the_window_is_given() {
        let asked = arguments(["x.pdf".to_owned()].into_iter()).expect("a document");
        assert_eq!(asked.proxy_pages, viewer_host::stand_in::RETAINED_PAGES);
        let asked = arguments(
            [
                "--proxy-pages".to_owned(),
                "0".to_owned(),
                "x.pdf".to_owned(),
            ]
            .into_iter(),
        )
        .expect("a document");
        assert_eq!(asked.proxy_pages, 0);
        assert!(
            arguments(["--proxy-pages".to_owned(), "x.pdf".to_owned()].into_iter()).is_err(),
            "a document's name is not a count"
        );
    }

    #[test]
    fn an_unknown_trace_topic_is_refused_rather_than_ignored() {
        let complaint =
            arguments(["--trace=frames,wrong".to_owned(), "x.pdf".to_owned()].into_iter())
                .expect_err("a topic that does not exist is a mistake worth reporting");
        assert!(complaint.contains("wrong"), "{complaint}");
    }

    /// §6.3.2.2's default is the standard's, and this host's default is the other one.
    ///
    /// Worth a test rather than a comment because it is the one place `quorra-gtk` and
    /// `quorra` disagree about what a page is, and the flag that undoes it is what ADR 0245's
    /// two photographs were taken with.
    #[test]
    fn the_widgets_are_delegated_unless_the_flag_asks_for_them() {
        use pdf_model::view::WidgetAppearances;
        let asked = arguments(["x.pdf".to_owned()].into_iter()).expect("a document");
        assert_eq!(asked.widget_appearances, WidgetAppearances::Delegated);
        let asked =
            arguments(["--draw-widget-appearances".to_owned(), "x.pdf".to_owned()].into_iter())
                .expect("a document");
        assert_eq!(asked.widget_appearances, WidgetAppearances::Drawn);
    }

    /// §12.6.4.8's level is the reader's, and the word that sets it is one every window takes.
    ///
    /// **The defect this is written against is `doc/todo/30`'s levelness rule**, which two hosts
    /// of three have already failed once over `--ignore-restrictions` (ADR 0604): a word one
    /// window's parser takes and another's rejects is a policy that exists in one build. This is
    /// this window's end of it; `viewer-host`'s `four_levels_decide_whether_a_link_reaches_this_
    /// machine` is the other (ADR 1155).
    #[test]
    fn the_level_a_link_is_opened_at_is_the_readers_to_set() {
        let asked = arguments(["x.pdf".to_owned()].into_iter()).expect("a document");
        assert_eq!(
            asked.settings.links,
            viewer_host::Links::Ask,
            "nothing is handed to another program without a keypress, and nothing has to be \
             configured before a link works"
        );
        for level in viewer_host::Links::ALL {
            let word = format!("{}{}", viewer_host::LINKS, level.as_str());
            let asked = arguments([word.clone(), "x.pdf".to_owned()].into_iter())
                .unwrap_or_else(|complaint| panic!("{word}: {complaint}"));
            assert_eq!(asked.settings.links, level);
        }
        let complaint = arguments(
            [
                format!("{}sometimes", viewer_host::LINKS),
                "x.pdf".to_owned(),
            ]
            .into_iter(),
        )
        .expect_err("a level that does not exist is a mistake worth reporting");
        assert!(complaint.contains("sometimes"), "{complaint}");
    }

    #[test]
    fn a_run_with_no_document_says_how_to_run_it() {
        let complaint = arguments(std::iter::empty()).expect_err("a document is required");
        assert!(complaint.starts_with("usage:"), "{complaint}");
    }

    /// The word this window's refusal names has to be a word this program takes.
    ///
    /// **Written against the defect rather than for the feature.** `NativeWindow::react` answers
    /// `viewer_core::Event::Refused` with a sentence naming `--ignore-restrictions`, and an
    /// `arguments` that answered that same word with *"is not an option this program has"* and exit
    /// 1 would make `CLAUDE.md`'s "it shall always be possible to turn them off" false while the
    /// sentence says it is true. The constant is what ties the sentence and the parser together;
    /// this asserts the parser's end of it and `viewer-host`'s
    /// `the_refusal_names_the_word_that_turns_the_restrictions_off` the other. ADR 0604.
    #[test]
    fn the_word_the_refusal_names_turns_the_restrictions_off() {
        use pdf_model::restriction::Operation;
        use viewer_core::{RestrictionLevel, RestrictionPolicy};
        let asked = arguments(
            [
                viewer_host::IGNORE_RESTRICTIONS.to_owned(),
                "x.pdf".to_owned(),
            ]
            .into_iter(),
        )
        .expect("a document");
        assert_eq!(
            asked.settings.restrictions,
            RestrictionPolicy::uniform(RestrictionLevel::Off)
        );
        let asked = arguments(["x.pdf".to_owned()].into_iter()).expect("a document");
        assert_eq!(
            asked.settings.restrictions,
            RestrictionPolicy::default(),
            "every operation off, because `CLAUDE.md` says a document's restrictions are low \
             priority and that turning them off shall always be possible"
        );

        let asked =
            arguments(["--restrictions=copy:warn".to_owned(), "x.pdf".to_owned()].into_iter())
                .expect("a document");
        assert_eq!(
            asked.settings.restrictions.level(Operation::Extract),
            RestrictionLevel::Warn
        );
        assert_eq!(
            asked.settings.restrictions.level(Operation::Annotate),
            RestrictionLevel::Off,
            "an operation the list did not name keeps the level it had"
        );
    }
}
