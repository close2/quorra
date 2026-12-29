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

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use pdf_model::restriction::Operation;
use pdf_model::view::{
    Colour, Display, Property, Resumed, ScriptEdit, ScriptEvent, ScriptResult, ScriptRunner,
};
use viewer_core::{
    AlertButton, AlertButtons, AlertIcon, Answer, Answered, Command, Committing, DocumentId, Edit,
    Entered, Event, PageTarget, PointerAction, Printing, Purpose, Query, RestrictionLevel,
    RestrictionPolicy, RestrictionScope, SaveNumber, ScriptAnswer, ScriptAsks, ScriptQuestion,
    ScriptRunners, Scripting, Sheet, Viewer,
};

const DOCUMENT: DocumentId = DocumentId(1);

/// One page with two text fields — `name`, which states a `/V` and another `/DV`, and `other` — and
/// a push-button whose `/A` is `action` — with `catalog` and `page` among the entries of each.
fn form(catalog: &str, page: &str, action: &str) -> Vec<u8> {
    form_with(catalog, page, "", action)
}

/// [`form`], with `name` among the entries of the field of that name.
fn form_with(catalog: &str, page: &str, name: &str, action: &str) -> Vec<u8> {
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
        &format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (stated) /DV (default) /F 4 \
             /Rect [20 200 220 230] {name} >>"
        ),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (other) /F 4 /Rect [20 150 220 180] >>",
        &format!(
            "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (button) /F 4 \
             /Rect [20 20 80 50] /A << {action} >> >>"
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ];
    written(&bodies)
}

/// A file of these objects, numbered from 1, whose catalog is the first.
fn written(bodies: &[&str]) -> Vec<u8> {
    use std::fmt::Write as _;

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
    /// The last save handed over.
    save: SaveNumber,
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
            save: SaveNumber::new(0),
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

    /// A save whose bytes the host is handed, by its number.
    fn save(&mut self) -> SaveNumber {
        let events = self.send(Command::Save);
        self.save = events
            .iter()
            .find_map(Event::save)
            .unwrap_or_else(|| panic!("the save is handed over: {events:?}"));
        self.save
    }

    /// The host's word that the bytes of the last save are on disk.
    fn written(&mut self) {
        self.is_on_disk(self.save);
    }

    /// The host's word that the bytes of `save` are.
    fn is_on_disk(&mut self, save: SaveNumber) {
        self.send(Command::Written {
            document: DOCUMENT,
            save,
        });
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

    /// The page of [`library`] imported, as the server's answer and then the file it names.
    fn import_the_page(&mut self, events: &str) {
        self.import(TEMPLATE);
        self.send(Command::Supply {
            purpose: Purpose::NamedPage,
            bytes: Some(library(events)),
        });
        assert_eq!(self.pages(), 2, "the page came");
    }

    fn pages(&self) -> usize {
        let Answer::Count(pages) = self.viewer.query(Query::PageCount) else {
            panic!("the document has pages");
        };
        pages
    }

    /// What a field shows on the first page, or on the last.
    fn value_on(&mut self, page: PageTarget, name: &str) -> String {
        self.send(Command::GoTo(page));
        self.value(name)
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

/// A second file, whose template holds the text field `order` with `events` among its entries.
fn library(events: &str) -> Vec<u8> {
    written(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 12 Tf 0 g) \
         /DR << /Font << /Helv 6 0 R >> >> >> /Names << /Templates << /Names [(stamp) 4 0 R] >> \
         >> >>",
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
        "<< /Type /Template /MediaBox [0 0 300 300] /Annots [5 0 R] >>",
        &format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (order) /V (stated) /F 4 /P 4 0 R \
             /Rect [20 200 220 230] {events} >>"
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ])
}

const TEMPLATE: &str =
    "/Pages [<< /Templates [<< /TRef << /Name (stamp) /F (library.pdf) >> >>] >>]";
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

/// Two saves on their way at once, and every way the host's words about them can come: the mark is
/// off only where the newest file on disk holds what the document does (ADR 10548).
#[test]
fn each_of_two_saves_in_flight_answers_for_its_own_work() {
    let two = || {
        let mut open = Watched::open();
        open.fill("name", "first");
        let first = open.save();
        open.fill("name", "second");
        let second = open.save();
        assert_ne!(first, second);
        open.is(true, "neither is on disk");
        (open, first, second)
    };

    let (mut open, first, second) = two();
    open.is_on_disk(first);
    open.is(true, "the second is not on disk, and its write may fail");
    open.is_on_disk(second);
    open.is(false, "both are");

    let (mut open, first, second) = two();
    open.is_on_disk(second);
    open.is(false, "the first failed, and the second holds its work too");
    open.is_on_disk(first);
    open.is(false, "a late word about the older file takes nothing back");

    let (mut open, first, second) = two();
    open.fill("name", "third");
    open.is_on_disk(first);
    open.is_on_disk(second);
    open.is(true, "an edit since both");

    let (mut open, first, _) = two();
    open.is_on_disk(first);
    open.send(Command::Undo);
    open.is(false, "back at what the first holds");
}

/// A number no save of this document waits under changes nothing: one made up, one from before the
/// document was closed and another opened under its name, and one of another viewer's.
#[test]
fn a_number_of_no_save_that_waits_clears_no_mark() {
    let mut open = Watched::open();
    open.fill("name", "first");
    let before = open.save();
    for made_up in [0, before.get().wrapping_add(1), u64::MAX] {
        open.is_on_disk(SaveNumber::new(made_up));
        open.is(true, "no save has that number");
    }
    open.send(Command::Close(DOCUMENT));
    open.mark = false;
    open.send(Command::Open {
        id: DOCUMENT,
        bytes: form("", "", "/S /ResetForm").into(),
        password: None,
        fragment: None,
    });
    open.fill("name", "first");
    open.is_on_disk(before);
    open.is(true, "that save was of the document that stood here before");

    let mut other = Watched::open();
    other.fill("name", "first");
    let theirs = other.save();
    open.save();
    open.is_on_disk(theirs);
    open.is(true, "that save was another viewer's");
    open.written();
    open.is(false, "this one's own");
}

/// The host's word that everything is on disk is newer than any save it has not spoken of.
#[test]
fn a_save_from_before_everything_was_on_disk_takes_nothing_back() {
    let mut open = Watched::open();
    open.fill("name", "first");
    let before = open.save();
    open.fill("name", "second");
    open.send(Command::OnDisk { document: DOCUMENT });
    open.is(false, "the host says so");
    open.is_on_disk(before);
    open.is(false, "the older file is not the newest");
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

/// A runner whose scripts set `other` to their own text, and whose scripts beginning `ask` do so
/// only once a person has answered the questions they put: `ask one, two` asks twice, and ends once,
/// at the second answer, as a script does.
#[derive(Debug, Default)]
struct Asking {
    held: Mutex<Held>,
}

/// What an [`Asking`] runner holds between a run and its end.
#[derive(Debug, Default)]
struct Held {
    /// The runs that wait on answers, the first of them the one whose question is out or next.
    waiting: VecDeque<Waits>,
    /// Whether that question is out.
    out: bool,
    /// Whether the last run answered at once and waits.
    asked: bool,
    /// The runs that have ended.
    ended: VecDeque<Resumed>,
}

/// A run that waits: what each answer it still needs sets, and what it does at its end.
#[derive(Debug)]
struct Waits {
    each: VecDeque<String>,
    end: Resumed,
}

impl Asking {
    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A run that sets `other` to `text`.
fn setting(text: &str) -> ScriptResult {
    ScriptResult {
        rc: true,
        value: None,
        change: None,
        edits: vec![ScriptEdit::Value {
            field: "other".to_owned(),
            value: text.to_owned(),
        }],
        report: Vec::new(),
    }
}

impl ScriptRunner for Asking {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        let asked = event.script.strip_prefix("ask ");
        self.held().asked = asked.is_some();
        let Some(asked) = asked else {
            return setting(event.script);
        };
        let nothing = ScriptResult {
            edits: Vec::new(),
            ..setting("")
        };
        self.held().waiting.push_back(Waits {
            each: asked.split(", ").map(str::to_owned).collect(),
            end: Resumed {
                site: event.site,
                field: event.field.to_owned(),
                result: nothing.clone(),
            },
        });
        nothing
    }

    fn waiting(&self) -> bool {
        self.held().asked
    }

    fn take_resumed(&self) -> Option<Resumed> {
        self.held().ended.pop_front()
    }
}

impl ScriptAsks for Asking {
    fn take_question(&self) -> Option<ScriptQuestion> {
        let mut held = self.held();
        if held.out || held.waiting.is_empty() {
            return None;
        }
        held.out = true;
        Some(ScriptQuestion::Alert {
            message: "Clear the form?".to_owned(),
            icon: AlertIcon::Question,
            buttons: AlertButtons::YesNo,
            title: None,
        })
    }

    fn answer(&self, _: ScriptAnswer) {
        let mut held = self.held();
        held.out = false;
        let Some(run) = held.waiting.front_mut() else {
            return;
        };
        if let Some(text) = run.each.pop_front() {
            run.end.result.edits.extend(setting(&text).edits);
        }
        if run.each.is_empty() {
            let ended = held.waiting.pop_front().map(|run| run.end);
            held.ended.extend(ended);
        }
    }

    fn withdrawn(&self) -> bool {
        false
    }
}

#[derive(Debug, Default)]
struct Askers(Arc<Asking>);

impl ScriptRunners for Askers {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        self.runner_that_asks().0
    }

    fn runner_that_asks(&self) -> (Arc<dyn ScriptRunner>, Option<Arc<dyn ScriptAsks>>) {
        let runner: Arc<dyn ScriptRunner> = Arc::<Asking>::clone(&self.0);
        let asks: Arc<dyn ScriptAsks> = Arc::<Asking>::clone(&self.0);
        (runner, Some(asks))
    }
}

impl Watched {
    /// [`form`] with `name` answering `events`, its button running `script`, under an [`Asking`]
    /// runner.
    fn asking(events: &str, script: &str) -> Self {
        let mut open = Self::open_on(
            Scripting::Run(Arc::new(Askers::default())),
            form_with("", "", events, &format!("/S /JavaScript /JS ({script})")),
        );
        open.send(Command::Presented);
        open
    }

    fn answer(&mut self) -> Vec<Event> {
        self.send(Command::AnswerScript {
            document: DOCUMENT,
            answer: ScriptAnswer::Pressed(AlertButton::Yes),
        })
    }

    /// A click inside the field `name`.
    fn click_name(&mut self) {
        let at = self.at(100.0, 215.0);
        for action in [PointerAction::Pressed, PointerAction::Released] {
            self.send(Command::Pointer { at, action });
        }
    }
}

/// What a button's script does once its question is answered is a step of its own (ADR 10106): the
/// press moved nothing, and the last field filled is no part of it.
#[test]
fn what_an_answer_did_is_undone_and_nothing_with_it() {
    let mut open = Watched::asking("", "ask cleared, twice");
    open.fill("name", "typed");
    open.commit("name");
    open.press_reset();
    assert_eq!(open.value("other"), "", "nothing moves before the answer");
    let asked = open.answer();
    assert!(
        asked
            .iter()
            .any(|event| matches!(event, Event::ScriptAsking { .. })),
        "the second question: {asked:?}"
    );
    assert_eq!(open.value("other"), "", "the script has not ended");
    open.answer();
    assert_eq!(open.value("other"), "twice");

    open.send(Command::Undo);
    assert_eq!(open.value("other"), "", "both answers are one press's");
    assert_eq!(open.value("name"), "typed");
    open.send(Command::Redo);
    assert_eq!(open.value("other"), "twice");

    let mut first = Watched::asking("", "ask cleared");
    first.press_reset();
    first.answer();
    assert_eq!(first.value("other"), "cleared");
    first.send(Command::Undo);
    assert_eq!(first.value("other"), "", "with nothing filled before it");
    first.is(false, "the document as it opened");
}

/// The question a commit's own script put belongs to that commit, and its outcome goes with it.
#[test]
fn an_answer_to_a_commit_s_question_is_the_commit_s() {
    let mut open = Watched::asking("/AA << /V << /S /JavaScript /JS (ask seen) >> >>", "x");
    open.fill("other", "before");
    open.commit("other");
    open.fill("name", "typed");
    open.commit("name");
    open.answer();
    assert_eq!(open.value("other"), "seen");
    open.send(Command::Undo);
    assert_eq!(open.value("name"), "stated");
    assert_eq!(open.value("other"), "before");
}

/// Scripts a person allows after filling a field: what the opening's scripts set then is undone
/// without what was filled. Allowed before anything was filled, it is the document as it opened.
#[test]
fn what_scripts_allowed_late_set_is_undone_without_the_work_before_it() {
    let allow = |open: &mut Watched| {
        open.send(Command::AnswerScripts {
            document: DOCUMENT,
            proceed: true,
        });
        assert_eq!(open.value("other"), "opened");
    };
    let opened = || {
        let mut open = Watched::open_with(
            Scripting::Ask(Arc::new(Setters)),
            "/OpenAction << /S /JavaScript /JS (opened) >>",
            "",
        );
        open.send(Command::Presented);
        open
    };
    let mut filled = opened();
    filled.fill("name", "typed");
    filled.commit("name");
    allow(&mut filled);
    filled.send(Command::Undo);
    assert_eq!(filled.value("name"), "typed");
    assert_eq!(filled.value("other"), "");

    let mut untouched = opened();
    allow(&mut untouched);
    untouched.is(false, "the document as it opens");
    untouched.send(Command::Undo);
    assert_eq!(untouched.value("other"), "opened");
}

/// A server's answer that waited for a print to end is a step as one that did not wait is.
#[test]
fn an_import_a_print_held_is_undone_without_the_field_before_it() {
    let mut open = Watched::open();
    open.fill("name", "typed");
    open.commit("name");
    open.send(Command::Print(Printing::Start(Sheet {
        media: None,
        scale: 1.0,
        page_scale: 1.0,
    })));
    open.import(FIELDS);
    assert_eq!(open.value("other"), "", "held while the job runs");
    open.send(Command::Print(Printing::Finish));
    assert_eq!(open.value("other"), "imported");
    open.send(Command::Undo);
    assert_eq!(open.value("other"), "");
    assert_eq!(open.value("name"), "typed");
}

/// A click inside the field being typed into, whose `/U` script sets another field, stands inside
/// that typing: no undo stops between it and the commit, where the field would be left typed and
/// uncommitted (ADRs 7933, 10106).
#[test]
fn no_undo_stops_inside_a_typing_its_own_script_interrupted() {
    let mut open = Watched::asking("/AA << /U << /S /JavaScript /JS (clicked) >> >>", "x");
    open.click_name();
    open.send(Command::Undo);
    assert_eq!(open.value("other"), "", "a click alone is a step");
    open.fill("name", "typed");
    open.click_name();
    assert_eq!(open.value("other"), "clicked");
    open.commit("name");
    open.send(Command::Undo);
    assert_eq!(open.value("name"), "stated");
    assert_eq!(open.value("other"), "");
    open.send(Command::Redo);
    assert_eq!(open.value("name"), "typed");
    assert_eq!(open.value("other"), "clicked");
}

/// A person who undoes while a script's question is on the screen has still answered the question
/// of a press that stands: what the answer does is a step of its own, put where the person is, and
/// the work undone stays to be brought back (ADR 10146).
#[test]
fn an_answer_after_an_undo_keeps_the_undone_work() {
    let mut open = Watched::asking("", "ask cleared");
    open.fill("name", "typed");
    open.commit("name");
    open.press_reset();
    open.send(Command::Undo);
    assert_eq!(open.value("name"), "stated");
    open.answer();
    assert_eq!(open.value("other"), "cleared");
    open.send(Command::Redo);
    assert_eq!(open.value("name"), "typed", "the undone work comes back");
    assert_eq!(open.value("other"), "cleared", "beside what the answer did");
    open.send(Command::Undo);
    assert_eq!(open.value("name"), "stated");
    assert_eq!(open.value("other"), "cleared");
    open.send(Command::Undo);
    assert_eq!(open.value("other"), "");
    open.is(false, "every step undone");
}

/// The same for the scripts a person allows after an undo.
#[test]
fn scripts_allowed_after_an_undo_keep_the_undone_work() {
    // With every entry undone, and with one still standing before the undone one.
    for standing in [None, Some("typed")] {
        let mut open = Watched::open_with(
            Scripting::Ask(Arc::new(Setters)),
            "/OpenAction << /S /JavaScript /JS (opened) >>",
            "",
        );
        open.send(Command::Presented);
        for value in standing.into_iter().chain(["later"]) {
            open.fill("name", value);
            open.commit("name");
        }
        open.send(Command::Undo);
        open.send(Command::AnswerScripts {
            document: DOCUMENT,
            proceed: true,
        });
        assert_eq!(open.value("other"), "opened");
        open.send(Command::Redo);
        assert_eq!(open.value("name"), "later");
        assert_eq!(open.value("other"), "opened");
        open.send(Command::Undo);
        assert_eq!(open.value("name"), standing.unwrap_or("stated"));
        assert_eq!(open.value("other"), "opened");
    }
}

/// Two acts' questions, one waiting behind the other: each answer's work goes with the act whose
/// script put its question, and never with the last thing the person did (ADR 10146).
#[test]
fn two_acts_questions_are_undone_apart() {
    let mut open = Watched::asking(
        "/AA << /V << /S /JavaScript /JS (ask seen) >> >>",
        "ask cleared",
    );
    open.press_reset();
    open.fill("name", "typed");
    open.commit("name");
    open.answer();
    assert_eq!(
        open.value("other"),
        "cleared",
        "the press's question is first"
    );
    open.answer();
    assert_eq!(open.value("other"), "seen");

    open.send(Command::Undo);
    assert_eq!(open.value("other"), "cleared");
    open.send(Command::Undo);
    assert_eq!(open.value("other"), "");
    assert_eq!(
        open.value("name"),
        "typed",
        "the commit stands without them"
    );
    open.send(Command::Undo);
    assert_eq!(open.value("name"), "stated");
    open.is(false, "every step undone");
}

/// Two servers' answers held by one print are two steps, as they are where no print holds them.
#[test]
fn two_imports_a_print_held_are_two_steps() {
    let mut open = Watched::open();
    open.send(Command::Print(Printing::Start(Sheet {
        media: None,
        scale: 1.0,
        page_scale: 1.0,
    })));
    open.import(FIELDS);
    open.import("/Fields [<< /T (other) /V (again) >>]");
    open.send(Command::Print(Printing::Finish));
    assert_eq!(open.value("other"), "again");
    open.send(Command::Undo);
    assert_eq!(open.value("other"), "imported");
    open.send(Command::Undo);
    assert_eq!(open.value("other"), "");
}

/// A field typed into and never left is committed by a value given to another, as its own step: one
/// undo takes the second field's value back and leaves the typing, committed (ADR 10146).
#[test]
fn an_undo_of_another_field_s_value_leaves_the_typing_before_it() {
    let mut open = Watched::open();
    open.fill("name", "typed");
    open.fill("other", "later");
    // The press that moves the focus comes behind the value, as a click on a box has them.
    open.commit("name");
    open.send(Command::Undo);
    assert_eq!(open.value("other"), "");
    assert_eq!(open.value("name"), "typed");
    open.send(Command::Undo);
    assert_eq!(open.value("name"), "stated");
    open.is(false, "every step undone");
}

/// The reset-form button pressed from the keyboard while a field is typed into: the typing is
/// committed first and is its own step, so one undo brings it back (ADR 10147).
#[test]
fn an_undo_of_a_reset_pressed_by_a_key_brings_the_typing_back() {
    let mut open = Watched::open();
    open.click_name();
    open.fill("name", "typed");
    open.send(Command::Activate(pdf_syntax::ObjectId::new(6, 0)));
    assert_eq!(open.value("name"), "default");
    open.send(Command::Undo);
    assert_eq!(open.value("name"), "typed");
    open.send(Command::Undo);
    assert_eq!(open.value("name"), "stated");
}

/// An undo does the commits before it again, and a script of one of them puts its question again.
/// The answer is that commit's, as the first was: it adds no step and gives up no undone work.
#[test]
fn a_question_an_undo_puts_again_belongs_to_the_commit_it_repeats() {
    let mut open = Watched::asking("/AA << /V << /S /JavaScript /JS (ask seen) >> >>", "x");
    open.fill("name", "typed");
    open.commit("name");
    open.fill("other", "later");
    open.commit("other");
    open.send(Command::Undo);
    assert_eq!(open.value("other"), "", "nobody has answered");
    open.answer();
    open.answer();
    assert_eq!(open.value("other"), "seen");
    open.send(Command::Redo);
    assert_eq!(open.value("other"), "later", "the undone work comes back");
    open.send(Command::Undo);
    open.send(Command::Undo);
    assert_eq!(open.value("name"), "stated", "the answer added no step");
    assert_eq!(open.value("other"), "");
    open.is(false, "every step undone");
}

/// Two decisions meet here. A page of a second file is one step with its form, and what was undone
/// is given up where one is added, because its objects take numbers (ADR 10082). An answer is put in
/// where the person stands and gives up nothing (ADR 10146): it sets values and takes no number, so
/// the page behind it comes back with the field a person filled in it.
#[test]
fn an_answer_between_an_undo_and_a_redo_keeps_an_added_page_and_its_typing() {
    let mut open = Watched::asking("", "ask cleared");
    open.press_reset();
    open.import_the_page("");
    open.send(Command::GoTo(PageTarget::Last));
    open.fill("order", "typed");
    open.send(Command::Undo);
    assert_eq!(open.value("order"), "stated");
    open.send(Command::Undo);
    assert_eq!(open.pages(), 1, "the page and its form are one step");

    open.answer();
    assert_eq!(open.value("other"), "cleared", "the press's question");

    open.send(Command::Redo);
    assert_eq!(open.pages(), 2);
    assert_eq!(open.value_on(PageTarget::Last, "order"), "stated");
    open.send(Command::Redo);
    assert_eq!(open.value("order"), "typed");
    assert_eq!(open.value_on(PageTarget::First, "other"), "cleared");

    for _ in 0..2 {
        open.send(Command::Undo);
    }
    assert_eq!(open.pages(), 1);
    assert_eq!(open.value("other"), "cleared", "the answer is under both");
    open.send(Command::Undo);
    assert_eq!(open.value("other"), "");
    open.is(false, "every step undone");
}

/// The same where the question is the added field's own, put at its commit: the answer finds the
/// field's page undone and moves what the script named and nothing else, and the redo that does the
/// commit again puts the question again, whose answer is the commit's.
#[test]
fn an_answer_for_an_added_field_whose_page_was_undone_brings_no_page_back() {
    let mut open = Watched::asking("", "x");
    open.import_the_page("/AA << /V << /S /JavaScript /JS (ask seen) >> >>");
    open.send(Command::GoTo(PageTarget::Last));
    open.fill("order", "typed");
    open.commit("order");
    open.send(Command::Undo);
    open.send(Command::Undo);
    assert_eq!(open.pages(), 1);

    open.answer();
    assert_eq!(open.pages(), 1, "an answer adds no page");
    assert_eq!(open.value("other"), "seen");

    open.send(Command::Redo);
    open.send(Command::Redo);
    assert_eq!(open.pages(), 2);
    assert_eq!(open.value_on(PageTarget::Last, "order"), "typed");
    open.answer();
    assert_eq!(open.value("order"), "typed");
    for _ in 0..2 {
        open.send(Command::Undo);
    }
    assert_eq!(open.pages(), 1, "the second answer is no step");
    open.send(Command::Undo);
    assert_eq!(open.value("other"), "");
    open.is(false, "every step undone");
}

/// The question a runner put ends with the runner. The one the next puts for the same field is its
/// own commit's, so what its answer did is undone with that commit (ADR 10146).
#[test]
fn a_question_ends_with_the_runner_that_put_it() {
    let mut open = Watched::asking("/AA << /V << /S /JavaScript /JS (ask seen) >> >>", "x");
    open.fill("name", "first");
    open.commit("name");
    open.send(Command::Scripts(Scripting::Off));
    open.send(Command::Scripts(Scripting::Run(
        Arc::new(Askers::default()),
    )));
    open.note("between");
    open.fill("name", "second");
    open.commit("name");
    open.answer();
    assert_eq!(open.value("other"), "seen");
    open.send(Command::Undo);
    assert_eq!(open.value("other"), "", "the answer is the second commit's");
    assert_eq!(open.value("name"), "first");
}

/// A runner whose scripts are words: `hide` takes the field `other` off the screen, `paint` colours it,
/// and `write` gives it a value.
#[derive(Debug)]
struct Decorating;

impl ScriptRunner for Decorating {
    fn run(&self, event: &ScriptEvent<'_>) -> ScriptResult {
        let set = |property| ScriptEdit::Property {
            field: "other".to_owned(),
            widget: None,
            property,
        };
        let edits = event.script.split(' ').filter_map(|word| match word {
            "hide" => Some(set(Property::Display(Display::Hidden))),
            "paint" => Some(set(Property::FillColor(Colour::Rgb([1.0, 0.0, 0.0])))),
            "write" => Some(ScriptEdit::Value {
                field: "other".to_owned(),
                value: "written".to_owned(),
            }),
            _ => None,
        });
        ScriptResult {
            rc: true,
            value: None,
            change: None,
            edits: edits.collect(),
            report: Vec::new(),
        }
    }
}

#[derive(Debug)]
struct Decorators;

impl ScriptRunners for Decorators {
    fn runner(&self) -> Arc<dyn ScriptRunner> {
        Arc::new(Decorating)
    }
}

/// Whether the field `other` is on the screen, by where the form puts it.
fn other_shows(open: &Watched) -> bool {
    matches!(
        open.viewer.query(Query::FieldAt(open.at(120.0, 165.0))),
        Answer::Field { .. }
    )
}

/// **What a script did to a field's look is taken back with the act that made it run** (ADR 11284): a
/// commit whose script hides a field and colours it gives the field back when it is undone, and does both
/// again when it is redone.
#[test]
fn an_undo_of_a_commit_gives_back_how_a_field_looked() {
    let mut open = Watched::open_on(
        Scripting::Run(Arc::new(Decorators)),
        form_with(
            "",
            "",
            "/AA << /V << /S /JavaScript /JS (hide paint) >> >>",
            "/S /ResetForm",
        ),
    );
    open.send(Command::Presented);
    assert!(other_shows(&open));
    open.fill("name", "typed");
    open.commit("name");
    assert!(!other_shows(&open));
    open.send(Command::Undo);
    assert!(other_shows(&open));
    open.is(false, "the colour went with the value");
    open.send(Command::Redo);
    assert!(!other_shows(&open));
    open.is(true, "and came again with it");
}

/// A button whose script also writes a value is a step of its own, and the look goes with the value;
/// one that only hides or shows a part of the form is a look at another part, which leaves no step, takes no
/// undone edit away, and stands whatever is undone. So does §12.6.4.11's hide action.
#[test]
fn a_button_that_only_shows_or_hides_is_no_step_of_the_undo() {
    let pressing = |action: &str| {
        let mut open = Watched::open_on(Scripting::Run(Arc::new(Decorators)), form("", "", action));
        open.send(Command::Presented);
        open.fill("name", "typed");
        open.commit("name");
        open
    };
    let mut open = pressing("/S /JavaScript /JS (hide write)");
    open.press_reset();
    assert!(!other_shows(&open));
    open.send(Command::Undo);
    assert!(other_shows(&open), "hidden with the value it wrote");
    assert_eq!(open.value("name"), "typed");

    for action in ["/S /JavaScript /JS (hide)", "/S /Hide /T (other)"] {
        let mut open = pressing(action);
        open.send(Command::Undo);
        open.press_reset();
        assert!(!other_shows(&open), "{action}");
        open.send(Command::Redo);
        assert_eq!(open.value("name"), "typed", "{action} lost no undone edit");
        open.send(Command::Undo);
        assert_eq!(open.value("name"), "stated", "{action}");
        assert!(!other_shows(&open), "{action} stands");
        // An edit that takes the undone one's place leaves it standing too.
        open.fill("name", "again");
        open.send(Command::Undo);
        assert!(!other_shows(&open), "{action} stands behind a new edit");
    }
}

/// What a document's scripts hide as it opens is how it opened, and an undo of everything leaves it.
#[test]
fn an_undo_of_everything_leaves_what_the_opening_hid() {
    let mut open = Watched::open_with(
        Scripting::Run(Arc::new(Decorators)),
        "/OpenAction << /S /JavaScript /JS (hide paint) >>",
        "",
    );
    open.send(Command::Presented);
    open.fill("name", "typed");
    open.send(Command::Undo);
    assert!(!other_shows(&open));
    open.is(false, "as it opened");
}
