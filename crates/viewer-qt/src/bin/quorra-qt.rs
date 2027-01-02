//! The Qt 6 viewer: `quorra-qt [--trace[=topics]] <file.pdf[#fragment]>...`.
//!
//! A third program beside `quorra` and `quorra-gtk`, and deliberately not a flag on
//! either: the three differ in their *toolkit* and in nothing else, which is the claim
//! `viewer-core` exists to make and which a single binary linking all three would stop making.
//!
//! `CLAUDE.md` makes the launch path a measured thing, so `--trace=launch` prints the same shape
//! of timeline the other two do: arguments read, window built, first resize, document opened,
//! first frame on the screen — in `viewer-host`'s one format, so that the two native hosts'
//! timelines can be read side by side.

#![deny(unsafe_code)]

use std::time::Instant;

use pdf_model::view::WidgetAppearances;
use viewer_host::errand::{self, Errand};
use viewer_host::kept_settings::at_launch;
use viewer_host::native_window::NativeWindow;
use viewer_host::{IGNORE_RESTRICTIONS, Topic, Trace, parse_topics};
use viewer_qt::Host;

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
    /// How many milliseconds to run for before quitting, or zero to run until closed.
    ///
    /// A window under `Xvfb` has nobody to close it, and a test that killed the process could not
    /// tell a clean exit from a crash. `viewer-gtk` has no equivalent and is stopped with a
    /// signal; this is the better of the two and is the one thing this host has that the other
    /// does not.
    quit_after: i32,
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
}

/// Why a command line opens no document.
#[derive(Debug, PartialEq, Eq)]
enum Stops {
    /// It names none, which is no mistake.
    NoDocument {
        /// What this program takes.
        usage: String,
        /// `--quit-after`, which holds for this window too.
        quit_after: i32,
    },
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
    let mut quit_after = 0;
    let mut proxy_pages = viewer_host::stand_in::RETAINED_PAGES;
    let mut processor = false;
    let mut errand = None;
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        if said
            .take(std::ffi::OsStr::new(&word), &mut words)
            // This reading's answer is the sentence printed before the program exits.
            .map_err(|refused| refused.to_string())?
            .is_some()
        {
            // One of the reader's words, with its value taken from the words after it, or one of
            // the words a window's settings are read from — the reading every window shares,
            // rather than `QCommandLineParser`'s (ADRs 1581, 2120, 2156).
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
        } else if word == "--trace" {
            topics = parse_topics("")?;
        } else if let Some(list) = word.strip_prefix("--trace=") {
            topics = parse_topics(list)
                .map_err(|unknown| format!("--trace: {unknown} names no topic"))?;
        } else if let Some(millis) = word.strip_prefix("--quit-after=") {
            quit_after = millis
                .parse::<i32>()
                .map_err(|_| format!("--quit-after: {millis} is not a millisecond count"))?;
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
    let mut documents = documents.into_iter();
    if let Some(errand) = errand
        && documents.len() == 0
    {
        let without = format!("{} {} needs a file after it", errand::WORD, errand.word());
        return Err(Stops::Wrong(without));
    }
    let document = documents.next().ok_or_else(|| {
        let usage = format!(
            "usage: quorra-qt [--trace[=topics]] [--draw-widget-appearances] \
             [{IGNORE_RESTRICTIONS}] [--restrictions=copy:ask,annotate:on] \
             [--links=refuse|ask|warn|open] [--remote-documents=refuse|ask|warn|open] \
             [--embedded-documents=refuse|ask|warn|open] [--submissions=refuse|ask|warn|send] \
             [--launched-documents=refuse|ask|warn|open] \
             [--media-files=refuse|ask|warn|open] [--separations=on|off] {} \
             [--proxy-pages N] \
             [--cpu] [--quit-after=<ms>] [--errand <{}>] <file.pdf>...",
            viewer_host::ReaderWords::USAGE,
            Errand::ALL.map(Errand::word).join("|")
        );
        Stops::NoDocument { usage, quit_after }
    })?;
    let (settings, reader) = said.into_parts();
    Ok(Arguments {
        document,
        also: documents.collect(),
        topics,
        widget_appearances,
        settings,
        quit_after,
        reader,
        proxy_pages,
        processor,
        errand,
    })
}

/// Nothing was named: a window to choose it in, and then this program again with what was chosen
/// (ADR 11405). An errand that is `begun` is done in it.
fn without_a_document(
    keeper: viewer_host::kept_settings::Keeper,
    typed: &[std::ffi::OsString],
    quit_after: i32,
    settings: viewer_host::Settings,
    begun: Option<(Errand, std::path::PathBuf)>,
) -> std::process::ExitCode {
    let mut start = viewer_host::start::Start::new(keeper).under(settings);
    if let Some((errand, path)) = begun {
        // It is none on the pages, so the window is not done with it.
        let _not_done = start.takes_up(errand, path);
    }
    let start = viewer_qt::choose(start, quit_after);
    if let Some(refused) = start.goes_on(typed) {
        viewer_host::say!("{refused}");
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}

fn main() -> std::process::ExitCode {
    let began = Instant::now();
    // What the person changed, read once and before the words that are nearer than it (ADR 11240).
    let typed: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let start = at_launch(&typed, viewer_qt::DELIVERED);
    match start.list(&typed) {
        Ok(None) => {}
        Ok(Some(list)) => {
            for line in list.lines() {
                viewer_host::tell!("{line}");
            }
            return std::process::ExitCode::SUCCESS;
        }
        Err(refused) => {
            viewer_host::say!("{refused}");
            return std::process::ExitCode::FAILURE;
        }
    }
    let arguments = match arguments(start.words(), std::env::args().skip(1)) {
        Ok(arguments) => arguments,
        Err(Stops::NoDocument { usage, quit_after }) => {
            viewer_host::say!("{usage}");
            let settings = start.words().into_parts().0;
            return without_a_document(start.keeper(), &typed, quit_after, settings, None);
        }
        Err(Stops::Wrong(complaint)) => {
            viewer_host::say!("{complaint}");
            return std::process::ExitCode::FAILURE;
        }
    };
    if let Some(errand) = arguments.errand.filter(|errand| !errand.needs_the_pages()) {
        let path = arguments.document.path;
        let typed = errand::without_it(&typed, Some(&path));
        let (quit_after, settings) = (arguments.quit_after, arguments.settings);
        let named = Some((errand, path));
        return without_a_document(start.keeper(), &typed, quit_after, settings, named);
    }
    let trace = if arguments.topics == 0 {
        Trace::off(began)
    } else {
        Trace::of(arguments.topics, began)
    };
    trace.say(Topic::Launch, format_args!("arguments read"));

    // The graphics device comes up beside the document's read, off this thread, and page one is
    // drawn on it once it exists; nothing waits for its pipelines (ADR 2070).
    let lane = (!arguments.processor).then(viewer_qt::device_lane);
    let mut host = match Host::open(
        &arguments.document.path,
        arguments.document.fragment,
        arguments.widget_appearances,
        arguments.settings,
        arguments.reader,
        trace,
    ) {
        Ok(host) => host,
        Err(error) => {
            viewer_host::say!("{error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    host.state_mut().keeper = start.keeper();
    host.state_mut().shelf = start.keeper().shelf(viewer_qt::CODEC);
    host.state_mut().files = start.keeper().files();
    host.state_mut().errand = arguments.errand;
    host.retain_pages(arguments.proxy_pages);
    if let Some(lane) = lane {
        host.draw_on_the_device(lane);
    }
    host.open_behind(arguments.also);
    trace.say(
        Topic::Launch,
        format_args!("host ready, handing Qt the loop"),
    );
    let code = viewer_qt::run(host, arguments.quit_after);
    if let Some(refused) = viewer_host::start::goes_back() {
        viewer_host::say!("{refused}");
        return std::process::ExitCode::FAILURE;
    }
    if code == 0 {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    /// The command line on its own, over no file of settings.
    fn arguments(words: impl Iterator<Item = String>) -> Result<super::Arguments, String> {
        super::arguments(viewer_host::policy::Words::default(), words).map_err(
            |stops| match stops {
                super::Stops::Wrong(complaint) => complaint,
                super::Stops::NoDocument { usage, .. } => usage,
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
        assert!(matches!(read("--cpu"), super::Stops::NoDocument { .. }));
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
    /// The same test `quorra-gtk` carries, because the two hosts must agree about it: a native
    /// form host places a control over every widget, so leaving the appearance underneath would
    /// be the duplication ADR 0244 photographed and ADR 0245 removed.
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

    #[test]
    fn a_quit_after_that_is_not_a_number_is_refused() {
        let complaint = arguments(["--quit-after=soon".to_owned(), "x.pdf".to_owned()].into_iter())
            .expect_err("a millisecond count is a number");
        assert!(complaint.contains("soon"), "{complaint}");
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
    /// The same test `quorra-gtk` carries, and the same defect behind it: `NativeWindow::react`
    /// answered `viewer_core::Event::Refused` with a sentence naming `--ignore-restrictions` while
    /// `arguments` answered that word with *"is not an option this program has"* and exit 1. Two
    /// hosts wrote the sentence independently and both got it wrong the same way, which is what a
    /// copied sentence does. ADR 0604.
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

        // And the level a person can now name per operation, which is the half of `doc/todo/38`
        // that was owed (ADR 1144).
        let asked = arguments(
            [
                "--restrictions=copy:ask,annotate:on".to_owned(),
                "x.pdf".to_owned(),
            ]
            .into_iter(),
        )
        .expect("a document");
        assert_eq!(
            asked.settings.restrictions.level(Operation::Extract),
            RestrictionLevel::Ask
        );
        assert_eq!(
            asked.settings.restrictions.level(Operation::Annotate),
            RestrictionLevel::On
        );
        assert_eq!(
            asked.settings.restrictions.level(Operation::FillInForm),
            RestrictionLevel::Off,
            "an operation the list did not name keeps the level it had"
        );
        assert!(
            arguments(["--restrictions=copy:maybe".to_owned(), "x.pdf".to_owned()].into_iter())
                .is_err(),
            "a level this program does not have is a sentence rather than a guess"
        );
    }
}
