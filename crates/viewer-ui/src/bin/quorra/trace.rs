//! `--trace`: which lines are printed, and what each of them says.
//!
//! One module because these are one decision seen from three places. The topics decide *whether*
//! a line is printed, [`Trace`] decides what it looks like and what clock it carries, and the
//! three `describe_*` functions decide what a window event, a command and an event are called —
//! and a name nobody can turn off is as useless as a topic that names nothing. The graphics
//! stack's own voice is here for the same reason: it is silent until something receives it, and
//! `--trace` is what does.

use viewer_core::{Command, Edit, Entered, Event};
use winit::event::WindowEvent;

/// What a trace line is *about*.
///
/// **The answer to "a verbosity that is not all-or-nothing", and it is a set rather than a
/// level** — ADR 0227 has the argument. The short of it: these seven are not ordered. A person
/// chasing a slow frame wants `frames` and nothing else; a person chasing a window that never
/// appears wants `launch` and `window`; a level would have to decide which of those is "more
/// verbose" than the other, and there is no such fact. 285 of the 1490 lines of the trace that
/// raised that ADR were pointer moves, and `--trace=-pointer` is the whole of what that person
/// needed to type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Topic {
    /// The launch timeline, the graphics device's bring-up, and the line that closes pipeline
    /// compilation.
    Launch,
    /// One line per frame with its stages, and the summary at exit.
    Frames,
    /// Commands handed to `viewer-core` and the events that came back — pointer moves excepted,
    /// because they are the flood.
    Events,
    /// Window events from winit, the pointer's excepted for the same reason.
    Window,
    /// Pointer movement, both the window event and the command it becomes.
    Pointer,
    /// The accessibility bridge and what it publishes.
    Access,
    /// How many shapes a selection is, which is the number `doc/todo/13` turned on.
    Selection,
    /// What a document-wide search cost, and what its readback cache is holding afterwards.
    Search,
    /// What the sidebar's eight panels hold, and what §12.3.4's cost to build.
    ///
    /// The two native hosts have had `viewer_host::Topic::Panel` since they had panels; this host
    /// drew six lists and could not say what any of them cost. It is the one topic where the
    /// *number* is a rule rather than a curiosity: `CLAUDE.md` section 2 forbids thumbnail
    /// generation on the launch path, and a panel's build time is where a host finds out it has
    /// moved eager work rather than removed it.
    Panel,
}

impl Topic {
    /// Every topic, in the order `--trace=?` lists them.
    const ALL: [Self; 9] = [
        Self::Launch,
        Self::Frames,
        Self::Events,
        Self::Window,
        Self::Pointer,
        Self::Access,
        Self::Selection,
        Self::Search,
        Self::Panel,
    ];

    /// What a person types after `--trace=`.
    fn name(self) -> &'static str {
        match self {
            Self::Launch => "launch",
            Self::Frames => "frames",
            Self::Events => "events",
            Self::Window => "window",
            Self::Pointer => "pointer",
            Self::Access => "access",
            Self::Selection => "selection",
            Self::Search => "search",
            Self::Panel => "panel",
        }
    }

    /// This topic's place in [`Trace::topics`].
    fn bit(self) -> u16 {
        match self {
            Self::Launch => 1,
            Self::Frames => 1 << 1,
            Self::Events => 1 << 2,
            Self::Window => 1 << 3,
            Self::Pointer => 1 << 4,
            Self::Access => 1 << 5,
            Self::Selection => 1 << 6,
            Self::Search => 1 << 7,
            Self::Panel => 1 << 8,
        }
    }

    /// The topic a word names, or `None` for a word that is not one.
    fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|topic| topic.name() == word)
    }
}

/// Every topic at once: what a bare `--trace` asks for, and what `all` names.
const EVERY_TOPIC: u16 = 0x1ff;

/// Whether to say what is happening, about what, and since when.
///
/// `Copy`, deliberately: this is read from inside methods that already hold `&mut self`, and a
/// borrowing instrument would have to be argued with at every call site.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Trace {
    /// The set of [`Topic`] bits `--trace` asked for; zero when it was not given at all.
    pub(crate) topics: u16,
    /// `main`'s first `Instant`, so that every line can carry a clock.
    ///
    /// **ADR 0227**: every line of the trace that raised it carried a *duration* and
    /// none carried a time, so the interval a person actually waited could not be recovered and
    /// a gap in the log could not be told from a run of cheap work. One `std::time::Instant::elapsed` per
    /// line — tens of nanoseconds against a `println!` that costs microseconds.
    began: std::time::Instant,
}

impl Trace {
    /// Nothing is traced, which is what a run without the flag gets — and what every run starts
    /// as, since the flag may appear anywhere on the command line.
    pub(crate) fn off(began: std::time::Instant) -> Self {
        Self { topics: 0, began }
    }

    /// Whether anything at all is traced, which is what decides the graphics stack's own voice.
    pub(crate) fn any(self) -> bool {
        self.topics != 0
    }

    /// Whether lines about `topic` are wanted.
    pub(crate) fn on(self, topic: Topic) -> bool {
        self.topics & topic.bit() != 0
    }

    /// One line, stamped with the seconds since this process started.
    ///
    /// The check is repeated here even where the caller has already made it, because the caller
    /// makes it to avoid *formatting* the arguments and this makes it to avoid printing them —
    /// a call site that forgot the first is quiet rather than wrong.
    pub(crate) fn say(self, topic: Topic, what: std::fmt::Arguments<'_>) {
        if !self.on(topic) {
            return;
        }
        viewer_host::trace_line!("trace: {:9.3} {what}", self.began.elapsed().as_secs_f64());
    }

    /// A continuation of the line above: indented under the message column, and carrying no
    /// clock of its own because it happened at the same moment.
    pub(crate) fn more(self, topic: Topic, what: std::fmt::Arguments<'_>) {
        if !self.on(topic) {
            return;
        }
        viewer_host::trace_line!("trace: {:9}   {what}", "");
    }
}

/// The stand-in policy's lines are this trace's `frames` topic (ADR 2052).
impl viewer_device::FrameLines for Trace {
    fn say(self, what: std::fmt::Arguments<'_>) {
        Trace::say(self, Topic::Frames, what);
    }
}

/// The set of topics a `--trace` argument asks for, or the word that named none of them.
///
/// Empty asks for everything, which is what a bare `--trace` has always meant and what the
/// project owner's own invocation types. A list that *starts* with a subtraction is read as
/// "everything except", because `--trace=-pointer` can mean nothing else and demanding
/// `--trace=all,-pointer` would be a rule with no purpose but to be remembered.
pub(crate) fn parse_topics(list: &str) -> Result<u16, String> {
    if list.is_empty() {
        return Ok(EVERY_TOPIC);
    }
    let mut topics = if list.starts_with('-') {
        EVERY_TOPIC
    } else {
        0
    };
    for word in list.split(',') {
        let (word, remove) = match word.strip_prefix('-') {
            Some(rest) => (rest, true),
            None => (word, false),
        };
        if word == "all" {
            topics = if remove { 0 } else { EVERY_TOPIC };
            continue;
        }
        let Some(topic) = Topic::parse(word) else {
            return Err(word.to_owned());
        };
        if remove {
            topics &= !topic.bit();
        } else {
            topics |= topic.bit();
        }
    }
    Ok(topics)
}

/// The topics `--trace=` accepts, for a message that has to list them.
pub(crate) fn topic_names() -> String {
    Topic::ALL
        .iter()
        .map(|topic| topic.name())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Receives what `wgpu`, `vello` and `naga` say about themselves.
///
/// Those three write to the `log` facade, and a facade with nothing behind it drops every record
/// — which is why a page that would not draw produced no output at all (ADR 0126). Twenty lines
/// rather than a logging framework: there is one destination, one format, and one filter, and a
/// configuration language for those would be longer than this.
struct Speak {
    /// The most detailed level to print, from `PDFVIEWER_LOG`.
    level: log::LevelFilter,
}

impl log::Log for Speak {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= self.level
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            let said = format!("{}: {}: {}", record.level(), record.target(), record.args());
            // A driver's message is a paragraph with its shader in it, and is kept one.
            eprintln!("{}", viewer_host::untrusted::lines(said.as_bytes()));
        }
    }

    fn flush(&self) {}
}

/// Installs [`Speak`], at `PDFVIEWER_LOG`'s level or `warn`.
///
/// `warn` by default because that is the level at which a graphics driver says something is
/// wrong; `PDFVIEWER_LOG=debug` is what to set when *nothing* is wrong and the question is what
/// the device is doing.
pub(crate) fn speak_up() {
    let level = match std::env::var("PDFVIEWER_LOG").unwrap_or_default().as_str() {
        "error" => log::LevelFilter::Error,
        "info" => log::LevelFilter::Info,
        "debug" => log::LevelFilter::Debug,
        "trace" => log::LevelFilter::Trace,
        _ => log::LevelFilter::Warn,
    };
    // A failure here means a logger is already installed, which nothing else in this program
    // does; there is no second thing to try and nothing is lost by carrying on quietly.
    if log::set_boxed_logger(Box::new(Speak { level })).is_ok() {
        log::set_max_level(level);
    }
}

/// One line naming a window event, for `--trace`.
pub(crate) fn describe_window_event(event: &WindowEvent) -> String {
    match event {
        WindowEvent::RedrawRequested => "redraw requested".to_owned(),
        WindowEvent::Resized(size) => format!("resized to {}x{}", size.width, size.height),
        WindowEvent::KeyboardInput { event, .. } => {
            format!("key {:?} {:?}", event.logical_key, event.state)
        }
        WindowEvent::MouseInput { state, button, .. } => format!("mouse {button:?} {state:?}"),
        WindowEvent::CloseRequested => "close requested".to_owned(),
        other => format!("{other:?}"),
    }
}

/// RFC 0008 section 6.3's level, by what the viewer was handed (ADR 1616).
fn describe_scripting(scripting: &viewer_core::Scripting) -> &'static str {
    match scripting {
        viewer_core::Scripting::Off => "scripts off",
        viewer_core::Scripting::Ask(_) => "scripts: ask before the first",
        viewer_core::Scripting::Run(_) => "scripts run",
    }
}

/// A script's answer as the trace says it: the button, or how many characters were typed — never
/// the text, which may be a password (ADR 1628).
fn describe_script_answer(answer: &viewer_core::ScriptAnswer) -> String {
    match answer {
        viewer_core::ScriptAnswer::Pressed(button) => format!("answer script {}", button.label()),
        viewer_core::ScriptAnswer::Typed(Some(text)) => {
            format!("answer script typed, {} character(s)", text.chars().count())
        }
        viewer_core::ScriptAnswer::Typed(None) => "answer script cancelled".to_owned(),
        viewer_core::ScriptAnswer::Unanswerable => "answer script unanswerable".to_owned(),
    }
}

/// One line naming a command, for `--trace`.
///
/// The command's own `Debug` would print a document's bytes and a raster's pixels, which is not a
/// line. This is what a person following a page turn needs to see.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per variant of `viewer_core::Command`, and the count is that enum's; split, \
              the compiler could no longer name the variant nobody described"
)]
pub(crate) fn describe_command(command: &Command) -> String {
    match command {
        Command::Open { id, bytes, .. } => format!("open {:?}, {} bytes", id, bytes.len()),
        Command::Close(id) => format!("close {id:?}"),
        Command::ShowComment { page, annotation } => {
            format!(
                "show the comment {annotation:?} of page {}",
                page.saturating_add(1)
            )
        }
        Command::DrawPale(pale) => format!("draw {} annotations pale", pale.len()),
        // Table 203's and Table 204's `/NewWindow true`: the name a second document would open
        // under, or the reserve emptied (ADR 1263).
        Command::Beside(name) => name.map_or_else(
            || "beside: no name in reserve".to_owned(),
            |name| format!("beside {name:?}"),
        ),
        Command::OpensElsewhere(name) => format!("beside {name:?}, in a viewer of its own"),
        Command::ReachedBy { id, link } => {
            format!("{id:?} is reached by a link to {}", link.file.name())
        }
        Command::Print(printing) => describe_printing(*printing),
        Command::Archive(asked) => format!("archive to {} under {:?}", asked.target, asked.profile),
        // Every operation's level, because a policy where five are `Off` and one is `Ask` is not
        // legible from one of the six (ADR 1144).
        // And which scope it is about, because *for this document* and *for this window* are two
        // policies and a line naming neither would be about whichever the reader guessed (ADR
        // 1145). A departure the document does not make prints as a dash rather than as a level.
        Command::Restrict(scope) => format!(
            "restrictions {}",
            match scope {
                viewer_core::RestrictionScope::Window(policy) => format!(
                    "in this window {}",
                    viewer_core::RestrictionPolicy::OPERATIONS
                        .map(|operation| format!(
                            "{}:{:?}",
                            viewer_core::RestrictionPolicy::word(operation),
                            policy.level(operation)
                        ))
                        .join(" ")
                ),
                viewer_core::RestrictionScope::Document(departures) => format!(
                    "for this document {}",
                    viewer_core::RestrictionPolicy::OPERATIONS
                        .map(|operation| format!(
                            "{}:{}",
                            viewer_core::RestrictionPolicy::word(operation),
                            departures
                                .level(operation)
                                .map_or_else(|| "-".to_owned(), |level| format!("{level:?}"))
                        ))
                        .join(" ")
                ),
            }
        ),
        Command::Copy => "copy the selection".to_owned(),
        // The anchors' *count* and where they came from, never the certificates: a trace line is
        // read beside a verdict, and what a reader needs is whose store it was computed under.
        Command::Trust(policy) => format!(
            "trust {} anchor(s) from {:?}, {:?}",
            policy.anchors.len(),
            policy.anchors.source(),
            policy.acceptance
        ),
        // Whether a key is held, and its `Debug`'s two lengths: never a byte of the key (ADR 2822).
        Command::Recipient(key) => format!("recipient key {key:?}"),
        // The files' count and where they came from, never their bytes, for the line above's
        // reason: what a reader needs beside an imported page is whose files it came out of.
        Command::References(files) => {
            format!("{} reference file(s) from {:?}", files.len(), files.source)
        }
        Command::Audience(audience) => format!(
            "audience: {} name(s), {} title(s), {} organisation(s), language {:?}",
            audience.reader.individual.len(),
            audience.reader.title.len(),
            audience.reader.organisation.len(),
            audience.language
        ),
        // Table 166's `/M`, as §7.9.4 spells it, because that is the form it reaches the file in
        // and a trace read beside a saved document has to be comparable with it.
        Command::Clock(at) => match at {
            Some(at) => format!("clock {}", pdf_model::attachment::filing::pdf_date(*at)),
            None => "clock: nothing stated".to_owned(),
        },
        // Table 172's `/T` is a person's name, so a trace says whether one was stated and never
        // what it is: a trace is a file a person may hand to somebody else (ADR 4175).
        Command::Author(name) => match name {
            Some(_) => "annotation author stated".to_owned(),
            None => "annotation author: nothing stated".to_owned(),
        },
        // ISO 14289-1 section 7.2's language, a tag and no person's text (ADR 4957).
        Command::TypingLanguage(language) => match language {
            Some(tag) => format!("typing language {tag}"),
            None => "typing language: nothing stated".to_owned(),
        },
        Command::Separations(simulate) => format!("separation simulation {simulate}"),
        Command::LayoutWhereUnstated(layout) => {
            format!("page layout {layout:?} where a document states none")
        }
        Command::Guidelines(shown) => format!("page-boundary guidelines {shown}"),
        Command::NullFontSubstitute(substitute) => {
            format!("substitute for a null /Font entry {substitute}")
        }
        Command::PlaysHere(plays) => format!("plays a WAVE clip here {plays}"),
        Command::ShowsVideoHere(shows) => format!("shows a video clip here {shows}"),
        Command::OpensMediaWindows(screens) => format!("opens a clip's window here {screens:?}"),
        Command::PlayingIn { document, screen } => format!(
            "a sound of document {} plays in {:?}",
            document.0,
            screen.map(|screen| screen.annotation)
        ),
        Command::InHand {
            document,
            annotation,
            in_hand,
        } => format!(
            "a clip of document {} associated with {annotation:?} in a player's hands {in_hand}",
            document.0
        ),
        Command::Oversize(oversize) => format!("oversized pages {oversize:?}"),
        Command::MemoBudget(bytes) => format!("document memo {bytes} bytes"),
        Command::SequenceBudget(budget) => {
            format!("script sequences {} ms", budget.as_millis())
        }
        Command::InAnswerTo { question, answer } => {
            format!(
                "to question {}: {}",
                question.get(),
                describe_command(answer)
            )
        }
        Command::Answer { proceed, .. } => format!("answer {proceed}"),
        Command::Scripts(scripting) => describe_scripting(scripting).to_owned(),
        Command::AnswerScripts { proceed, .. } => format!("answer scripts {proceed}"),
        Command::AnswerScript { answer, .. } => describe_script_answer(answer),
        Command::Delegate(appearances) => format!("widget appearances {appearances:?}"),
        Command::Tick { millis } => format!("tick {millis} ms"),
        Command::Keys(keys) => format!(
            "keys: shift {}, control {}",
            if keys.shift { "down" } else { "up" },
            if keys.modifier { "down" } else { "up" }
        ),
        Command::Present(mode) => format!("presentation {mode:?}"),
        Command::Layout(layout) => format!("page layout {layout:?}"),
        Command::RotateView(asked) => format!("rotate the view {asked:?}"),
        Command::Focus(id) => format!("focus {id:?}"),
        Command::Resize {
            width,
            height,
            scale,
        } => format!("resize {width}x{height} at {scale}"),
        Command::GoTo(target) => format!("go to {target:?}"),
        Command::Zoom { zoom, at } => format!("zoom {zoom:?} at {at:?}"),
        Command::Scroll { dx, dy } => format!("scroll {dx} {dy}"),
        Command::View(view) => format!(
            "view page {} zoom {:?} scroll {} {}",
            view.page, view.zoom, view.scroll.0, view.scroll.1
        ),
        Command::History(way) => format!("history {way:?}"),
        Command::SetGroup { group, on } => format!("layer {group:?} {on}"),
        Command::Activate(object) => format!("activate {object:?}"),
        Command::Extract { name } => format!("extract {name:?}"),
        Command::Pointer { at, action } => format!("pointer {action:?} at {at:?}"),
        Command::Select(what) => format!("select {what:?}"),
        Command::Focused(move_to) => format!("focus {move_to:?} annotation"),
        Command::CommitField { field, by } => format!("commit field {field:?} ({by:?})"),
        Command::CancelField { field } => format!("abandon the typing in field {field:?}"),
        Command::OpeningList { field } => format!("drop down the list of field {field:?}"),
        Command::OpenedList { field } => format!("the list of field {field:?} is displayed"),
        Command::Presented => "the first frame presented: the open sequence".to_owned(),
        // A field's characters are counted and not printed: the field may be Table 231 bit 14's
        // password, and nothing in the command says so.
        Command::Edit(Edit::SetField {
            field,
            value: Entered::Text(text),
        }) => format!(
            "edit field {field:?}, {} character(s)",
            text.chars().count()
        ),
        Command::Edit(edit) => format!("edit {edit:?}"),
        Command::Undo => "undo".to_owned(),
        Command::BackTo(at) => format!("back to {} and {}", at.edits, at.acts),
        Command::TakeOut(at) => format!("take out {} and {}", at.edits, at.acts),
        Command::ShowChange(at) => format!("show change {} and {}", at.edits, at.acts),
        Command::Redo => "redo".to_owned(),
        Command::Save => "save".to_owned(),
        Command::SaveRevocation => "save with the fetched revocation material".to_owned(),
        Command::SaveFreshCopy {
            document,
            protection,
        } => format!("save a fresh copy of {document:?} ({protection:?})"),
        Command::Written { document, save } => {
            format!("save {} of {document:?} is on disk", save.get())
        }
        Command::OnDisk { document } => format!("{document:?} as it stands is on disk"),
        Command::Reopened { document, .. } => format!("{document:?} is open again"),
        Command::AsSigned(None) => "show the document as it is".to_owned(),
        Command::AsSigned(Some(signature)) => format!("show it as signature {signature} signed it"),
        Command::OpenSignedRevision { id, of, signature } => {
            format!("open {id:?} as signature {signature} of {of:?} signed it")
        }
        Command::OpenEarlierState { id, of, state } => {
            format!("open {id:?} as state {state} of {of:?}")
        }
        Command::Report => "report on the document".to_owned(),
        Command::Respond { source, bytes, .. } => format!("respond from {source}, {}", bytes.len()),
        Command::Unanswered { document } => format!("unanswered submission of {}", document.0),
        Command::PolicyCopy { policy, copy, .. } => {
            format!("policy copy from {}, {}", policy.url, copy.len())
        }
        Command::RevocationMaterial { url, material, .. } => {
            format!("revocation material from {url}, {}", material.len())
        }
        Command::Supply { purpose, bytes } => format!(
            "supply {purpose:?}, {}",
            bytes
                .as_ref()
                .map_or_else(|| "declined".to_owned(), |b| format!("{} bytes", b.len()))
        ),
        Command::SupplyFor {
            document,
            purpose,
            bytes,
        } => format!(
            "supply {purpose:?} for document {}, {}",
            document.0,
            bytes
                .as_ref()
                .map_or_else(|| "declined".to_owned(), |b| format!("{} bytes", b.len()))
        ),
        Command::Find(find) => format!("find {find:?}"),
        Command::RenderReady { token, .. } => format!("render ready {token:?}"),
        Command::Declined { page, declined, .. } => format!(
            "declined on page {}: {} mark(s)",
            page.saturating_add(1),
            declined.len()
        ),
    }
}

/// One line naming which end of §8.11.4.5's print operation a message is.
///
/// The sheet and the resolution, because those are what a print job changes about a *page*;
/// everything else a dialogue offers changes how many sheets come out and in what order.
fn describe_printing(printing: viewer_core::Printing) -> String {
    let (end, sheet) = match printing {
        viewer_core::Printing::Start(sheet) => ("start", sheet),
        viewer_core::Printing::Paper(sheet) => ("paper", sheet),
        viewer_core::Printing::Finish => return "print finish".to_owned(),
        viewer_core::Printing::Hidden { annotation, hidden } => {
            return format!("print with {annotation:?} hidden {hidden}");
        }
        viewer_core::Printing::OntoPress => return "print onto the press".to_owned(),
    };
    format!(
        "print {end} on {} at {:.1} px/pt",
        sheet.media.map_or_else(
            || "the page's own media box".to_owned(),
            |media| format!("{media:?}")
        ),
        sheet.scale
    )
}

/// One line naming an event, for `--trace`.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per event the core sends, with no catch-all, so that an event added there \
              is named here; splitting the match would only split the list"
)]
pub(crate) fn describe_event(event: &Event) -> String {
    match event {
        Event::Opened { pages, .. } => format!("opened, {pages} page(s)"),
        Event::OpenFailed { reason, .. } => format!("open failed: {reason}"),
        Event::PasswordRequired { .. } => "a password is required".to_owned(),
        Event::RecipientRequired { .. } => "a recipient certificate is required".to_owned(),
        Event::Closed(_) => "closed".to_owned(),
        Event::Printing { pages, .. } => format!("printing, {pages} page(s)"),
        Event::ListOpens { field, .. } => format!("the list of field {field:?} may drop down"),
        Event::Archiving { bytes, asked, .. } => format!(
            "archiving {} bytes to {} under {:?}",
            bytes.len(),
            asked.target,
            asked.profile
        ),
        Event::PageChanged { index, of, .. } => format!("page {} of {of}", index.saturating_add(1)),
        Event::NeedsRender(request) => format!(
            "needs render: page {}, {}x{}, {} command(s), {:?}",
            request.page.saturating_add(1),
            request.target.width,
            request.target.height,
            request.list.command_count(),
            request.token
        ),
        Event::Damage(_) => "damage".to_owned(),
        Event::OpenUri { uri, .. } => format!("open uri {uri}"),
        Event::Submit { submission, .. } => format!(
            "submit {} field(s) to {}, {} byte(s)",
            submission.fields,
            submission.url,
            submission.body.len()
        ),
        Event::NeedsFile { purpose, name, .. } => {
            format!("needs file {name} for {}", viewer_host::asked_for(*purpose))
        }
        Event::SignaturePoliciesPublished { policies, .. } => format!(
            "signature policies published at {}",
            policies
                .iter()
                .map(|policy| policy.url.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Event::Transition { .. } => "a transition".to_owned(),
        Event::Dirty { dirty, .. } => format!("dirty {dirty}"),
        Event::Saved { bytes, .. } => format!("saved, {} bytes", bytes.len()),
        Event::Appended { update, .. } => format!(
            "saved, {} bytes appended to {}",
            update.section.len(),
            update.prefix.length
        ),
        Event::FreshCopyOffered { .. } => "update refused, fresh copy offered".to_owned(),
        Event::FreshCopy { bytes, .. } => format!("fresh copy, {} bytes", bytes.len()),
        Event::Extracted { name, bytes, .. } => {
            format!("extracted {name:?}, {} bytes", bytes.len())
        }
        Event::Reported { page, notes, .. } => {
            format!("reported about page {page:?}: {}", notes.join("; "))
        }
        Event::Refused {
            operation, notes, ..
        } => format!("refused {}: {}", operation.as_str(), notes.join("; ")),
        Event::Asking {
            operation, notes, ..
        } => format!("asking about {}: {}", operation.as_str(), notes.join("; ")),
        Event::Warned {
            operation, notes, ..
        } => format!("warned about {}: {}", operation.as_str(), notes.join("; ")),
        Event::PagesRearranged { .. } => "the pages changed".to_owned(),
        Event::ReachedElsewhere { into, .. } => format!("{into:?} opens in another viewer"),
        Event::AttachmentsChanged { .. } => "attachments changed".to_owned(),
        Event::LayersChanged { .. } => "layers changed".to_owned(),
        Event::HeldInPlace { .. } => "a change was not taken out by itself".to_owned(),
        Event::PassedNoEdit { .. } => "the undo or the redo crossed no edit".to_owned(),
        Event::AskingToRunScripts {
            script, first_line, ..
        } => format!("asking to run scripts: {script}: {first_line}"),
        Event::ScriptAsking { question, .. } => {
            format!(
                "script asking: {}",
                viewer_host::script_asks::text(question)
            )
        }
        Event::ScriptQuestionWithdrawn { .. } => "script question withdrawn".to_owned(),
        Event::Beep { sound, .. } => format!("beep {}", sound.name()),
        Event::Console { request, .. } => format!("console {:?}", request.command),
        Event::Media {
            content_type,
            media,
            ..
        } => format!(
            "media {} {}",
            content_type.as_deref().unwrap_or("-"),
            media.describe()
        ),
        Event::OperateMedia {
            annotation,
            operation,
            ..
        } => format!(
            "operate-media {} {} {}",
            operation.verb(),
            annotation.number,
            annotation.generation
        ),
        Event::Poster {
            annotation, movie, ..
        } => format!(
            "poster {} {} {} bytes",
            annotation.number,
            annotation.generation,
            movie.len()
        ),
        Event::Copied {
            logical,
            page_order,
            ..
        } => format!(
            "copied {} character(s), {}",
            logical.as_ref().unwrap_or(page_order).chars().count(),
            if logical.is_some() {
                "logical content order"
            } else {
                "page content order"
            }
        ),
        Event::Searched {
            found, remaining, ..
        } => match found {
            Some(found) => format!("searched: page {}, {:?}", found.page, found.range),
            None => format!("searched: nothing yet, {remaining} page(s) left"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{EVERY_TOPIC, Topic, parse_topics};

    /// `--trace` with no list means every topic, and "every" is the enum's own answer.
    ///
    /// [`EVERY_TOPIC`] is a hand-written bit pattern beside a list a change may extend, and a mask
    /// left behind when the list grows would make a bare `--trace` silently ask for fewer topics
    /// than there are. The gate is arithmetic rather than a number written twice.
    #[test]
    fn a_bare_trace_asks_for_every_topic_there_is() {
        let every = Topic::ALL
            .into_iter()
            .fold(0_u16, |bits, topic| bits | topic.bit());
        assert_eq!(every, EVERY_TOPIC, "the mask and the list are one thing");
        assert_eq!(parse_topics(""), Ok(EVERY_TOPIC), "a bare --trace");
        assert_eq!(parse_topics("all"), Ok(EVERY_TOPIC));
        for topic in Topic::ALL {
            assert_eq!(
                parse_topics(&format!("-{}", topic.name())),
                Ok(EVERY_TOPIC & !topic.bit()),
                "everything except {}",
                topic.name()
            );
        }
        assert_eq!(
            Topic::ALL.map(Topic::bit).len(),
            Topic::ALL.len(),
            "no two topics share a bit"
        );
    }
}
