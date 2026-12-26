//! Every kind of mark a person can put on a page, move, delete or undo, on every kind of file and
//! every kind of page, through `Command::Save` and a second reading of the bytes (ADR 10338).
//!
//! The rule under test is one sentence: what the window shows is in the file, or its refusal was
//! said. The expected values are ISO 32000-2's: an annotation is on a page because the page's
//! `/Annots` lists it (§12.5.2), a file is in a document because the `/EmbeddedFiles` tree names it
//! (§7.7.4), a field holds what its `/V` states (§12.7.4.1), and a page is one of the document's
//! because the page tree leads to it (§7.7.3).

#![expect(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that is not what it states stops the test, and its numbers are \
              the few it writes"
)]

use std::fmt::Write as _;

use pdf_syntax::{Document, Object, ObjectId};
use viewer_core::{
    Answer, AttachHome, Command, CopyProtection, DocumentId, Edit, Event, Holding, PageTarget,
    Purpose, Query, Selection, Viewer,
};

const DOCUMENT: DocumentId = DocumentId(1);
/// The link whose action asks for form data.
const LINK: ObjectId = ObjectId::new(9, 0);
/// The middle of the note each page is given by its producer, in default user space.
const PRODUCERS: (f32, f32) = (20.0, 20.0);
/// Where a mark is put, clear of the producer's.
const PLACE: (f32, f32) = (100.0, 100.0);
/// How far one is moved.
const BY: (f32, f32) = (30.0, 20.0);

/// What is unusual about a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum File {
    Healthy,
    /// Its cross-reference table is not where `startxref` says, so its objects are searched for.
    Rebuilt,
    /// It ends before its table, and its page names an object that is gone.
    CutShort,
    Encrypted,
    Signed,
    /// §12.8.2.3's usage rights, which grant filling a form and no annotation, in a permissions
    /// dictionary of its own and in the catalog.
    Rights,
    RightsInTheCatalog,
    /// The same in a file whose table is rebuilt.
    RebuiltRights,
}

const FILES: [File; 8] = [
    File::Healthy,
    File::Rebuilt,
    File::CutShort,
    File::Encrypted,
    File::Signed,
    File::Rights,
    File::RightsInTheCatalog,
    File::RebuiltRights,
];

/// The page a mark is put on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    /// The file's own.
    Own,
    /// One an import made of a template of this document (§12.7.8.3.3).
    Template,
    /// One an import brought from a second file (Table 253's `/F`).
    Imported,
}

/// One thing a person does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Note,
    TextBox,
    Highlight,
    FileOnThePage,
    FileInTheDocument,
    Fill,
    /// Of the mark put on the page last.
    Move,
    Resize,
    Delete,
    Retype,
    Answer,
    /// Of the producer's note.
    MoveTheirs,
    DeleteTheirs,
    Undo,
    Redo,
}

/// The file's objects, in order from 1, with what `file` states of them.
fn objects(file: File) -> Vec<String> {
    let marks = "BT /F1 12 Tf 60 150 Td (words) Tj ET";
    let perms = match file {
        File::Rights | File::RebuiltRights => "/Perms 14 0 R",
        File::RightsInTheCatalog => "/Perms << /UR3 13 0 R >>",
        _ => "",
    };
    let form = if file == File::Signed {
        "/Fields [7 0 R 12 0 R] /SigFlags 3"
    } else {
        "/Fields [7 0 R]"
    };
    let lost = if file == File::CutShort {
        "/B 15 0 R /AF 16 0 R"
    } else {
        ""
    };
    let note = |of: &str| {
        format!(
            "<< /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Contents (theirs) /F 0 /P {of} >>"
        )
    };
    vec![
        format!(
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 8 0 R {perms} \
             /Names << /Templates << /Names [(stamp) 10 0 R] >> /Pages << /Names [(one) 3 0 R] >> \
             >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> /Annots [6 0 R 7 0 R 9 0 R] {lost} >>"
        ),
        format!("<< /Length {} >>\nstream\n{marks}\nendstream", marks.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        note("3 0 R"),
        "<< /Type /Annot /Subtype /Widget /Rect [120 10 190 30] /F 4 /FT /Tx /T (order) \
         /DA (/F1 12 Tf 0 g) >>"
            .to_owned(),
        format!("<< {form} /DR << /Font << /F1 5 0 R >> >> /DA (/F1 12 Tf 0 g) >>"),
        "<< /Type /Annot /Subtype /Link /Rect [0 180 20 200] \
         /A << /Type /Action /S /ImportData /F (data.fdf) >> >>"
            .to_owned(),
        "<< /Type /Template /MediaBox [0 0 200 200] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> /Annots [11 0 R] >>"
            .to_owned(),
        note("10 0 R"),
        "<< /FT /Sig /T (signed) /V 13 0 R >>".to_owned(),
        "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 0 0 0] /Contents <00> \
         /Reference [<< /Type /SigRef /TransformMethod /UR3 /TransformParams \
         << /Type /TransformParams /V /2.2 /P true /Form [/FillIn] /Document [/FullSave] >> >>] >>"
            .to_owned(),
        "<< /UR3 13 0 R >>".to_owned(),
    ]
}

/// The bytes of one kind of file.
fn bytes(file: File) -> Vec<u8> {
    let objects = objects(file);
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(&objects) {
        offsets.push(out.len());
        writeln!(out, "{number} 0 obj\n{object}\nendobj").expect("a string takes it");
    }
    if file == File::CutShort {
        return out.into_bytes();
    }
    let table = out.len();
    let size = objects.len() + 1;
    writeln!(out, "xref\n0 {size}\n0000000000 65535 f ").expect("a string takes it");
    for offset in offsets {
        writeln!(out, "{offset:010} 00000 n ").expect("a string takes it");
    }
    let stated = match file {
        File::Rebuilt | File::RebuiltRights => table + 3,
        _ => table,
    };
    write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R /ID [<00112233445566778899aabbccddeeff> \
         <00112233445566778899aabbccddeeff>] >>\nstartxref\n{stated}\n%%EOF\n"
    )
    .expect("a string takes it");
    let mut out = out.into_bytes();
    if matches!(file, File::Rebuilt | File::RebuiltRights) {
        // The keyword itself is spelled wrong, so that no table is read there either.
        out[table..table + 4].copy_from_slice(b"xerf");
    }
    if file == File::Encrypted {
        return encrypted(&out, objects.len());
    }
    let read = Document::open(out.clone()).expect("it opens");
    assert_eq!(
        read.xref().recovered_by_scan(),
        matches!(file, File::Rebuilt | File::RebuiltRights),
        "{file:?}"
    );
    out
}

/// `plain` at revision 6, its `count` objects under the numbers they have.
fn encrypted(plain: &[u8], count: usize) -> Vec<u8> {
    use pdf_syntax::serialize::{Assembly, Form, Options};
    let source = Document::open(plain.to_vec()).expect("it opens");
    let mut assembly = Assembly::new(vec![&source]);
    for number in (1..).take(count) {
        let id = ObjectId::new(number, 0);
        assert_eq!(assembly.copy(0, id).expect("it copies"), id);
    }
    assembly.set_root(ObjectId::new(1, 0));
    let mut out = Vec::new();
    pdf_syntax::serialize_encrypted(
        &assembly,
        pdf_syntax::Version { major: 2, minor: 0 },
        Options::new(Form::Table),
        &pdf_syntax::Protection::owner_only("keeper"),
        &mut pdf_syntax::SystemEntropy,
        &mut out,
    )
    .expect("it is encrypted");
    out
}

fn does(viewer: &mut Viewer, command: Command) -> Vec<Event> {
    viewer.handle(command).collect()
}

fn notes(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .flat_map(|event| match event {
            Event::Reported { notes, .. } => notes.clone(),
            _ => Vec::new(),
        })
        .collect()
}

/// `file` open and turned to `page`.
fn opened(file: File, page: Page) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    does(
        &mut viewer,
        Command::Open {
            id: DOCUMENT,
            bytes: bytes(file).into(),
            password: None,
            fragment: None,
        },
    );
    let from = match page {
        Page::Own => return viewer,
        Page::Template => "",
        Page::Imported => "/F (library.pdf)",
    };
    supplied(
        &mut viewer,
        &format!("/Pages [ << /Templates [ << /TRef << /Name (stamp) {from} >> >> ] >> ]"),
    );
    if page == Page::Imported {
        does(
            &mut viewer,
            Command::Supply {
                purpose: Purpose::NamedPage,
                bytes: Some(bytes(File::Healthy)),
            },
        );
    }
    does(&mut viewer, Command::GoTo(PageTarget::Last));
    viewer
}

/// Clicks the link and answers its question with form data stating `entries`.
fn supplied(viewer: &mut Viewer, entries: &str) {
    does(viewer, Command::Activate(LINK));
    let fdf = format!(
        "%FDF-1.2\n1 0 obj\n<< /FDF << {entries} >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n"
    );
    does(
        viewer,
        Command::Supply {
            purpose: Purpose::ImportData,
            bytes: Some(fdf.into_bytes()),
        },
    );
}

/// How many pages the window has.
fn pages(viewer: &Viewer) -> usize {
    match viewer.query(Query::PageCount) {
        Answer::Count(count) => count,
        other => panic!("a page count answers with a count: {other:?}"),
    }
}

/// Where a point of the last page's default user space is in the window.
fn on_the_screen(viewer: &Viewer, (x, y): (f32, f32)) -> (f32, f32) {
    let index = pages(viewer) - 1;
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(index)) else {
        panic!("page {index} is on the screen");
    };
    (
        geometry.origin.0 + x * geometry.scale,
        geometry.origin.1 + (geometry.page.height - y) * geometry.scale,
    )
}

/// The annotation under a point of the page shown.
fn under(viewer: &Viewer, at: (f32, f32)) -> Option<ObjectId> {
    match viewer.query(Query::Annotation(Holding::At(on_the_screen(viewer, at)))) {
        Answer::Annotation { annotation, .. } => Some(annotation),
        _ => None,
    }
}

/// Carries out one act.
fn act(viewer: &mut Viewer, what: Act) -> Vec<Event> {
    match what {
        Act::Undo => return does(viewer, Command::Undo),
        Act::Redo => return does(viewer, Command::Redo),
        _ => {}
    }
    let at = on_the_screen(viewer, PLACE);
    let to = on_the_screen(viewer, (PLACE.0 + BY.0, PLACE.1 + BY.1));
    let attach = |home| Edit::Attach {
        bytes: b"kept".to_vec().into(),
        name: "ledger.txt".to_owned(),
        description: None,
        mime: None,
        home,
    };
    let ours = under(viewer, PLACE);
    let theirs = under(viewer, PRODUCERS);
    let edit = match what {
        Act::Undo | Act::Redo => return Vec::new(), // carried out above
        Act::Note => Edit::Note {
            at,
            text: "typed".to_owned(),
        },
        Act::TextBox => Edit::FreeText {
            from: on_the_screen(viewer, (PLACE.0 - 30.0, PLACE.1 - 20.0)),
            to: on_the_screen(viewer, (PLACE.0 + 30.0, PLACE.1 + 20.0)),
            colour: [0.0; 3],
        },
        Act::Highlight => {
            does(viewer, Command::Select(Selection::All));
            Edit::Markup {
                kind: pdf_model::view::Markup::Highlight,
                colour: [1.0, 1.0, 0.0],
            }
        }
        Act::FileOnThePage => attach(AttachHome::Page { at }),
        Act::FileInTheDocument => attach(AttachHome::Document),
        Act::Fill => Edit::SetField {
            field: "order".into(),
            value: viewer_core::Entered::Text("typed".to_owned()),
        },
        Act::Move => Edit::Move {
            annotation: ours.expect("a mark to move"),
            from: at,
            to,
        },
        Act::Resize => Edit::Resize {
            annotation: ours.expect("a mark to resize"),
            from: on_the_screen(viewer, (40.0, 60.0)),
            to: on_the_screen(viewer, (150.0, 130.0)),
        },
        Act::Delete => Edit::Delete {
            annotation: ours.expect("a mark to delete"),
        },
        Act::Retype => Edit::SetFreeText {
            annotation: ours.expect("a box to type into"),
            text: "retyped".to_owned(),
        },
        Act::Answer => Edit::Reply {
            to: ours.expect("a note to answer"),
            text: "answered".to_owned(),
        },
        Act::MoveTheirs => Edit::Move {
            annotation: theirs.expect("the producer's note"),
            from: on_the_screen(viewer, PRODUCERS),
            to: on_the_screen(viewer, (PRODUCERS.0 + BY.0, PRODUCERS.1 + BY.1)),
        },
        Act::DeleteTheirs => Edit::Delete {
            annotation: theirs.expect("the producer's note"),
        },
    };
    does(viewer, Command::Edit(edit))
}

/// The file a save makes: the update, or the copy a refused update offers.
fn saved(viewer: &mut Viewer) -> Result<Document, Vec<Event>> {
    let mut events = does(viewer, Command::Save);
    if events
        .iter()
        .any(|event| matches!(event, Event::FreshCopyOffered { .. }))
    {
        events = does(
            viewer,
            Command::SaveFreshCopy {
                document: DOCUMENT,
                protection: CopyProtection::Carried,
            },
        );
    }
    let made = events.iter().find_map(|event| match event {
        Event::Saved { bytes, .. } | Event::FreshCopy { bytes, .. } => Some(bytes.clone()),
        _ => None,
    });
    made.map(|bytes| Document::open(bytes).expect("what was saved opens"))
        .ok_or(events)
}

/// What a file states of a person's work.
#[derive(Debug, Clone, PartialEq, Default)]
struct Held {
    pages: usize,
    /// Each markup annotation of the last page: its subtype, its text and its rectangle.
    marks: Vec<(String, String, [i64; 4])>,
    /// Whether each answers another of the page.
    answers: usize,
    files: usize,
    field: Option<String>,
}

fn held(document: &Document) -> Held {
    let pages = pdf_model::Pages::new(document);
    let last = pages.get(pages.len() - 1).expect("a last page");
    let text = |object: Object| object.as_string().map(pdf_syntax::text_string);
    let mut held = Held {
        pages: pages.len(),
        ..Held::default()
    };
    let listed = document.get_key(&last.dict, "Annots");
    let listed = listed.as_array().unwrap_or_default();
    for entry in listed {
        let annotation = document.resolve(entry);
        let dict = annotation.as_dict().expect("§12.5.2: a dictionary");
        let subtype = document.get_key(dict, "Subtype");
        let subtype =
            String::from_utf8_lossy(subtype.as_name().expect("Table 166").as_bytes()).into_owned();
        if ["Widget", "Link", "Popup"].contains(&subtype.as_str()) {
            continue;
        }
        let rect = document.get_key(dict, "Rect");
        let corner = |at: usize| {
            let number = rect.as_array().and_then(|rect| rect[at].as_number());
            number.expect("Table 166: a rectangle").round() as i64
        };
        held.answers += usize::from(
            dict.get("IRT")
                .is_some_and(|to| listed.contains(to) && *to != Object::Null),
        );
        held.marks.push((
            subtype,
            text(document.get_key(dict, "Contents")).unwrap_or_default(),
            [corner(0), corner(1), corner(2), corner(3)],
        ));
    }
    held.marks.sort();
    let catalog = document.catalog().expect("a catalog");
    let names = document.get_key(&catalog, "Names");
    held.files = names
        .as_dict()
        .map(|names| document.get_key(names, "EmbeddedFiles"))
        .and_then(|tree| tree.as_dict().map(|tree| document.get_key(tree, "Names")))
        .and_then(|names| names.as_array().map(|names| names.len() / 2))
        .unwrap_or_default();
    let form = document.get_key(&catalog, "AcroForm");
    let fields = form.as_dict().map(|form| document.get_key(form, "Fields"));
    held.field = fields
        .as_ref()
        .and_then(Object::as_array)
        .and_then(|fields| document.resolve(&fields[0]).as_dict().cloned())
        .and_then(|field| text(document.get_key(&field, "V")));
    held
}

/// `acts` done on `page` of `file`, and what the saved file holds.
fn after(file: File, page: Page, acts: &[Act]) -> Result<Held, String> {
    let mut viewer = opened(file, page);
    for what in acts {
        let said = act(&mut viewer, *what);
        let said = notes(&said);
        if said.iter().any(|note| note.contains("nothing was")) {
            return Err(format!("{what:?} is refused: {said:?}"));
        }
    }
    saved(&mut viewer)
        .map(|document| held(&document))
        .map_err(|events| format!("no file: {events:?}"))
}

/// `base` with one mark more.
fn with(base: &Held, subtype: &str, contents: &str, rect: [i64; 4]) -> Held {
    let mut held = base.clone();
    held.marks
        .push((subtype.to_owned(), contents.to_owned(), rect));
    held.marks.sort();
    held
}

/// The one mark of `held` that `base` has not.
fn added(base: &Held, held: &Held) -> Option<(String, String, [i64; 4])> {
    let mut left = held.marks.clone();
    for mark in &base.marks {
        left.remove(left.iter().position(|one| one == mark)?);
    }
    <[_; 1]>::try_from(left).ok().map(|[one]| one)
}

/// Every act on one page of one file, and what of it the saved file does not hold.
fn shortfalls(file: File, page: Page) -> Vec<String> {
    let mut short = Vec::new();
    let mut unplaced = Vec::new();
    let mut check = |acts: &[Act], right: &dyn Fn(&Held) -> bool| {
        let got = after(file, page, acts);
        if !got.as_ref().is_ok_and(right) {
            short.push(format!("{file:?} {page:?} {acts:?}: {got:?}"));
        }
        // An undo takes the whole of it back, a redo brings it again, and the file says so.
        let (Ok(got), Ok(base)) = (got, after(file, page, &[])) else {
            return;
        };
        let undone = vec![Act::Undo; acts.len()];
        let back = after(file, page, &[acts, &undone].concat());
        if back.as_ref() != Ok(&base) {
            short.push(format!("{file:?} {page:?} {acts:?} undone: {back:?}"));
        }
        let redone = vec![Act::Redo; acts.len()];
        let again = after(file, page, &[acts, &undone, &redone].concat());
        if again.as_ref() != Ok(&got) {
            short.push(format!("{file:?} {page:?} {acts:?} redone: {again:?}"));
        }
    };
    let base = Held {
        pages: if page == Page::Own { 1 } else { 2 },
        marks: vec![("Text".to_owned(), "theirs".to_owned(), [10, 10, 30, 30])],
        ..Held::default()
    };
    check(&[], &|held| *held == base);

    let kinds = [
        (Act::Note, "Text", "typed"),
        (Act::TextBox, "FreeText", ""),
        (Act::FileOnThePage, "FileAttachment", ""),
    ];
    for (put, subtype, contents) in kinds {
        let at = after(file, page, &[put])
            .ok()
            .and_then(|held| added(&base, &held));
        let Some((_, _, at)) = at else {
            unplaced.push(format!("{file:?} {page:?} {put:?}: not in the file"));
            continue;
        };
        check(&[put], &|held| *held == with(&base, subtype, contents, at));
        let moved = [at[0] + 30, at[1] + 20, at[2] + 30, at[3] + 20];
        check(&[put, Act::Move], &|held| {
            *held == with(&base, subtype, contents, moved)
        });
        check(&[put, Act::Resize], &|held| {
            *held == with(&base, subtype, contents, [40, 60, 150, 130])
        });
        if put != Act::FileOnThePage {
            check(&[put, Act::Delete], &|held| *held == base);
        }
        if put == Act::TextBox {
            check(&[put, Act::Retype], &|held| {
                *held == with(&base, subtype, "retyped", at)
            });
        }
    }
    check(&[Act::Note, Act::Answer], &|held| {
        held.marks.len() == 3 && held.answers == 1
    });
    check(&[Act::Highlight], &|held| {
        added(&base, held).is_some_and(|(subtype, ..)| subtype == "Highlight")
    });
    check(&[Act::FileInTheDocument], &|held| {
        *held
            == Held {
                files: 1,
                ..base.clone()
            }
    });
    if page == Page::Own {
        check(&[Act::Fill], &|held| {
            held.field.as_deref() == Some("typed") && held.marks == base.marks
        });
    }
    // The producer's note of a page made of a template is the template's, and is asked about in
    // `a_mark_of_the_template_itself_is_refused_by_name`.
    if page != Page::Template {
        check(&[Act::MoveTheirs], &|held| {
            held.marks == [("Text".to_owned(), "theirs".to_owned(), [40, 30, 60, 50])]
        });
        check(&[Act::DeleteTheirs], &|held| held.marks.is_empty());
    }
    short.extend(unplaced);
    short
}

/// Every act, on every page of every file, a thread for each file.
#[test]
fn what_the_window_shows_is_in_the_file() {
    let short: Vec<String> = std::thread::scope(|scope| {
        let files = FILES.map(|file| {
            scope.spawn(move || {
                [Page::Own, Page::Template, Page::Imported]
                    .into_iter()
                    .flat_map(|page| shortfalls(file, page))
                    .collect::<Vec<_>>()
            })
        });
        files
            .into_iter()
            .flat_map(|file| file.join().expect("no act panics"))
            .collect()
    });
    assert!(
        short.is_empty(),
        "{} short of the window:\n{}",
        short.len(),
        short.join("\n")
    );
}

/// A page made of a template shows the template's own annotations, of which the save writes copies
/// (§12.7.8.3.3, ADR 6157). A change logged against one would be written onto the template, so it is
/// refused, and said (ADR 10337).
#[test]
fn a_mark_of_the_template_itself_is_refused_by_name() {
    for what in [Act::MoveTheirs, Act::DeleteTheirs] {
        let mut viewer = opened(File::Healthy, Page::Template);
        let said = notes(&act(&mut viewer, what));
        assert!(
            said.iter().any(|note| note.contains("a template's own")),
            "{what:?}: {said:?}"
        );
        let held = held(&saved(&mut viewer).expect("it is saved"));
        assert_eq!(held.marks.len(), 1, "{what:?}: {held:?}");
    }
}

/// §12.7.7 names a page of the tree in `/Pages`, and an import may add a page made of it. The new
/// page is the page as the window shows it: with no copy of a note the person deleted there, and
/// one of a moved note where it now is (ADR 10337).
#[test]
fn a_page_made_of_a_page_of_the_tree_is_as_the_person_left_it() {
    let theirs = |rect| vec![("Text".to_owned(), "theirs".to_owned(), rect)];
    for (what, marks) in [
        (Act::DeleteTheirs, Vec::new()),
        (Act::MoveTheirs, theirs([40, 30, 60, 50])),
    ] {
        let mut viewer = opened(File::Healthy, Page::Own);
        act(&mut viewer, what);
        supplied(
            &mut viewer,
            "/Pages [ << /Templates [ << /TRef << /Name (one) >> >> ] >> ]",
        );
        let held = held(&saved(&mut viewer).expect("it is saved"));
        assert_eq!((held.pages, held.marks), (2, marks), "{what:?}");
    }
}

/// Two pages made of one template are two pages: a mark is on the one it was put on.
#[test]
fn a_mark_is_on_the_one_of_two_pages_made_of_one_template() {
    let mut viewer = opened(File::Healthy, Page::Template);
    act(&mut viewer, Act::Note);
    does(&mut viewer, Command::GoTo(PageTarget::First));
    supplied(
        &mut viewer,
        "/Pages [ << /Templates [ << /TRef << /Name (stamp) >> >> ] >> ]",
    );
    does(&mut viewer, Command::GoTo(PageTarget::Last));
    assert_eq!(pages(&viewer), 3);
    let document = saved(&mut viewer).expect("it is saved");
    let pages = pdf_model::Pages::new(&document);
    let marks: Vec<usize> = (0..pages.len())
        .map(|index| {
            let page = pages.get(index).expect("a page");
            let listed = document.get_key(&page.dict, "Annots");
            listed.as_array().unwrap_or_default().len()
        })
        .collect();
    // The producer's three; the copy of the template's note, the note and its window; the copy.
    assert_eq!(marks, [3, 3, 1]);
}

/// §12.7.8.3.4's annotation names its page by number, and the page may be one the same file
/// adds. It is placed there, and an undo and a redo of the import bring back both.
#[test]
fn an_imported_annotation_is_on_the_page_imported_with_it() {
    let mut viewer = opened(File::Healthy, Page::Own);
    supplied(
        &mut viewer,
        "/Pages [ << /Templates [ << /TRef << /Name (stamp) >> >> ] >> ] \
         /Annots [ << /Type /Annot /Subtype /Square /Page 1 /Rect [50 50 90 90] >> ]",
    );
    let imported = held(&saved(&mut viewer).expect("it is saved"));
    assert_eq!(imported.pages, 2);
    assert!(
        imported
            .marks
            .iter()
            .any(|(subtype, ..)| subtype == "Square"),
        "{imported:?}"
    );
    does(&mut viewer, Command::GoTo(PageTarget::Last));
    act(&mut viewer, Act::Note);
    let noted = held(&saved(&mut viewer).expect("it is saved"));
    assert_eq!(noted.marks.len(), 3, "{noted:?}");
    act(&mut viewer, Act::Undo);
    assert_eq!(held(&saved(&mut viewer).expect("it is saved")), imported);
    act(&mut viewer, Act::Undo);
    assert_eq!(pages(&viewer), 1, "the page went with its import");
    act(&mut viewer, Act::Redo);
    act(&mut viewer, Act::Redo);
    assert_eq!(held(&saved(&mut viewer).expect("it is saved")), noted);
}

/// §7.7.3.2's `/Kids` name a node's children by reference. A page written into the array itself has no object an annotation could name or an update could replace, so nothing is
/// put on it, and that is said before the person has made it.
#[test]
fn a_page_that_is_no_object_takes_no_mark_and_says_so() {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>";
    let bytes = format!(
        "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [{page}] /Count 1 >>\nendobj\n\
         trailer\n<< /Size 3 /Root 1 0 R >>\n%%EOF\n"
    );
    for what in [Act::Note, Act::TextBox, Act::FileOnThePage] {
        let mut viewer = Viewer::new(400, 400, 1.0);
        does(
            &mut viewer,
            Command::Open {
                id: DOCUMENT,
                bytes: bytes.clone().into_bytes().into(),
                password: None,
                fragment: None,
            },
        );
        let events = act(&mut viewer, what);
        let said = notes(&events);
        assert!(
            said.iter().any(|note| note.contains("nothing was added")),
            "{what:?}: {said:?}"
        );
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Event::Dirty { dirty: true, .. })),
            "{what:?}: {events:?}"
        );
    }
}
