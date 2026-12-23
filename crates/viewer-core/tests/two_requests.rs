//! Two files wanted for one purpose are two requests, and an answer reaches the one it is to
//! (ADR 9838).
//!
//! ISO 32000-2 §12.6.3's Table 200 gives a page an `/O` performed when it is opened and §7.7.2's
//! Table 29 gives the document an `/OpenAction`, so a file whose two import form data asks for both
//! before a host can have answered for either. §12.7.6.4 says of each that performing it imports
//! the data of the file it names.

#![expect(
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;

use viewer_core::{Answer, Command, DocumentId, Event, Purpose, Query, QuestionNumber, Viewer};

const TAB: DocumentId = DocumentId(1);

/// Who imports `a.fdf` and then `b.fdf`.
#[derive(Clone, Copy)]
enum By {
    /// The document's open action, and the page's `/O`.
    TwoTriggers,
    /// The document's open action, and the `/Next` of §12.6.2 after it.
    OneSequence,
}

/// One page with the fields `one` and `two`, whose opening asks for both files.
fn asks_twice(by: By) -> Vec<u8> {
    let (next, on_page) = match by {
        By::TwoTriggers => ("", "/AA << /O << /S /ImportData /F (b.fdf) >> >>"),
        By::OneSequence => ("/Next << /S /ImportData /F (b.fdf) >>", ""),
    };
    let objects = [
        format!(
            "<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /ImportData /F (a.fdf) {next} >> \
             /AcroForm << /Fields [4 0 R 5 0 R] /DA (/Helv 12 Tf 0 g) >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << >> \
             /Annots [4 0 R 5 0 R] {on_page} >>"
        ),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (one) /Rect [20 20 220 50] /F 4 >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (two) /Rect [20 60 220 90] /F 4 >>".to_owned(),
    ];
    assembled(&objects)
}

/// `objects`, numbered from 1, as a file.
fn assembled(objects: &[String]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index.saturating_add(1));
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// An FDF file giving `field` the value `value`.
fn data(field: &str, value: &str) -> Vec<u8> {
    format!(
        "%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [<< /T ({field}) /V ({value}) >>] >> >>\nendobj\n\
         trailer\n<< /Root 1 0 R >>\n%%EOF\n"
    )
    .into_bytes()
}

/// The document opened, and the number of the question about each file.
fn opened(by: By) -> (Viewer, QuestionNumber, QuestionNumber) {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let wanted: Vec<(String, QuestionNumber)> = viewer
        .handle(Command::Open {
            id: TAB,
            bytes: asks_twice(by).into(),
            password: None,
            fragment: None,
        })
        .filter_map(|event| match event {
            Event::NeedsFile {
                document: TAB,
                purpose: Purpose::ImportData,
                name,
                number,
                ..
            } => Some((name, number)),
            _ => None,
        })
        .collect();
    let [(first, a), (second, b)] = wanted.as_slice() else {
        panic!("each file is asked for once: {wanted:?}");
    };
    assert_eq!((first.as_str(), second.as_str()), ("a.fdf", "b.fdf"));
    let (a, b) = (*a, *b);
    (viewer, a, b)
}

fn supply(bytes: Option<Vec<u8>>) -> Command {
    Command::SupplyFor {
        document: TAB,
        purpose: Purpose::ImportData,
        bytes,
    }
}

fn answer(question: QuestionNumber, bytes: Option<Vec<u8>>) -> Command {
    Command::InAnswerTo {
        question,
        answer: Box::new(supply(bytes)),
    }
}

/// Every sentence `command` was answered with.
fn notes(viewer: &mut Viewer, command: Command) -> Vec<String> {
    viewer
        .handle(command)
        .filter_map(|event| match event {
            Event::Reported { notes, .. } => Some(notes),
            _ => None,
        })
        .flatten()
        .collect()
}

/// What the field called `name` holds.
fn value(viewer: &Viewer, name: &str) -> Option<String> {
    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("a form answers its fields");
    };
    fields
        .into_iter()
        .find(|field| field.name.qualified == name)
        .and_then(|field| field.value)
        .map(|value| value.text)
        .filter(|text| !text.is_empty())
}

#[test]
fn both_files_are_read_in_the_order_they_were_asked_for() {
    for by in [By::TwoTriggers, By::OneSequence] {
        both_are_read(by);
    }
}

fn both_are_read(by: By) {
    let (mut viewer, _, _) = opened(by);
    viewer
        .handle(supply(Some(data("one", "first"))))
        .for_each(drop);
    viewer
        .handle(supply(Some(data("two", "second"))))
        .for_each(drop);
    assert_eq!(value(&viewer, "one").as_deref(), Some("first"));
    assert_eq!(value(&viewer, "two").as_deref(), Some("second"));
}

#[test]
fn a_decline_names_the_file_it_declines_and_leaves_the_other_waiting() {
    let (mut viewer, a, b) = opened(By::TwoTriggers);
    let said = notes(&mut viewer, answer(a, None));
    assert!(
        said.iter().any(|note| note.contains("a.fdf"))
            && !said.iter().any(|note| note.contains("b.fdf")),
        "{said:?}"
    );
    viewer
        .handle(answer(b, Some(data("two", "second"))))
        .for_each(drop);
    assert_eq!(value(&viewer, "one"), None);
    assert_eq!(value(&viewer, "two").as_deref(), Some("second"));
}

/// Two dialogs may be answered in either order: the bytes are read as the file their question named,
/// which the sentence about them says.
#[test]
fn the_second_may_be_answered_first() {
    let (mut viewer, a, b) = opened(By::TwoTriggers);
    let said = notes(&mut viewer, answer(b, Some(data("two", "second"))));
    assert!(said.iter().any(|note| note.contains("b.fdf")), "{said:?}");
    let said = notes(&mut viewer, answer(a, Some(data("one", "first"))));
    assert!(said.iter().any(|note| note.contains("a.fdf")), "{said:?}");
    assert_eq!(value(&viewer, "one").as_deref(), Some("first"));
    assert_eq!(value(&viewer, "two").as_deref(), Some("second"));
}

/// Data a host fetched itself is the answer to the import of the name it gives, and to no other.
#[test]
fn fetched_data_leaves_the_other_import_waiting() {
    let (mut viewer, _, b) = opened(By::TwoTriggers);
    viewer
        .handle(Command::Respond {
            document: TAB,
            answers: viewer_core::Answered::Import,
            source: "a.fdf".to_owned(),
            format: pdf_model::action::DataFormat::Fdf,
            bytes: data("one", "first"),
        })
        .for_each(drop);
    viewer
        .handle(answer(b, Some(data("two", "second"))))
        .for_each(drop);
    assert_eq!(value(&viewer, "one").as_deref(), Some("first"));
    assert_eq!(value(&viewer, "two").as_deref(), Some("second"));
}

/// Two imports whose templates' pages are in two other files (ISO 32000-2 §12.7.8, Table 253's
/// `/F`): those are asked for one at a time, so the second import's waits behind the first's rather
/// than asking for the first's again, and what answers the question is the file it named.
#[test]
fn a_second_import_waits_behind_the_page_the_first_asks_for() {
    let templates = |file: &str| {
        format!(
            "%FDF-1.2\n1 0 obj\n<< /FDF << /Pages [<< /Templates [<< /TRef << /Name (stamp) \
             /F ({file}) >> >>] >>] >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n"
        )
        .into_bytes()
    };
    let library = assembled(
        &[
            "<< /Type /Catalog /Pages 2 0 R /Names << /Templates << /Names [(stamp) 4 0 R] >> >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << >> >>",
            "<< /Type /Template /MediaBox [0 0 100 100] /Resources << >> >>",
        ]
        .map(ToOwned::to_owned),
    );
    let pages = |viewer: &mut Viewer, command: Command| -> Vec<(String, QuestionNumber)> {
        viewer
            .handle(command)
            .filter_map(|event| match event {
                Event::NeedsFile {
                    purpose: Purpose::NamedPage,
                    name,
                    number,
                    ..
                } => Some((name, number)),
                _ => None,
            })
            .collect()
    };
    let page = |number: QuestionNumber| {
        Command::SupplyFor {
            document: TAB,
            purpose: Purpose::NamedPage,
            bytes: Some(library.clone()),
        }
        .in_answer_to(number)
    };
    let (mut viewer, a, b) = opened(By::TwoTriggers);
    let asked = pages(&mut viewer, answer(a, Some(templates("first.pdf"))));
    let [(name, first)] = asked.as_slice() else {
        panic!("the first import's page is asked for: {asked:?}");
    };
    assert_eq!(name, "first.pdf");
    let asked = pages(&mut viewer, answer(b, Some(templates("second.pdf"))));
    assert_eq!(asked, [], "one at a time");
    let asked = pages(&mut viewer, page(*first));
    let [(name, second)] = asked.as_slice() else {
        panic!("the second import's page is asked for next: {asked:?}");
    };
    assert_eq!(name, "second.pdf");
    assert_eq!(pages(&mut viewer, page(*second)), []);
    assert!(
        matches!(viewer.query(Query::PageCount), Answer::Count(3)),
        "each file gave its page"
    );
}

/// A document behind the one in front is asked nothing about (ADR 9742), so every other file an
/// import of its names is declined, each by name and not the first alone.
#[test]
fn a_document_behind_declines_every_file_its_import_names() {
    let (mut viewer, a, _) = opened(By::TwoTriggers);
    viewer
        .handle(Command::Open {
            id: DocumentId(2),
            bytes: asks_twice(By::TwoTriggers).into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let template =
        |file: &str| format!("<< /Templates [<< /TRef << /Name (stamp) /F ({file}) >> >>] >>");
    let pages = format!(
        "%FDF-1.2\n1 0 obj\n<< /FDF << /Pages [{} {}] >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n\
         %%EOF\n",
        template("first.pdf"),
        template("second.pdf")
    );
    let events: Vec<Event> = viewer.handle(answer(a, Some(pages.into_bytes()))).collect();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::NeedsFile { .. })),
        "{events:?}"
    );
    let said = format!("{events:?}");
    for file in ["first.pdf", "second.pdf"] {
        let declined = format!("the page stamp is in {file}, which was not supplied");
        assert!(said.contains(&declined), "{said}");
    }
}
