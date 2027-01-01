//! What `viewer_host::kept_edits::KeptEdits` sends a viewer that replaces a dead one leaves it with
//! what the dead one had, each edit once: for every kind of edit, answered before the death or on
//! its way at it, the file a save writes is byte for byte the one an undisturbed window writes, and
//! so are the files after an undo and a redo (`doc/questions/A2670`, ADRs 9821 to 9825).
//!
//! The viewer here is the one a confined worker runs, in this process, and it dies by being
//! dropped: what a death leaves behind is nothing, whichever process it was in.

#![expect(
    clippy::panic,
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              skip it"
)]

use std::fmt::Write as _;
use std::sync::Arc;

use pdf_model::aform::Trigger;
use pdf_model::view::{
    CommentState, Entered, Markup, QualifiedName, ScriptEdit, ScriptEvent, ScriptResult,
    ScriptRunner, ScriptSite, ViewChange,
};
use pdf_model::viewer_preferences::PageLayout;
use pdf_syntax::ObjectId;
use viewer_core::{
    Answer, AttachHome, Command, Committing, DocumentId, Edit, Event, FocusMove, PageTarget,
    PageWork, PointerAction, Query, RestrictionLevel, RestrictionOverride, RestrictionPolicy,
    RestrictionScope, ScriptRunners, Scripting, Selection, ViewTurn, Viewer, WhichPages,
};
use viewer_host::kept_edits::{
    ANOTHER_OPENED, Goes, KeptEdits, RESTORED, Shown, not_done, together,
};
use viewer_host::report::{Due, owed};

const DOCUMENT: DocumentId = DocumentId(1);
/// The text annotation the file states.
const NOTE: ObjectId = ObjectId::new(8, 0);

/// `objects` as a file, the first of them the catalog.
fn a_file(objects: &[String]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(objects) {
        offsets.push(out.len());
        let _ = writeln!(out, "{number} 0 obj\n{object}\nendobj");
    }
    let xref = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Two pages: a text field, a file-select field, a line of text and a text annotation on the
/// first, and a line of text on the second; and one embedded file.
fn a_document() -> Vec<u8> {
    let line = "BT /F1 20 Tf 20 250 Td (Some words) Tj ET";
    let content = format!("<< /Length {} >>\nstream\n{line}\nendstream", line.len());
    let resources = "/Resources << /Font << /F1 5 0 R >> >> /Contents 9 0 R";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R 7 0 R] /DR << /Font << /F1 \
         5 0 R >> >> /DA (/F1 12 Tf 0 g) >> /Names << /EmbeddedFiles << /Names [(old.txt) \
         10 0 R] >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] {resources} \
             /Annots [6 0 R 7 0 R 8 0 R] >>"
        ),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] {resources} >>"),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ada) /F 4 /P 3 0 R \
         /DA (/F1 12 Tf 0 g) /Rect [10 10 210 40] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /Ff 1048576 /T (file) /F 4 /P 3 0 R \
         /DA (/F1 12 Tf 0 g) /Rect [10 50 210 80] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Text /Contents (first) /T (Ada) /F 4 /P 3 0 R \
         /Rect [100 150 120 170] >>"
            .to_owned(),
        content,
        "<< /Type /Filespec /F (old.txt) /UF (old.txt) /EF << /F 11 0 R >> >>".to_owned(),
        "<< /Type /EmbeddedFile /Length 5 >>\nstream\nhello\nendstream".to_owned(),
    ];
    a_file(&objects)
}

/// [`a_document`] encrypted under the empty password, granting nobody but its owner Table 22's bits
/// 6 and 9: to annotate it and to fill in its fields.
fn a_restricted_document() -> Vec<u8> {
    use pdf_syntax::serialize::{Assembly, Form, Options};
    let source = pdf_syntax::Document::open_with_limits(a_document(), pdf_syntax::Limits::DEFAULT)
        .expect("the fixture opens");
    let mut assembly = Assembly::new(vec![&source]);
    for number in 1..BOX.number {
        assembly
            .copy(0, ObjectId::new(number, 0))
            .expect("the assembly takes it");
    }
    assembly.set_root(ObjectId::new(1, 0));
    let mut out = Vec::new();
    pdf_syntax::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 1, minor: 7 },
        Options::new(Form::of(&source)),
        &pdf_syntax::Protection {
            user_password: "",
            owner_password: "the owner's",
            access: pdf_syntax::Access {
                annotate: false,
                fill_forms: false,
                modify: false,
                ..pdf_syntax::Access::ALL
            },
            encrypt_metadata: true,
        },
        &mut pdf_syntax::SystemEntropy,
        &mut out,
    )
    .expect("the fixture is encrypted");
    out
}

/// One page with a text field and, all over it, a link to [`a_document`], which is embedded in it;
/// presented first where the file is a `collection` (ISO 32000-2 §12.3.5.1).
fn a_container(collection: bool) -> Vec<u8> {
    a_container_of(
        &a_document(),
        if collection {
            "/Collection << /Type /Collection /D (inner.pdf) >>"
        } else {
            ""
        },
    )
}

/// [`a_container`] of the document `inner`, whose catalog states `more`.
fn a_container_of(inner: &[u8], more: &str) -> Vec<u8> {
    let inner = inner.iter().fold(String::new(), |mut hex, byte| {
        // Writing to a `String` cannot fail.
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    a_file(&[
        format!(
            "<< /Type /Catalog /Pages 2 0 R {more} /AcroForm << /Fields [5 0 R] /DR << /Font << \
             /F1 4 0 R >> >> /DA (/F1 12 Tf 0 g) >> /Names << /EmbeddedFiles << /Names [(inner.pdf) \
             7 0 R] >> >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [6 0 R 5 0 R] >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Outer) /F 4 /P 3 0 R \
         /DA (/F1 12 Tf 0 g) /Rect [10 10 40 30] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 50 300 300] /A << /Type /Action /S /GoToE \
         /D [0 /Fit] /T << /R /C /N (inner.pdf) >> >> >>"
            .to_owned(),
        "<< /Type /Filespec /F (inner.pdf) /UF (inner.pdf) /EF << /F 8 0 R >> >>".to_owned(),
        format!(
            "<< /Type /EmbeddedFile /Filter /ASCIIHexDecode /Length {} >>\nstream\n{inner}>\nendstream",
            inner.len().saturating_add(1)
        ),
    ])
}

/// A window over a viewer that can die, sending as both confined windows send.
struct Window {
    /// The document's bytes.
    file: Vec<u8>,
    /// What a viewer is told of the document's scripts.
    scripting: Scripting,
    viewer: Viewer,
    /// Whether the viewer has opened a document.
    open: bool,
    kept: KeptEdits,
    /// The reader's levels.
    levels: RestrictionPolicy,
    /// Whether the document's open sequence and its report are still owed.
    report_due: Due,
    /// What the window said.
    said: Vec<String>,
    /// How many requests for a file reached the window.
    files_asked: usize,
    /// How many times a link the document followed by itself reached the window.
    links_asked: usize,
    /// What the person says when asked whether the document's scripts run.
    says_to_scripts: bool,
    /// How many times they were asked.
    scripts_asked: usize,
    /// What the person did while the viewer was busy.
    waiting: Vec<Command>,
    /// Whether each command of an opening is an exchange of its own, as in `quorra-confined`.
    one_by_one: bool,
}

impl Window {
    fn open() -> Self {
        Self::open_with(a_document(), Scripting::default())
    }

    fn open_with(file: Vec<u8>, scripting: Scripting) -> Self {
        let mut window = Self::unshown(file, scripting, false);
        window.shows();
        window
    }

    /// A window on `file` with the reader's levels at `levels`.
    fn open_at(levels: RestrictionPolicy, file: Vec<u8>, scripting: Scripting) -> Self {
        let mut window = Self::open_with(file, scripting);
        window.set_levels(levels);
        window
    }

    /// The reader sets the window's levels.
    fn set_levels(&mut self, levels: RestrictionPolicy) {
        self.levels = levels;
        self.send(vec![Command::Restrict(RestrictionScope::Window(levels))]);
    }

    /// A window whose viewer has opened `file`, with no frame of it on the screen.
    fn unshown(file: Vec<u8>, scripting: Scripting, one_by_one: bool) -> Self {
        let mut window = Self {
            file,
            scripting,
            viewer: Viewer::new(300, 300, 1.0),
            open: false,
            kept: KeptEdits::default(),
            levels: RestrictionPolicy::uniform(RestrictionLevel::Off),
            report_due: Due::default(),
            said: Vec::new(),
            files_asked: 0,
            links_asked: 0,
            says_to_scripts: true,
            scripts_asked: 0,
            waiting: Vec::new(),
            one_by_one,
        };
        window.start(false);
        window
    }

    /// A frame of the document is on the screen.
    fn shows(&mut self) {
        if self.report_due.after_a_frame() {
            self.send(owed().into());
        }
    }

    /// A viewer that has the document, with what a window tells it ahead of one, and behind it
    /// where it opens `again`.
    fn start(&mut self, again: bool) {
        self.viewer = Viewer::new(300, 300, 1.0);
        self.open = false;
        let mut opening = vec![
            Command::Resize {
                width: 300,
                height: 300,
                scale: 1.0,
            },
            Command::Clock(pdf_syntax::Date::parse("D:20261223120000Z")),
            Command::Author(Some("Grace".to_owned())),
            Command::Restrict(RestrictionScope::Window(self.levels)),
            Command::Scripts(self.scripting.clone()),
            Command::Open {
                id: DOCUMENT,
                bytes: self.file.clone().into(),
                password: None,
                fragment: None,
            },
        ];
        if again {
            let waiting = &mut self.waiting;
            let handed = self.kept.handed_again(true, |goes| {
                waiting.extract_if(.., |held| goes.takes(held)).collect()
            });
            self.said.extend(handed.said);
            let presented = self.report_due.reopening(handed.same);
            opening.extend(self.kept.reopened(DOCUMENT, presented));
            opening.push(Command::View(viewer_core::Viewing {
                page: 0,
                zoom: viewer_core::Zoom::Scale(1.0),
                scroll: (0.0, 0.0),
                layout: None,
                turned: None,
            }));
        }
        let at_once = if self.one_by_one { 1 } else { opening.len() };
        while !opening.is_empty() {
            let rest = opening.split_off(at_once);
            self.kept.sending(&opening);
            let events = self.perform(opening);
            let events = self.take(events);
            self.answer_about_scripts(&events);
            opening = rest;
        }
    }

    fn perform(&mut self, commands: Vec<Command>) -> Vec<Event> {
        commands
            .into_iter()
            .flat_map(|command| self.viewer.handle(command).collect::<Vec<_>>())
            .collect()
    }

    /// The answer to an exchange, taken in as both windows take it.
    fn take(&mut self, events: Vec<Event>) -> Vec<Event> {
        let focus = match self.viewer.query(Query::Focus) {
            Answer::Focus { object, .. } => Some(object),
            _ => None,
        };
        self.said.extend(self.kept.answered(&events, focus));
        for event in &events {
            if matches!(event, Event::NeedsFile { .. }) && !self.kept.withholds(event) {
                self.files_asked = self.files_asked.saturating_add(1);
            }
            if matches!(event, Event::OpenUri { .. }) && !self.kept.withholds(event) {
                self.links_asked = self.links_asked.saturating_add(1);
            }
            match event {
                Event::Opened { .. } => {
                    let replaces = std::mem::replace(&mut self.open, true);
                    if self.kept.opened(Shown::of(replaces, false)) {
                        let waited: Vec<Command> = self
                            .waiting
                            .extract_if(.., |held| Goes::AllButAnswers.takes(held))
                            .collect();
                        self.said.extend(not_done(&waited, ANOTHER_OPENED));
                    }
                    self.report_due.opened();
                }
                Event::Dirty { dirty, .. } => {
                    let _ = self.kept.told(*dirty);
                }
                _ => {}
            }
        }
        if let Answer::View(view) = self.viewer.query(Query::View) {
            self.kept.looked(view);
        }
        events
    }

    fn send(&mut self, mut commands: Vec<Command>) -> Vec<Event> {
        let mut events = Vec::new();
        while !commands.is_empty() {
            let rest = commands.split_off(together(&commands));
            self.kept.sending(&commands);
            let answered = self.perform(commands);
            let answered = self.take(answered);
            self.answer_about_scripts(&answered);
            events.extend(answered);
            commands = rest;
        }
        events
    }

    /// The question about the document's scripts, where `events` hold it, answered as the confined
    /// GTK window answers it: by the person once, and for the same file from then on by the window.
    fn answer_about_scripts(&mut self, events: &[Event]) {
        let Some(number) = events.iter().find_map(|event| match event {
            Event::AskingToRunScripts { number, .. } => Some(*number),
            _ => None,
        }) else {
            return;
        };
        self.scripts_asked = self.scripts_asked.saturating_add(1);
        let answer = self
            .kept
            .scripts_answered_again(DOCUMENT)
            .unwrap_or_else(|| {
                self.kept.scripts_answered(self.says_to_scripts);
                Command::AnswerScripts {
                    document: DOCUMENT,
                    proceed: self.says_to_scripts,
                }
            });
        if let Some(answer) = self.kept.goes_first(answer.in_answer_to(number)) {
            self.send(vec![answer]);
        }
    }

    /// A press of the button at `at`, and its release.
    fn clicks(&mut self, at: (f32, f32)) {
        self.send(vec![
            pointer(at, PointerAction::Pressed),
            pointer(at, PointerAction::Released),
        ]);
    }

    /// The viewer dies, another opens the file, and it is sent what is owed.
    fn dies(&mut self) {
        let death = self.kept.worker_died();
        assert!(!death.lost, "{death:?}");
        self.starts_again();
        assert_eq!(self.said.last().map(String::as_str), Some(RESTORED));
    }

    /// The viewer dies with or without edits kept, another opens the file, and what the person did
    /// meanwhile is sent behind what is owed.
    fn restarts(&mut self) {
        let death = self.kept.worker_died();
        self.said.extend(death.said);
        self.starts_again();
        let waiting = std::mem::take(&mut self.waiting);
        self.send(waiting);
    }

    /// Another viewer opens the file and is sent the edits.
    fn starts_again(&mut self) {
        self.start(true);
        while let Some(commands) =
            self.kept
                .next_exchange(DOCUMENT, self.levels, RestrictionOverride::NONE)
        {
            let events = self.perform(commands);
            let events = self.take(events);
            self.answer_about_scripts(&events);
        }
        assert!(!self.kept.is_restoring());
        self.shows();
    }

    /// Whether the window said something that holds every one of `words`.
    fn has_said(&self, words: &[&str]) -> bool {
        self.said
            .iter()
            .any(|said| words.iter().all(|word| said.contains(word)))
    }

    /// `commands` go out, the viewer performs them, and it dies before it answers the last of the
    /// exchanges they make.
    fn sends_and_dies(&mut self, mut commands: Vec<Command>) {
        while together(&commands) < commands.len() {
            let rest = commands.split_off(together(&commands));
            self.send(commands);
            commands = rest;
        }
        self.kept.sending(&commands);
        let _unread = self.perform(commands);
        self.dies();
    }

    /// The bytes a save writes, on the disk as far as anybody was told.
    fn saved(&mut self) -> Vec<u8> {
        let events = self.send(vec![Command::Save]);
        let (save, bytes) = events
            .into_iter()
            .find_map(|event| match event {
                Event::Saved { save, bytes, .. } => Some((save, bytes)),
                _ => None,
            })
            .expect("a save answers with the file");
        self.kept.saved(save);
        self.send(vec![Command::Written {
            document: DOCUMENT,
            save,
        }]);
        bytes
    }

    /// The files saved now, after each of two undos, and after the redo of each. Two, because a
    /// cancelled field's undo gives back the same value: the step behind it is what shows one step
    /// too many.
    fn files(&mut self) -> Vec<Vec<u8>> {
        let mut files = vec![self.saved()];
        for step in [Command::Undo, Command::Undo, Command::Redo, Command::Redo] {
            self.send(vec![step]);
            files.push(self.saved());
        }
        files
    }
}

/// What the field `name` shows.
fn value(window: &Window, name: &str) -> Option<String> {
    let Answer::Fields(fields) = window.viewer.query(Query::Fields) else {
        panic!("the document has fields");
    };
    fields
        .into_iter()
        .find(|field| field.name.qualified == QualifiedName::root(name))
        .and_then(|field| field.value)
        .map(|value| value.text)
}

fn filled(text: &str) -> Command {
    Command::Edit(Edit::SetField {
        field: QualifiedName::root("name"),
        value: Entered::Text(text.to_owned()),
    })
}

fn pointer(at: (f32, f32), action: PointerAction) -> Command {
    Command::Pointer { at, action }
}

fn a_box() -> Command {
    Command::Edit(Edit::FreeText {
        from: (150.0, 100.0),
        to: (250.0, 140.0),
        colour: [0.0, 0.0, 0.0],
    })
}

fn marked(kind: Markup) -> Command {
    Command::Edit(Edit::Markup {
        kind,
        colour: [1.0, 1.0, 0.0],
    })
}

fn pages(work: PageWork) -> Command {
    let which = WhichPages::InFront;
    Command::Edit(Edit::Pages { which, work })
}

fn attached(home: AttachHome) -> Command {
    Command::Edit(Edit::Attach {
        bytes: b"attached".to_vec().into(),
        name: "new.txt".to_owned(),
        description: None,
        mime: None,
        home,
    })
}

/// The box [`a_box`] makes as the first annotation of a session: the number after the file's last.
const BOX: ObjectId = ObjectId::new(12, 0);

/// A kind of edit: its name, what comes before it, and the edit, which is the last command.
type Kind = (&'static str, fn() -> Vec<Command>);

/// Every kind of command the list keeps.
const KINDS: &[Kind] = &[
    ("typing", || vec![filled("G"), filled("Grace")]),
    ("typing after a commit", || {
        vec![
            filled("Grace"),
            Command::CommitField {
                field: QualifiedName::root("name"),
                by: Committing::Enter,
            },
            filled("Grace H"),
        ]
    }),
    ("a commit", || {
        vec![
            filled("Grace"),
            Command::CommitField {
                field: QualifiedName::root("name"),
                by: Committing::Enter,
            },
        ]
    }),
    ("a cancel", || {
        vec![
            filled("Grace"),
            Command::CommitField {
                field: QualifiedName::root("name"),
                by: Committing::Enter,
            },
            filled("Hedy"),
            Command::CancelField {
                field: QualifiedName::root("name"),
            },
        ]
    }),
    ("typing where the keyboard left and came back", || {
        vec![
            Command::Focused(FocusMove::Next),
            filled("Gra"),
            pointer((280.0, 200.0), PointerAction::Pressed),
            pointer((280.0, 200.0), PointerAction::Released),
            filled("Grace"),
        ]
    }),
    ("a chosen file", || {
        vec![Command::Edit(Edit::ChooseFile {
            field: QualifiedName::root("file"),
            pathname: "chosen.txt".to_owned(),
            bytes: b"chosen".to_vec().into(),
            mime: None,
        })]
    }),
    ("an undo", || vec![a_box(), filled("Grace"), Command::Undo]),
    ("a redo", || {
        vec![a_box(), filled("Grace"), Command::Undo, Command::Redo]
    }),
    ("a highlight of everything", || {
        vec![Command::Select(Selection::All), marked(Markup::Highlight)]
    }),
    ("an underline of a drag on page two", || {
        vec![
            Command::GoTo(PageTarget::Next),
            pointer((25.0, 45.0), PointerAction::Pressed),
            pointer((70.0, 45.0), PointerAction::Dragged),
            pointer((70.0, 45.0), PointerAction::Released),
            marked(Markup::Underline),
        ]
    }),
    ("a text box", || vec![a_box()]),
    ("a text box on page two, seen from page one", || {
        vec![
            Command::GoTo(PageTarget::Next),
            a_box(),
            Command::GoTo(PageTarget::Previous),
            filled("Grace"),
        ]
    }),
    ("a text box's text", || {
        vec![
            a_box(),
            Command::Edit(Edit::SetFreeText {
                annotation: BOX,
                text: "boxed".to_owned(),
            }),
        ]
    }),
    ("a note's text", || {
        vec![Command::Edit(Edit::SetNoteText {
            annotation: NOTE,
            text: "second".to_owned(),
        })]
    }),
    ("a note", || {
        vec![Command::Edit(Edit::Note {
            at: (200.0, 60.0),
            text: "here".to_owned(),
        })]
    }),
    ("a reply", || {
        vec![Command::Edit(Edit::Reply {
            to: NOTE,
            text: "ok".to_owned(),
        })]
    }),
    ("a review state", || {
        vec![Command::Edit(Edit::State {
            to: NOTE,
            state: CommentState::Completed,
        })]
    }),
    ("a removal", || {
        vec![Command::Edit(Edit::Delete { annotation: NOTE })]
    }),
    ("a move", || {
        vec![Command::Edit(Edit::Move {
            annotation: NOTE,
            from: (110.0, 140.0),
            to: (150.0, 160.0),
        })]
    }),
    ("a new size", || {
        vec![
            a_box(),
            Command::Edit(Edit::Resize {
                annotation: BOX,
                from: (250.0, 140.0),
                to: (270.0, 160.0),
            }),
        ]
    }),
    ("a file attached to the document", || {
        vec![attached(AttachHome::Document)]
    }),
    ("a file attached to a page", || {
        vec![attached(AttachHome::Page { at: (200.0, 200.0) })]
    }),
    ("a file taken out", || {
        vec![Command::Edit(Edit::Detach {
            name: "old.txt".to_owned(),
        })]
    }),
    ("the page in front deleted, which was page two", || {
        vec![
            Command::GoTo(PageTarget::Next),
            pages(PageWork::Delete),
            filled("Grace"),
        ]
    }),
    ("a page turned, moved and copied", || {
        vec![
            pages(PageWork::Turn(ViewTurn::Quarter)),
            pages(PageWork::Down),
            Command::GoTo(PageTarget::First),
            pages(PageWork::Duplicate),
        ]
    }),
];

/// **An edit on its way as the worker died is in the document once**, and one answered before the
/// death as well: the worker may have carried the first out or not, and neither is anywhere once
/// it is gone.
#[test]
fn every_kind_of_edit_is_there_once_after_a_death() {
    for (name, commands) in KINDS {
        let mut undisturbed = Window::open();
        let untouched = undisturbed.saved();
        undisturbed.send(commands());
        let files = undisturbed.files();
        assert!(files[0] != untouched, "{name}: the kind changes the file");
        assert!(files[0] != files[2], "{name}: undoing changes it back");

        let mut answered = Window::open();
        let _ = answered.saved();
        answered.send(commands());
        answered.dies();
        assert!(answered.files() == files, "{name}, answered");

        let mut on_its_way = Window::open();
        let _ = on_its_way.saved();
        on_its_way.sends_and_dies(commands());
        assert!(on_its_way.files() == files, "{name}, on its way");
    }
}

/// **Edit, save, edit, death, save** (ADR 9822): the first file holds the first edit, and the
/// second holds what the window shows, the saved half included. The mark is off after each save and
/// on between them.
#[test]
fn a_save_after_a_death_holds_what_was_saved_before_it() {
    let drive = |dies: bool| {
        let mut window = Window::open();
        window.send(vec![filled("Grace")]);
        assert!(window.kept.mark());
        let first = window.saved();
        assert!(!window.kept.mark());
        window.send(vec![a_box()]);
        assert!(window.kept.mark());
        if dies {
            window.dies();
            assert!(window.kept.mark(), "the box is in no file");
        }
        assert_eq!(value(&window, "name").as_deref(), Some("Grace"));
        let second = window.saved();
        assert!(!window.kept.mark());
        [first, second]
    };
    let (undisturbed, restarted) = (drive(false), drive(true));
    assert!(undisturbed[0] == restarted[0]);
    assert!(undisturbed[1] == restarted[1]);
    assert!(undisturbed[0] != undisturbed[1]);
}

/// **What the reader's levels let through once is neither asked about nor refused again**, and they
/// stand after the restart as before it: here nothing may be filled in or annotated any more.
#[test]
fn edits_made_under_other_levels_come_back_and_the_levels_with_them() {
    let mut window = Window::open_with(a_restricted_document(), Scripting::default());
    window.send(vec![filled("Grace")]);
    window.levels = RestrictionPolicy::uniform(RestrictionLevel::On);
    window.send(vec![Command::Restrict(RestrictionScope::Window(
        window.levels,
    ))]);
    window.dies();
    assert_eq!(value(&window, "name").as_deref(), Some("Grace"));
    let refused = window.send(vec![a_box()]);
    assert!(
        refused
            .iter()
            .any(|event| matches!(event, Event::Refused { .. })),
        "the box is refused"
    );
}

/// A form whose field `total` a script calculates from the field `name` (Table 199's `/C`, Table
/// 224's `/CO`).
fn a_calculated_form() -> Vec<u8> {
    a_file(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] /CO [5 0 R] /DR << \
         /Font << /F1 6 0 R >> >> /DA (/F1 12 Tf 0 g) >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R 5 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /F 4 /P 3 0 R /Rect [10 10 210 40] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (total) /F 4 /P 3 0 R /Rect [10 50 210 80] \
         /AA << /C << /S /JavaScript /JS (event.value = doubled\\(\\)) >> >> >>"
            .to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ])
}

/// A runner whose calculation is the field `name` written twice.
#[derive(Debug, Default)]
struct Doubling(std::sync::Mutex<String>);

impl ScriptRunner for Doubling {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        let mut name = self.0.lock().expect("one test thread");
        if let Some(field) = event.fields.iter().find(|field| field.name == "name") {
            name.clone_from(&field.value);
        }
        ScriptResult {
            rc: true,
            value: (event.site == ScriptSite::Field(Trigger::Calculate))
                .then(|| format!("{name}{name}")),
            change: None,
            edits: Vec::new(),
            report: Vec::new(),
        }
    }
}

/// The host's maker of [`Doubling`] runners.
#[derive(Debug)]
struct Doublers;

impl ScriptRunners for Doublers {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Doubling::default())
    }
}

/// **What a field's script calculated from an edit is there again with it, and is one step with
/// it still** (ADR 9825): the commit runs the script in the new viewer as it did in the old, and
/// the script's value is not sent, so it is not there twice.
#[test]
fn a_fields_script_calculates_again_with_the_commit() {
    let drive = |ends: fn(&mut Window, Vec<Command>)| {
        let mut window = Window::open_with(a_calculated_form(), Scripting::Run(Arc::new(Doublers)));
        ends(
            &mut window,
            vec![
                filled("Ada"),
                Command::CommitField {
                    field: QualifiedName::root("name"),
                    by: Committing::Enter,
                },
            ],
        );
        let calculated = value(&window, "total");
        (calculated, window.files())
    };
    let undisturbed = drive(|window, commands| {
        window.send(commands);
    });
    assert_eq!(undisturbed.0.as_deref(), Some("AdaAda"), "control");
    let answered = drive(|window, commands| {
        window.send(commands);
        window.dies();
    });
    assert!(answered == undisturbed, "{:?}", answered.0);
    let on_its_way = drive(Window::sends_and_dies);
    assert!(on_its_way == undisturbed, "{:?}", on_its_way.0);
}

/// A page with the text field `name`; a button that resets the form (§12.7.6.3); the text field
/// `code`, whose value a script validates (Table 199's `/V`); a line of text whose first word lies
/// under an annotation that imports form data as it is pressed (Table 197's `/D`, §12.7.6.4); and a
/// button whose script shows two pages side by side.
fn a_form_of_actions() -> Vec<u8> {
    let line = "BT /F1 20 Tf 20 250 Td (Some words) Tj ET";
    let page = |rest: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << /Font << /F1 \
             8 0 R >> >> /Contents 9 0 R {rest} >>"
        )
    };
    a_file(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R 10 0 R] /DR << \
         /Font << /F1 8 0 R >> >> /DA (/F1 12 Tf 0 g) >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 11 0 R 12 0 R] /Count 3 >>".to_owned(),
        page("/Annots [4 0 R 5 0 R 6 0 R 7 0 R 10 0 R]"),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /F 4 /P 3 0 R /Rect [10 10 210 40] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (reset) /F 4 /P 3 0 R \
         /Rect [10 100 60 130] /A << /S /ResetForm >> >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (code) /F 4 /P 3 0 R /Rect [10 50 210 80] \
         /AA << /V << /S /JavaScript /JS (validate\\(\\)) >> >> >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Square /F 4 /P 3 0 R /Rect [20 245 45 270] \
         /AA << /D << /S /ImportData /F (answers.fdf) >> >> >>"
            .to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{line}\nendstream", line.len()),
        "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (spread) /F 4 /P 3 0 R \
         /Rect [100 100 150 130] /A << /S /JavaScript /JS (spread\\(\\)) >> >>"
            .to_owned(),
        page(""),
        page(""),
    ])
}

/// The middle of [`a_form_of_actions`]'s button that resets.
const RESET: (f32, f32) = (35.0, 185.0);

/// The middle of its button that changes the page layout.
const SPREAD: (f32, f32) = (125.0, 185.0);

/// A runner whose validation refuses the value `bad`, and whose button shows two pages.
#[derive(Debug)]
struct Refusing;

impl ScriptRunner for Refusing {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        ScriptResult {
            rc: event.site != ScriptSite::Field(Trigger::Validate) || event.value != "bad",
            value: None,
            change: None,
            edits: if event.script.contains("spread") {
                vec![ScriptEdit::View {
                    change: ViewChange::Layout(PageLayout::TwoPageLeft),
                }]
            } else {
                Vec::new()
            },
            report: Vec::new(),
        }
    }
}

/// The host's maker of [`Refusing`] runners.
#[derive(Debug)]
struct Refusers;

impl ScriptRunners for Refusers {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Refusing)
    }
}

/// `text` typed into the field `field` and committed.
fn entered(field: &str, text: &str) -> Vec<Command> {
    vec![
        Command::Edit(Edit::SetField {
            field: QualifiedName::root(field),
            value: Entered::Text(text.to_owned()),
        }),
        Command::CommitField {
            field: QualifiedName::root(field),
            by: Committing::Enter,
        },
    ]
}

/// **A change that is no command of the window's marks the work unsaved after a restart as before
/// it** (review 3263's C08, ADR 9937): here a form reset by its own button, over work that was
/// saved before the worker died.
#[test]
fn a_reset_after_a_restart_over_saved_work_is_unsaved() {
    let drive = |dies: bool| {
        let mut window = Window::open_with(a_form_of_actions(), Scripting::default());
        window.send(entered("name", "Grace"));
        let _ = window.saved();
        if dies {
            window.dies();
        }
        assert!(!window.kept.mark(), "saved, dies {dies}");
        window.clicks(RESET);
        assert_ne!(value(&window, "name").as_deref(), Some("Grace"), "control");
        assert!(window.kept.mark(), "reset, dies {dies}");
    };
    drive(false);
    drive(true);
}

/// **An undo of what a button did is not an undo of what the person typed** (ADR 10167): the reset is
/// no step of the viewer that takes the first one's place, so its undo is not made again there. The
/// same of a redo that had nothing to give back, the reset having ended it.
#[test]
fn an_undo_of_a_reset_takes_back_no_edit_after_a_restart() {
    let mut window = Window::open_with(a_form_of_actions(), Scripting::default());
    window.send(entered("name", "Grace"));
    window.clicks(RESET);
    window.send(vec![Command::Undo]);
    assert_eq!(value(&window, "name").as_deref(), Some("Grace"), "control");
    window.dies();
    assert_eq!(value(&window, "name").as_deref(), Some("Grace"));

    let mut window = Window::open_with(a_form_of_actions(), Scripting::default());
    let stated = value(&window, "name");
    window.send(entered("name", "Grace"));
    window.send(vec![Command::Undo]);
    window.clicks(RESET);
    window.send(vec![Command::Redo]);
    assert_eq!(value(&window, "name"), stated, "control");
    window.dies();
    assert_eq!(value(&window, "name"), stated);
}

/// **An undo and its redo after a restart come back to what the saved file holds**, so the mark is
/// off there and on between them (ADR 9937).
#[test]
fn an_undo_and_its_redo_after_a_restart_are_saved_work() {
    let mut window = Window::open_with(a_form_of_actions(), Scripting::default());
    window.send(entered("name", "Grace"));
    let _ = window.saved();
    window.dies();
    window.send(vec![Command::Undo]);
    assert!(window.kept.mark(), "undone");
    window.send(vec![Command::Redo]);
    assert!(!window.kept.mark(), "done again");
}

/// **The person's yes to the document's scripts judges the edits made again** (review 3263's C09,
/// ADR 9939): a value a validation refused the first time is refused again.
#[test]
fn a_yes_to_scripts_is_there_before_the_edits_it_judges() {
    let drive = |dies: bool| {
        let mut window = Window::open_with(a_form_of_actions(), Scripting::Ask(Arc::new(Refusers)));
        window.send(entered("code", "good"));
        window.send(entered("code", "fine"));
        window.send(entered("code", "bad"));
        if dies {
            window.dies();
        }
        (value(&window, "code"), window.saved())
    };
    let undisturbed = drive(false);
    assert_ne!(undisturbed.0.as_deref(), Some("bad"), "control");
    let restarted = drive(true);
    assert!(restarted == undisturbed, "{:?}", restarted.0);
}

/// **What the press at the start of a drag asks for is not asked for again** (review 3263's C11,
/// ADR 9940): the markup is there, and no request for the file reaches the window.
#[test]
fn a_drag_made_again_asks_for_no_file() {
    let mut window = Window::open_with(a_form_of_actions(), Scripting::default());
    window.send(vec![
        pointer((25.0, 45.0), PointerAction::Pressed),
        pointer((70.0, 45.0), PointerAction::Dragged),
        pointer((70.0, 45.0), PointerAction::Released),
        marked(Markup::Highlight),
    ]);
    assert_eq!(window.files_asked, 1, "control: the press asks once");
    window.dies();
    assert_eq!(window.files_asked, 1, "and not again");
}

/// **What was done to the document a collection presents first is made again in it** (ADR 9938): a new
/// worker presents it as the last did, beside the container and in the same exchange.
#[test]
fn an_edit_of_a_collections_first_document_is_made_there_again() {
    let mut window = Window::open_with(a_container(true), Scripting::default());
    assert_eq!(value(&window, "name").as_deref(), Some("Ada"), "control");
    window.send(vec![filled("Grace")]);
    window.dies();
    assert_eq!(value(&window, "name").as_deref(), Some("Grace"));
    assert!(window.kept.mark(), "it is in no file");
}

/// **What was done to a document a link opened inside the file is made in no other** (ADR 9938): a new
/// worker has the file open and not that document, whose field has the same name here.
#[test]
fn an_edit_of_an_embedded_document_is_not_made_in_its_container() {
    let mut window = Window::open_with(a_container(false), Scripting::default());
    assert_eq!(value(&window, "name").as_deref(), Some("Outer"), "control");
    window.clicks((150.0, 100.0));
    assert_eq!(value(&window, "name").as_deref(), Some("Ada"), "control");
    window.send(vec![filled("Grace")]);
    let _death = window.kept.worker_died();
    window.start(true);
    assert!(!window.kept.is_restoring(), "nothing is sent");
    assert_eq!(value(&window, "name").as_deref(), Some("Outer"));
    let said = window.said.last().expect("the window says what was lost");
    assert!(
        said.contains("made in a document embedded in this file") && said.contains("name"),
        "{said}"
    );
}

/// **A point is measured in the page layout it was made in, a script's included** (ADR 9941): a
/// text box drawn while a button's script showed two pages side by side is where it was drawn.
#[test]
fn an_edit_made_in_a_scripts_layout_is_made_there_again() {
    let drive = |spreads: bool, dies: bool| {
        let mut window = Window::open_with(a_form_of_actions(), Scripting::Run(Arc::new(Refusers)));
        if spreads {
            window.clicks(SPREAD);
        }
        // Over to the second page, where it stands beside the first.
        window.send(vec![Command::Scroll { dx: 150.0, dy: 0.0 }]);
        window.send(vec![a_box()]);
        if dies {
            window.dies();
        }
        window.saved()
    };
    let undisturbed = drive(true, false);
    assert!(
        undisturbed != drive(false, false),
        "control: the layout moves the box"
    );
    assert!(drive(true, true) == undisturbed);
}

/// A document with the text field `name` whose open action runs `script`.
fn a_scripted_document(script: &str) -> Vec<u8> {
    a_file(&[
        format!(
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> /OpenAction << /S \
             /JavaScript /JS ({script}) >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ada) /F 4 /P 3 0 R \
         /Rect [10 10 210 40] >>"
            .to_owned(),
    ])
}

/// A maker of runners that write down each script they run.
#[derive(Debug, Default)]
struct Recorders(Arc<std::sync::Mutex<Vec<String>>>);

impl ScriptRunners for Recorders {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Recording(Arc::clone(&self.0)))
    }
}

#[derive(Debug)]
struct Recording(Arc<std::sync::Mutex<Vec<String>>>);

impl ScriptRunner for Recording {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        self.0
            .lock()
            .expect("no runner has panicked")
            .push(event.script.to_owned());
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits: Vec::new(),
            report: Vec::new(),
        }
    }
}

/// The middle of [`a_container`]'s link to the document in it.
const INNER: (f32, f32) = (150.0, 100.0);

/// **An edit that waits as the viewer ends is not made in the file around the document it was made
/// in**, with no edit made there before it (review 3276's C01, ADR 9993).
#[test]
fn a_waiting_edit_of_an_embedded_document_is_not_made_in_its_container() {
    let mut window = Window::open_with(a_container(false), Scripting::default());
    window.clicks(INNER);
    assert_eq!(value(&window, "name").as_deref(), Some("Ada"), "control");
    window.waiting.push(filled("Grace"));
    window.restarts();
    assert_eq!(value(&window, "name").as_deref(), Some("Outer"));
    assert!(
        window.has_said(&["made in a document embedded in this file", "name"]),
        "{:?}",
        window.said
    );
}

/// **The answer about an embedded document's scripts is not given for the file around it** (review
/// 3276's C02, ADR 9939): the person said no to the file's and yes to the other's, and is asked
/// about the file's again.
#[test]
fn an_answer_about_an_embedded_documents_scripts_is_not_its_containers() {
    let ran = Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut window = Window::unshown(
        a_container_of(
            &a_scripted_document("inner\\(\\)"),
            "/OpenAction << /S /JavaScript /JS (outer\\(\\)) >>",
        ),
        Scripting::Ask(Arc::new(Recorders(Arc::clone(&ran)))),
        false,
    );
    window.says_to_scripts = false;
    window.shows();
    window.clicks(INNER);
    assert_eq!(value(&window, "name").as_deref(), Some("Ada"), "control");
    window.says_to_scripts = true;
    window.shows();
    let has_run = |script: &str| {
        ran.lock()
            .expect("no runner has panicked")
            .iter()
            .any(|ran| ran.contains(script))
    };
    assert!(has_run("inner"), "control: a yes runs them");
    assert_eq!(window.scripts_asked, 2, "control: once for each");
    window.says_to_scripts = false;
    window.restarts();
    assert!(!has_run("outer"), "the person said no to these");
    assert_eq!(window.scripts_asked, 3, "and is asked about them again");
}

/// **What the press at the start of a drag asks for is not asked for again where the markup over it
/// was never answered** (review 3276's C06, ADR 9940), and the markup is there.
#[test]
fn a_drag_made_again_for_an_unanswered_markup_asks_for_no_file() {
    let drive = |dies: bool| {
        let mut window = Window::open_with(a_form_of_actions(), Scripting::default());
        let commands = vec![
            pointer((25.0, 45.0), PointerAction::Pressed),
            pointer((70.0, 45.0), PointerAction::Dragged),
            pointer((70.0, 45.0), PointerAction::Released),
            marked(Markup::Highlight),
        ];
        if dies {
            window.sends_and_dies(commands);
        } else {
            window.send(commands);
        }
        assert_eq!(window.files_asked, 1, "the press asks once, dies {dies}");
        window.saved()
    };
    assert!(drive(true) == drive(false), "the markup is where it was");
}

/// A page with the text field `name`, the text field `code` whose value a script validates (Table
/// 199's `/V`), and a line of text whose first word lies under a read-only annotation (Table 167's
/// bit 7) that resets the form as it is pressed (Table 197's `/D`, §12.7.6.3); and a layer that is
/// on and locked (Table 99's `/Locked`).
fn a_guarded_document() -> Vec<u8> {
    let line = "BT /F1 20 Tf 20 250 Td (Some words) Tj ET";
    a_file(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] /DR << /Font << /F1 \
         7 0 R >> >> /DA (/F1 12 Tf 0 g) >> /OCProperties << /OCGs [9 0 R] /D << /Order [9 0 R] \
         /Locked [9 0 R] >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << /Font << /F1 7 0 R >> \
         >> /Contents 8 0 R /Annots [4 0 R 5 0 R 6 0 R] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /F 4 /P 3 0 R /Rect [10 10 210 40] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (code) /F 4 /P 3 0 R /Rect [10 50 210 80] \
         /AA << /V << /S /JavaScript /JS (hide\\(\\)) >> >> >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Square /F 68 /P 3 0 R /Rect [20 245 45 270] \
         /AA << /D << /S /ResetForm >> >> >>"
            .to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{line}\nendstream", line.len()),
        "<< /Type /OCG /Name (Watermark) >>".to_owned(),
    ])
}

/// The locked layer of [`a_guarded_document`].
const LOCKED: ObjectId = ObjectId::new(9, 0);

/// A drag over the text of [`a_guarded_document`], which begins on its read-only annotation.
fn a_guarded_drag() -> Vec<Command> {
    vec![
        pointer((25.0, 45.0), PointerAction::Pressed),
        pointer((70.0, 45.0), PointerAction::Dragged),
        pointer((70.0, 45.0), PointerAction::Released),
    ]
}

/// **What the reader's level withheld at a press is withheld as its drag is made again** (ADR
/// 10009): a read-only annotation answers no pointer at `on`, so the form it would reset keeps its
/// values, whether the markup was answered or on its way, and whether the levels stood since or were
/// changed between the drag and the markup.
#[test]
fn a_drag_made_again_does_nothing_its_level_withheld() {
    let on = RestrictionPolicy::default();
    let off = RestrictionPolicy::uniform(RestrictionLevel::Off);
    let drive = |dragged_at, marked_at, ends: fn(&mut Window, Vec<Command>)| {
        let mut window = Window::open_at(dragged_at, a_guarded_document(), Scripting::default());
        window.send(entered("name", "Grace"));
        window.send(a_guarded_drag());
        if marked_at != dragged_at {
            window.set_levels(marked_at);
        }
        ends(&mut window, vec![marked(Markup::Highlight)]);
        (value(&window, "name"), window.saved())
    };
    let undisturbed: fn(&mut Window, Vec<Command>) = |window, commands| {
        window.send(commands);
    };
    let answered: fn(&mut Window, Vec<Command>) = |window, commands| {
        window.send(commands);
        window.dies();
    };
    let reset = drive(off, off, undisturbed);
    assert_ne!(
        reset.0.as_deref(),
        Some("Grace"),
        "control: at off it resets"
    );
    for (dragged_at, marked_at) in [(on, on), (on, off), (off, on), (off, off)] {
        let as_it_was = drive(dragged_at, marked_at, undisturbed);
        assert_eq!(
            as_it_was.0.as_deref() == Some("Grace"),
            dragged_at == on,
            "control"
        );
        for ends in [answered, Window::sends_and_dies] {
            let restarted = drive(dragged_at, marked_at, ends);
            assert!(
                restarted == as_it_was,
                "dragged at {dragged_at:?}, marked at {marked_at:?}: {:?}",
                restarted.0
            );
        }
    }
}

/// **A press the viewer held behind its question chose nothing, so no markup over it is made
/// again** (ADRs 4177, 10009), whichever way the question was answered.
#[test]
fn a_markup_over_a_press_that_was_held_is_not_made_by_a_restart() {
    let asks = RestrictionPolicy::uniform(RestrictionLevel::Ask);
    for proceed in [None, Some(false), Some(true)] {
        let drive = |dies: bool| {
            let mut window = Window::open_at(asks, a_guarded_document(), Scripting::default());
            window.send(entered("name", "Grace"));
            let untouched = window.saved();
            let events = window.send(a_guarded_drag());
            let number = events.iter().find_map(|event| match event {
                Event::Asking { number, .. } => Some(*number),
                _ => None,
            });
            let number = number.expect("control: the press is asked about");
            window.send(vec![marked(Markup::Highlight)]);
            if let Some(proceed) = proceed {
                window.send(vec![
                    Command::Answer {
                        document: DOCUMENT,
                        proceed,
                    }
                    .in_answer_to(number),
                ]);
            }
            if dies {
                window.dies();
            }
            (untouched, value(&window, "name"), window.saved())
        };
        let (untouched, name, saved) = drive(false);
        assert_eq!(name.as_deref() == Some("Grace"), proceed != Some(true));
        assert!(
            proceed == Some(true) || untouched == saved,
            "control: nothing was marked"
        );
        let restarted = drive(true);
        // What the press released is no command of the window's, and is not made again (ADR 9825).
        assert_eq!(restarted.1.as_deref(), Some("Grace"), "{proceed:?}");
        assert!(
            restarted.2 == untouched,
            "{proceed:?}: something was marked"
        );
    }
}

/// A runner whose validation hides the layer [`LOCKED`].
#[derive(Debug)]
struct Hiding;

impl ScriptRunner for Hiding {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        let edits = if event.site == ScriptSite::Field(Trigger::Validate) {
            vec![ScriptEdit::Layer {
                number: LOCKED.number,
                generation: LOCKED.generation,
                on: false,
            }]
        } else {
            Vec::new()
        };
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits,
            report: Vec::new(),
        }
    }
}

/// The host's maker of [`Hiding`] runners.
#[derive(Debug)]
struct Hiders;

impl ScriptRunners for Hiders {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Hiding)
    }
}

/// **A script that may not switch a locked layer may not as its edit is made again** (Table 99's
/// `/Locked`, ADRs 8103, 10009), and one that might does.
#[test]
fn a_commit_made_again_switches_no_layer_its_level_kept() {
    let shown = |window: &Window| {
        let Answer::Layers(layers) = window.viewer.query(Query::Layers) else {
            panic!("the document has a layer");
        };
        layers.iter().any(|layer| {
            matches!(layer, viewer_core::Layer::Group { group, on: true, .. } if *group == LOCKED)
        })
    };
    for (level, stays) in [
        (RestrictionLevel::On, true),
        (RestrictionLevel::Ask, true),
        (RestrictionLevel::Off, false),
    ] {
        let levels = RestrictionPolicy::default()
            .with(pdf_model::restriction::Operation::SwitchLockedLayer, level);
        let mut window = Window::open_at(
            levels,
            a_guarded_document(),
            Scripting::Run(Arc::new(Hiders)),
        );
        window.send(entered("code", "one"));
        assert_eq!(shown(&window), stays, "control, {level:?}");
        window.dies();
        assert_eq!(shown(&window), stays, "made again, {level:?}");
    }
}

/// **A report the viewer ended over is said to be missing** (review 3276's C03, ADR 9994), and is
/// not asked for a second time: a signature that ends one viewer would end the next.
#[test]
fn a_report_the_viewer_ended_over_is_said_to_be_missing() {
    let mut window = Window::unshown(a_document(), Scripting::default(), false);
    assert!(window.report_due.after_a_frame(), "control: it is owed");
    window.kept.sending(&owed());
    let _unread = window.perform(owed().into());
    window.restarts();
    assert!(window.has_said(&["signatures"]), "{:?}", window.said);
    assert!(!window.report_due.is_owed());
}

/// **What a document asks for by itself as it opens is not asked for again as it is opened again**
/// (review 3276's C05, ADR 9995), whichever way the window parts the opening into exchanges.
#[test]
fn a_document_opened_again_follows_no_link_again() {
    for one_by_one in [false, true] {
        let mut file = String::from_utf8(a_scripted_document("x")).expect("ASCII");
        file = file.replace(
            "/S /JavaScript /JS (x)",
            "/S /URI /URI (https://example.com/)",
        );
        let mut window = Window::unshown(file.into_bytes(), Scripting::default(), one_by_one);
        window.shows();
        assert_eq!(window.links_asked, 1, "control: the open asks once");
        window.restarts();
        assert_eq!(window.links_asked, 1, "one by one {one_by_one}");
    }
}

/// **A change made while a link's document was on its way is not made in that document** (ADR 9993):
/// it was made to the one the person saw, whose field has the same name here, and the window says
/// that it was not made. A save waiting behind it writes nothing either.
#[test]
fn a_waiting_edit_is_not_made_in_the_document_that_opened_meanwhile() {
    let mut window = Window::open_with(a_container(false), Scripting::default());
    window.waiting = vec![filled("Grace"), Command::Save];
    window.clicks(INNER);
    let waiting = std::mem::take(&mut window.waiting);
    window.send(waiting);
    assert_eq!(value(&window, "name").as_deref(), Some("Ada"));
    assert!(window.has_said(&["name", "a save"]), "{:?}", window.said);
}
