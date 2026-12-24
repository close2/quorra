//! The unsaved mark: whether what a save would write now differs from what the last save wrote.
//!
//! ISO 32000-2 §7.5.6's update writes every change a person made, so the mark is a comparison of
//! two such statements and not of two positions in the edit log: an undo followed by another edit
//! is at the saved position with another edit in it. Every way the state moves is one case here —
//! an edit, an undo, a redo, a typing committed or abandoned, an import with annotations and one
//! with fields alone (§12.7.8), a §12.7.6.3 reset, a save the host could not write, and a save
//! whose `Command::Written` arrives after the state has moved on.
//!
//! And an undo gives back each of those states as it stood, a reset, an import and a script's
//! value among them, which are no edit of the log (ADR 10051).

#![expect(
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use pdf_model::restriction::Operation;
use std::sync::Arc;

use pdf_model::view::{ScriptEdit, ScriptEvent, ScriptResult, ScriptRunner};
use viewer_core::{
    Answer, Answered, Command, Committing, DocumentId, Edit, Entered, Event, PointerAction,
    Printing, Query, RestrictionLevel, RestrictionPolicy, RestrictionScope, ScriptRunners,
    Scripting, Sheet, Viewer,
};

const DOCUMENT: DocumentId = DocumentId(1);

/// One page with two text fields — `name`, which states a `/V` and another `/DV`, and `other` — and
/// a push-button whose `/A` is `action` — with `catalog` and `page` among the entries of each.
fn form(catalog: &str, page: &str, action: &str) -> Vec<u8> {
    use std::fmt::Write as _;

    let bodies = [
        &format!(
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R] \
             /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 7 0 R >> >> >> {catalog} >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        &format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R 5 0 R 6 0 R] \
             {page} >>"
        ),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (stated) /DV (default) /F 4 \
         /Rect [20 200 220 230] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (other) /F 4 /Rect [20 150 220 180] >>",
        &format!(
            "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (button) /F 4 \
             /Rect [20 20 80 50] /A << {action} >> >>"
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (body, number) in bodies.iter().zip(1_u32..) {
        offsets.push(out.len());
        let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A viewer with [`form`] open, and the mark as the events a host is sent leave it.
struct Watched {
    viewer: Viewer,
    mark: bool,
}

impl Watched {
    fn open() -> Self {
        Self::open_with(Scripting::Off, "", "")
    }

    fn open_with(scripting: Scripting, catalog: &str, page: &str) -> Self {
        Self::open_on(scripting, form(catalog, page, "/S /ResetForm"))
    }

    fn open_on(scripting: Scripting, bytes: Vec<u8>) -> Self {
        let mut watched = Self {
            viewer: Viewer::new(400, 400, 1.0),
            mark: false,
        };
        watched.send(Command::Scripts(scripting));
        watched.send(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        });
        watched.is(false, "a document just opened");
        watched
    }

    /// Sends one command, keeps the mark as a host keeps it, and answers the events.
    fn send(&mut self, command: Command) -> Vec<Event> {
        let events: Vec<Event> = self.viewer.handle(command).collect();
        for event in &events {
            if let Event::Dirty { document, dirty } = event {
                assert_eq!(*document, DOCUMENT);
                assert_ne!(*dirty, self.mark, "the event is a change: {events:?}");
                self.mark = *dirty;
            }
        }
        events
    }

    /// Asserts the mark, as the query answers it and as the events left it: the two are one fact.
    fn is(&self, unsaved: bool, when: &str) {
        assert!(
            matches!(self.viewer.query(Query::Dirty), Answer::Dirty(dirty) if dirty == unsaved),
            "the query answers {unsaved} after {when}"
        );
        assert_eq!(self.mark, unsaved, "the events say {unsaved} after {when}");
    }

    fn fill(&mut self, field: &str, value: &str) {
        self.send(Command::Edit(Edit::SetField {
            field: field.into(),
            value: Entered::Text(value.to_owned()),
        }));
    }

    /// The value typed into `field` committed, as a loss of the keyboard focus commits it.
    fn commit(&mut self, field: &str) {
        self.send(Command::CommitField {
            field: field.into(),
            by: Committing::Enter,
        });
    }

    /// A note of `text` put on the page: one entry of the log, whatever its text.
    fn note(&mut self, text: &str) {
        let at = self.at(150.0, 100.0);
        self.send(Command::Edit(Edit::Note {
            at,
            text: text.to_owned(),
        }));
    }

    /// Where a point of the page's default user space is in the viewport.
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let Answer::Geometry(geometry) = self.viewer.query(Query::PageGeometry(0)) else {
            panic!("the page has a geometry");
        };
        (
            geometry.origin.0 + x * geometry.scale,
            geometry.origin.1 + (300.0 - y) * geometry.scale,
        )
    }

    /// A save whose bytes the host is handed.
    fn save(&mut self) {
        let events = self.send(Command::Save);
        assert!(
            events
                .iter()
                .any(|event| matches!(event, Event::Saved { .. })),
            "{events:?}"
        );
    }

    /// The host's word that those bytes are on disk.
    fn written(&mut self) {
        self.send(Command::Written { document: DOCUMENT });
    }

    fn import(&mut self, fdf: &str) {
        self.send(Command::Respond {
            document: DOCUMENT,
            answers: Answered::Import,
            source: "data.fdf".to_owned(),
            format: pdf_model::action::DataFormat::Fdf,
            bytes: format!(
                "%FDF-1.2\n1 0 obj\n<< /FDF << {fdf} >> >>\nendobj\ntrailer\n<< /Root 1 0 R \
                 >>\n%%EOF\n"
            )
            .into_bytes(),
        });
    }

    /// What a field shows.
    fn value(&self, name: &str) -> String {
        let Answer::Fields(fields) = self.viewer.query(Query::Fields) else {
            panic!("the page states a form");
        };
        fields
            .into_iter()
            .find(|field| field.name.qualified == name)
            .and_then(|field| field.value)
            .map_or_else(String::new, |shown| shown.text)
    }

    /// A click on the push-button, which resets the form unless it was opened with another action.
    fn press_reset(&mut self) {
        let at = self.at(50.0, 35.0);
        for action in [PointerAction::Pressed, PointerAction::Released] {
            self.send(Command::Pointer { at, action });
        }
    }
}

const FIELDS: &str = "/Fields [<< /T (other) /V (imported) >>]";
const NOTE: &str =
    "/Annots [<< /Type /Annot /Subtype /Text /Page 0 /Rect [40 40 60 60] /Contents (a note) >>]";

/// An undo and another edit leave the log as long as it was at the save, holding an edit the save
/// did not write. A field's value is two entries, its typing and its commit, and a note is one.
#[test]
fn another_edit_after_an_undo_past_the_save_is_unsaved() {
    let mut noted = Watched::open();
    noted.note("first");
    noted.save();
    noted.written();
    noted.is(false, "the note is on disk");
    noted.send(Command::Undo);
    noted.is(true, "an undo past the save");
    noted.note("second");
    noted.is(true, "another note in the undone one's place");
    noted.send(Command::Undo);
    noted.note("first");
    noted.is(false, "the note the file holds, put back");

    let mut open = Watched::open();
    open.fill("name", "first");
    open.save();
    open.written();
    open.is(false, "the save is on disk");
    open.send(Command::Undo);
    open.is(true, "an undo past the save");
    open.fill("name", "second");
    open.commit("name");
    open.is(true, "another value in the undone one's place");
    open.save();
    open.written();
    open.is(false, "that edit is on disk too");
}

/// The host's word can arrive after the state has moved on, and is then about the bytes it was
/// handed and not about what is on the screen.
#[test]
fn a_write_confirmed_late_counts_the_bytes_it_wrote_and_no_later_edit() {
    let mut open = Watched::open();
    open.fill("name", "first");
    open.save();
    open.send(Command::Undo);
    open.fill("name", "second");
    open.commit("name");
    open.written();
    open.is(true, "the bytes on disk hold the first value");

    let mut later = Watched::open();
    later.fill("name", "first");
    later.save();
    later.fill("other", "more");
    later.written();
    later.is(true, "an edit since the bytes were handed over");
    later.send(Command::Undo);
    later.is(false, "back at what the bytes hold");

    let mut undone = Watched::open();
    undone.fill("name", "first");
    undone.save();
    undone.send(Command::Undo);
    undone.is(false, "back at the file as it was opened");
    undone.written();
    undone.is(true, "the file now holds what was undone");
    undone.send(Command::Redo);
    undone.is(false, "a redo back to what the file holds");
}

/// A write that failed sends no word, so nothing is counted, and the next save's word is about the
/// next save's bytes.
#[test]
fn a_save_the_host_could_not_write_leaves_the_mark() {
    let mut open = Watched::open();
    open.fill("name", "first");
    open.save();
    open.is(true, "the bytes were handed over and not written");
    open.fill("name", "second");
    open.save();
    open.written();
    open.is(false, "the second save is on disk");
    open.written();
    open.is(false, "a second word about one save says nothing new");
}

/// A field typed into, committed and abandoned: the mark is about the value a save would write,
/// and a commit that changes no value changes nothing a save would write.
#[test]
fn a_typing_committed_or_abandoned_is_weighed_by_its_value() {
    let mut open = Watched::open();
    open.fill("name", "first");
    open.save();
    open.written();
    open.fill("name", "first and more");
    open.is(true, "typing");
    open.send(Command::CancelField {
        field: "name".into(),
    });
    open.is(
        false,
        "the typing is abandoned, and the value is the saved one",
    );
    open.fill("name", "second");
    open.commit("name");
    open.is(true, "the commit");
}

/// §12.7.8's values are written by a save (ADR 1661), so an import that fills fields and places no
/// annotation is unsaved work, though it is no entry of the log.
#[test]
fn an_import_of_field_values_alone_is_unsaved_until_it_is_written() {
    let mut open = Watched::open();
    open.import(FIELDS);
    open.is(true, "an import of one field value");
    open.save();
    open.written();
    open.is(false, "the imported value is on disk");

    let mut both = Watched::open();
    both.import(&format!("{FIELDS} {NOTE}"));
    both.is(true, "an import of a value and a note");
    both.send(Command::Undo);
    both.is(
        false,
        "an undo takes the import back, its value with its note (ADR 10051)",
    );
}

/// §12.7.6.3's reset changes the values a save writes (ADR 1796), so it is unsaved work wherever
/// it came from.
#[test]
fn a_form_reset_by_an_action_is_unsaved_until_it_is_written() {
    let mut open = Watched::open();
    open.press_reset();
    open.is(true, "the reset");
    open.save();
    open.written();
    open.is(false, "the defaults are on disk");
}

/// A runner whose every script sets the field `other` to the script's own text.
#[derive(Debug)]
struct Setting;

impl ScriptRunner for Setting {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits: vec![ScriptEdit::Value {
                field: "other".to_owned(),
                value: event.script.to_owned(),
            }],
            report: Vec::new(),
        }
    }
}

#[derive(Debug)]
struct Setters;

impl ScriptRunners for Setters {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Setting)
    }
}

/// What a document's own scripts set as it opens is the document as it opened, and no one's work:
/// the next opening does the same. What one sets later is a change a save writes.
#[test]
fn a_script_s_change_counts_from_the_end_of_the_opening() {
    let mut open = Watched::open_with(
        Scripting::Run(Arc::new(Setters)),
        "/OpenAction << /S /JavaScript /JS (opened) >> /AA << /DS << /S /JavaScript /JS (saved) >> >>",
        "/AA << /O << /S /JavaScript /JS (page) >> >>",
    );
    open.send(Command::Presented);
    open.is(false, "the opening's own scripts");
    open.fill("name", "typed");
    open.is(true, "a person's value");

    // Table 200's `/DS` runs "after saving a document" and is no part of what was written.
    open.save();
    open.written();
    open.is(true, "a value set after the bytes were made");
    open.save();
    open.written();
    open.is(
        false,
        "the second save wrote it, and its own script sets the same",
    );
}

/// **Undoing everything returns to the document as it opened, its own scripts' values with it**
/// (review 3186's M04): what the opening set is no entry of the log, so an undo that dropped it
/// would leave a document that differs from the one that opened, and call it a person's work. A
/// redo and a second undo come to the same two states.
#[test]
fn undoing_everything_leaves_what_the_opening_s_scripts_set() {
    let mut open = Watched::open_with(
        Scripting::Run(Arc::new(Setters)),
        "/OpenAction << /S /JavaScript /JS (opened) >>",
        "",
    );
    let other = |open: &Watched| {
        let Answer::Fields(fields) = open.viewer.query(Query::Fields) else {
            panic!("the page states a form");
        };
        fields
            .iter()
            .find(|field| field.name.qualified == "other")
            .map_or_else(String::new, |field| format!("{:?}", field.value))
    };
    open.send(Command::Presented);
    assert!(other(&open).contains("opened"), "{}", other(&open));
    for round in ["an undo", "a redo and another undo"] {
        if round == "an undo" {
            open.fill("name", "typed");
        } else {
            open.send(Command::Redo);
        }
        open.is(true, "a person's value");
        open.send(Command::Undo);
        open.is(false, round);
        assert!(other(&open).contains("opened"), "{}", other(&open));
    }
}

/// Table 200's `/WS`, "before saving a document", and `/DS`, after it: a value either writes is on
/// the page the save leaves in view, so the save asks for the page to be drawn again. The same
/// scripts over a field that already holds what they write change nothing drawn and ask for none.
#[test]
fn a_value_a_saves_own_script_writes_is_drawn() {
    for trigger in ["WS", "DS"] {
        let mut open = Watched::open_with(
            Scripting::Run(Arc::new(Setters)),
            &format!("/AA << /{trigger} << /S /JavaScript /JS (stamped) >> >>"),
            "",
        );
        open.send(Command::Presented);
        let drawn_again = |open: &mut Watched| {
            open.send(Command::Save)
                .iter()
                .any(|event| matches!(event, Event::NeedsRender(_)))
        };
        assert!(drawn_again(&mut open), "/{trigger} wrote a value");
        assert!(
            !drawn_again(&mut open),
            "/{trigger} wrote the same value again"
        );
    }
}

/// The same of `/WP`, "before printing a document": the value its script writes is in the document
/// from then on, whatever becomes of the print. A print that begins draws every page again; one that
/// waits for the reader's answer about the scaling §12.2's `/Enforce` names does not, and there the
/// value alone asks for it.
#[test]
fn a_value_a_prints_own_script_writes_is_drawn() {
    let mut open = Watched::open_with(
        Scripting::Run(Arc::new(Setters)),
        "/AA << /WP << /S /JavaScript /JS (stamped) >> >> \
         /ViewerPreferences << /PrintScaling /None /Enforce [/PrintScaling] >>",
        "",
    );
    open.send(Command::Restrict(RestrictionScope::Window(
        RestrictionPolicy::default().with(Operation::OverridePreference, RestrictionLevel::Ask),
    )));
    open.send(Command::Presented);
    let sheet = Sheet {
        media: None,
        scale: 1.0,
        page_scale: 1.0,
    };
    let events = open.send(Command::Print(Printing::Start(sheet)));
    let any = |wanted: fn(&Event) -> bool| events.iter().any(wanted);
    assert!(
        any(|event| matches!(event, Event::Asking { .. }))
            && !any(|event| matches!(event, Event::Printing { .. })),
        "the print waits: {events:?}"
    );
    assert!(
        any(|event| matches!(event, Event::NeedsRender(_))),
        "the script wrote a value"
    );
}

/// ISO 32000-2 §12.7.6.3: "Upon invocation of a reset-form action, an interactive PDF processor
/// shall reset selected interactive form fields to their default values" — and an undo of what a
/// person typed since says nothing about them. The reset itself is a step of its own, back to what
/// stood before it, and forward again.
#[test]
fn an_undo_of_a_later_edit_leaves_the_reset_before_it() {
    let mut open = Watched::open();
    open.fill("name", "typed");
    open.commit("name");
    open.press_reset();
    assert_eq!(open.value("name"), "default");
    open.fill("other", "later");
    open.commit("other");

    open.send(Command::Undo);
    assert_eq!(open.value("other"), "");
    assert_eq!(open.value("name"), "default", "the reset stands");
    open.send(Command::Undo);
    assert_eq!(open.value("name"), "typed", "and is undone as one step");
    open.send(Command::Undo);
    assert_eq!(open.value("name"), "stated");
    open.is(false, "every step undone");
    for _ in 0..3 {
        open.send(Command::Redo);
    }
    assert_eq!(open.value("name"), "default");
    assert_eq!(open.value("other"), "later");
}

/// §12.7.6.4's import, of values alone and with an annotation, stands as a reset does.
#[test]
fn an_undo_of_a_later_edit_leaves_the_import_before_it() {
    for data in [FIELDS.to_owned(), format!("{FIELDS} {NOTE}")] {
        let mut open = Watched::open();
        open.fill("other", "typed");
        open.commit("other");
        open.import(&data);
        assert_eq!(open.value("other"), "imported");
        open.fill("name", "later");
        open.commit("name");

        open.send(Command::Undo);
        assert_eq!(open.value("other"), "imported", "{data}");
        open.send(Command::Undo);
        assert_eq!(open.value("other"), "typed", "{data}");
        open.send(Command::Redo);
        assert_eq!(open.value("other"), "imported", "{data}");
    }
}

/// A value a button's script set is put back by an undo of something after it, and what a page's
/// script set, which nobody asked for, is no step of its own.
#[test]
fn an_undo_of_a_later_edit_leaves_what_a_script_set() {
    let mut open = Watched::open_on(
        Scripting::Run(Arc::new(Setters)),
        form("", "", "/S /JavaScript /JS (pressed)"),
    );
    open.send(Command::Presented);
    open.fill("name", "first");
    open.commit("name");
    open.press_reset();
    assert_eq!(open.value("other"), "pressed");
    open.fill("name", "second");
    open.commit("name");

    open.send(Command::Undo);
    assert_eq!(open.value("name"), "first");
    assert_eq!(open.value("other"), "pressed");
    open.send(Command::Undo);
    assert_eq!(open.value("name"), "first");
    assert_eq!(open.value("other"), "");
}
