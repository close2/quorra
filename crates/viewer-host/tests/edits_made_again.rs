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
    CommentState, Entered, Markup, QualifiedName, ScriptEvent, ScriptResult, ScriptRunner,
    ScriptSite,
};
use pdf_syntax::ObjectId;
use viewer_core::{
    Answer, AttachHome, Command, Committing, DocumentId, Edit, Event, FocusMove, PageTarget,
    PointerAction, Query, RestrictionLevel, RestrictionOverride, RestrictionPolicy,
    RestrictionScope, ScriptRunners, Scripting, Selection, Viewer,
};
use viewer_host::kept_edits::{KeptEdits, RESTORED, together};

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

/// A window over a viewer that can die, sending as both confined windows send.
struct Window {
    /// The document's bytes.
    file: Vec<u8>,
    /// What a viewer is told of the document's scripts.
    scripting: Scripting,
    viewer: Viewer,
    kept: KeptEdits,
    /// The reader's levels.
    levels: RestrictionPolicy,
    /// What the window said.
    said: Vec<String>,
}

impl Window {
    fn open() -> Self {
        Self::open_with(a_document(), Scripting::default())
    }

    fn open_with(file: Vec<u8>, scripting: Scripting) -> Self {
        let mut window = Self {
            file,
            scripting,
            viewer: Viewer::new(300, 300, 1.0),
            kept: KeptEdits::default(),
            levels: RestrictionPolicy::uniform(RestrictionLevel::Off),
            said: Vec::new(),
        };
        window.start();
        window
    }

    /// A viewer that has the document, with what a window tells it ahead of one.
    fn start(&mut self) {
        self.viewer = Viewer::new(300, 300, 1.0);
        let opening = [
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
        self.kept.sending(&opening);
        let events = self.perform(opening.into());
        self.take(events);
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
            match event {
                Event::Opened { .. } => self.kept.opened(false),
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
            events.extend(self.take(answered));
            commands = rest;
        }
        events
    }

    /// The viewer dies, another opens the file, and it is sent what is owed.
    fn dies(&mut self) {
        let death = self.kept.worker_died();
        assert!(!death.lost, "{death:?}");
        self.start();
        while let Some(commands) = self
            .kept
            .next_exchange(self.levels, RestrictionOverride::NONE)
        {
            let events = self.perform(commands);
            self.take(events);
        }
        assert!(!self.kept.is_restoring());
        assert_eq!(self.said.last().map(String::as_str), Some(RESTORED));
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
        let bytes = events.into_iter().find_map(|event| match event {
            Event::Saved { bytes, .. } => Some(bytes),
            _ => None,
        });
        if bytes.is_some() {
            self.kept.saved();
            self.send(vec![Command::Written { document: DOCUMENT }]);
        }
        bytes.expect("a save answers with the file")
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
