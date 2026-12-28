//! Every event list that carries a document's files stays inside one budget and says its cut.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "test code: every number is a small fixture's own count"
)]

use pdf_model::restriction::Operation;
use pdf_syntax::{Document, Limits, ObjectId};

use super::Allowance;
use crate::{
    Command, DocumentId, Event, PointerAction, RestrictionLevel, RestrictionPolicy,
    RestrictionScope, Viewer,
};

/// The one document these tests open.
const DOCUMENT: DocumentId = DocumentId(1);

/// How many bytes the one shared file of each test decodes to.
const SHARED: usize = 1024;

/// How many of them the budget holds.
const HELD: usize = 4;

/// How many entries name the shared file.
const NAMED: usize = 50;

/// A file of `objects`, numbered from 1, the first the catalog.
fn assembled(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{object}\nendobj\n", index + 1).bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for offset in offsets {
        out.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .bytes(),
    );
    out
}

/// References to the objects numbered `numbers`, as an array holds them.
fn references(numbers: impl Iterator<Item = usize>) -> String {
    let each: Vec<String> = numbers.map(|number| format!("{number} 0 R")).collect();
    each.join(" ")
}

/// One page whose `/Annots` are `annotations`, objects 6 on (what is no annotation among them is
/// passed by); object 4 is a file specification and
/// object 5 the embedded file of [`SHARED`] bytes behind it.
fn one_page(annotations: &[String]) -> Vec<u8> {
    let named = references(6..annotations.len() + 6);
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [{named}] >>"),
        "<< /Type /Filespec /F (clip.mp4) /UF (clip.mp4) /EF << /F 5 0 R >> >>".to_owned(),
        format!(
            "<< /Type /EmbeddedFile /Subtype /video#2Fmp4 /Length {SHARED} >>\nstream\n{}\n\
             endstream",
            "m".repeat(SHARED)
        ),
    ];
    objects.extend(annotations.iter().cloned());
    assembled(&objects)
}

/// A window that plays media itself, showing `bytes` under a stream budget of [`HELD`] files, and
/// every event since the page was on the screen.
fn shown(bytes: Vec<u8>) -> (Viewer, Vec<Event>) {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let policy = RestrictionPolicy::default().with(Operation::HandOverMedia, RestrictionLevel::Off);
    for command in [
        Command::Restrict(RestrictionScope::Window(policy)),
        Command::PlaysHere(true),
        Command::Open {
            id: DOCUMENT,
            bytes: bytes.clone().into(),
            password: None,
            fragment: None,
        },
    ] {
        viewer.handle(command).for_each(drop);
    }
    let limits = Limits {
        max_stream_len: SHARED * HELD,
        ..Limits::default()
    };
    let document = Document::open_with_limits(bytes, limits).expect("the test's own file");
    let open = viewer.documents.get_mut(&DOCUMENT).expect("it opened");
    open.allowance = Allowance::of(&document);
    open.document = std::sync::Arc::new(document);
    open.opened = std::sync::Arc::clone(&open.document);
    let events = [
        Command::ShowsVideoHere(true),
        Command::Resize {
            width: 420,
            height: 400,
            scale: 1.0,
        },
    ]
    .into_iter()
    .flat_map(|command| viewer.handle(command).collect::<Vec<_>>())
    .collect();
    (viewer, events)
}

/// Every event of one press and release in the middle of the page.
fn clicked(viewer: &mut Viewer) -> Vec<Event> {
    [PointerAction::Pressed, PointerAction::Released]
        .into_iter()
        .flat_map(|action| {
            viewer
                .handle(Command::Pointer {
                    at: (200.0, 200.0),
                    action,
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The decoded bytes a list of events carries, file by file.
fn carried(events: &[Event]) -> Vec<usize> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Extracted { bytes, .. }
            | Event::Media {
                media: crate::Media::Embedded { bytes, .. },
                ..
            } => Some(bytes.len()),
            Event::Poster { movie, .. } => Some(movie.len()),
            _ => None,
        })
        .collect()
}

/// The sentences that say files were kept back.
fn cuts(events: &[Event]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Reported { notes, .. } => Some(notes),
            _ => None,
        })
        .flatten()
        .map(String::as_str)
        .filter(|note| note.contains("not handed over"))
        .collect()
}

/// Asserts that `events` carry [`HELD`] files of [`NAMED`] and one sentence counting the rest.
fn one_budget(events: &[Event], files: &str) {
    one_budget_after(events, 0, files);
}

/// Asserts that `events` carry [`HELD`] files, the first `before` of them outside the list of
/// [`NAMED`], and one sentence counting those of the list left out.
fn one_budget_after(events: &[Event], before: usize, files: &str) {
    assert_eq!(carried(events), [SHARED; HELD]);
    let cut = cuts(events);
    assert_eq!(cut.len(), 1, "one sentence: {cut:?}");
    let count = format!("{} of the {NAMED} {files} ", NAMED + before - HELD);
    assert!(cut[0].starts_with(&count), "{}", cut[0]);
    assert!(cut[0].contains(&format!("at most {} byte(s)", SHARED * HELD)));
}

/// ISO 32000-2 §14.13.9 lets an annotation dictionary carry `/AF`, an array of file
/// specifications, and this program hands every one over at a click. Fifty files are one click, so
/// they share one budget; the next click has its own.
#[test]
fn one_click_hands_over_one_budget_of_associated_files() {
    let first = 7;
    let associated = references((0..NAMED).map(|index| first + 2 * index));
    let mut objects = vec![format!(
        "<< /Type /Annot /Subtype /Square /Rect [0 0 100 100] /AF [{associated}] >>"
    )];
    for index in 0..NAMED {
        objects.push(format!(
            "<< /Type /Filespec /UF (file{index}) /EF << /F {} 0 R >> >>",
            first + 2 * index + 1
        ));
        objects.push(format!(
            "<< /Type /EmbeddedFile /Length {SHARED} >>\nstream\n{}\nendstream",
            "a".repeat(SHARED)
        ));
    }
    let (mut viewer, _) = shown(one_page(&objects));
    for _ in 0..2 {
        let events = clicked(&mut viewer);
        one_budget(&events, "embedded files asked for");
    }
}

/// ISO 32000-2 §7.11.4.2's related files array pairs names with embedded file streams, and nothing
/// in the clause stops every pair from naming one stream. The file asked for and the files related
/// to it are one click, so they share one budget: the file, and as many of the fifty as it leaves
/// room for.
#[test]
fn one_click_hands_over_one_budget_of_related_files() {
    let pairs: Vec<String> = (0..NAMED)
        .map(|index| format!("(related{index}) 8 0 R"))
        .collect();
    let (mut viewer, _) = shown(one_page(&[
        "<< /Type /Annot /Subtype /Square /Rect [0 0 100 100] /AF [7 0 R] >>".to_owned(),
        "<< /Type /Filespec /F (whole) /UF (whole) /EF << /F 8 0 R >> /RF << /F 9 0 R >> >>"
            .to_owned(),
        format!(
            "<< /Type /EmbeddedFile /Length {SHARED} >>\nstream\n{}\nendstream",
            "r".repeat(SHARED)
        ),
        format!("[{}]", pairs.join(" ")),
    ]));
    for _ in 0..2 {
        let events = clicked(&mut viewer);
        one_budget_after(
            &events,
            1,
            "files related to the embedded file \"whole\" (§7.11.4.2)",
        );
    }
}

/// ISO 32000-2 §12.6.2: an action's `/Next` is "the next action or sequence of actions that shall
/// be performed after the action represented by this dictionary", so one press may play one clip
/// any number of times, and its events are one list.
#[test]
fn a_chain_of_actions_plays_one_budget_of_clips() {
    let play = "<< /S /Movie /T (intro) >> ".repeat(NAMED - 1);
    let (mut viewer, _) = shown(one_page(&[
        "<< /Type /Annot /Subtype /Movie /Rect [0 0 50 50] /T (intro) /Movie << /F 4 0 R >> >>"
            .to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [50 50 100 100] \
             /A << /S /Movie /T (intro) /Next [{play}] >> >>"
        ),
    ]));
    let events: Vec<Event> = viewer
        .handle(Command::Activate(ObjectId::new(7, 0)))
        .collect();
    one_budget(&events, "media clips");
}

/// ISO 32000-2 §13.4, Table 306's `/Poster` `true`: the poster "shall be retrieved from the movie
/// file", with no click at all. A page of fifty such annotations over one movie raises one budget
/// of them, and the next time the page is settled the ones kept back are raised.
#[test]
fn a_page_raises_one_budget_of_posters_and_the_rest_later() {
    let movies: Vec<String> = (0..NAMED)
        .map(|_| {
            "<< /Type /Annot /Subtype /Movie /Rect [0 0 50 50] \
             /Movie << /F 4 0 R /Poster true >> >>"
                .to_owned()
        })
        .collect();
    let (mut viewer, events) = shown(one_page(&movies));
    one_budget(&events, "movie posters");
    let again: Vec<Event> = viewer.handle(Command::ShowsVideoHere(true)).collect();
    assert_eq!(carried(&again), [SHARED; HELD], "the next ones");
}

/// ISO 32000-2 §12.5.1 orders "the annotations on a page" and this viewer's Tab goes on to the next
/// page that has a stop (ADR 9440). Over a long document whose only field is on its first page the
/// search is one walk of the page tree and not one from the root for every page: a flat tree of *n*
/// leaves costs a page asked for by index as many visits as its index (ADR 9606).
#[test]
fn a_tab_at_a_pages_edge_walks_the_page_tree_once() {
    const PAGES: usize = 2000;
    let kids = references(4..PAGES + 4);
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [3 0 R] >> >>".to_owned(),
        format!("<< /Type /Pages /Count {PAGES} /MediaBox [0 0 100 100] /Kids [{kids}] >>"),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (only) /Rect [0 0 50 50] /P 4 0 R >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /Annots [3 0 R] >>".to_owned(),
    ];
    objects.resize(PAGES + 3, "<< /Type /Page /Parent 2 0 R >>".to_owned());
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: assembled(&objects).into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let mut tab = |step| {
        viewer.handle(Command::Focused(step)).for_each(drop);
        let open = &viewer.documents[&DOCUMENT];
        let visited = pdf_model::Pages::new(&open.document).nodes_visited();
        (open.focus, open.page_index, visited)
    };
    let only = Some(ObjectId::new(3, 0));
    let (first, _, before) = tab(crate::FocusMove::Next);
    assert_eq!(first, only);
    for step in [crate::FocusMove::Next, crate::FocusMove::Previous] {
        let (focus, page, _) = tab(step);
        assert_eq!((focus, page), (only, 0), "the document's one stop again");
    }
    let (.., after) = tab(crate::FocusMove::Next);
    // Three presses, each its page, its neighbour's lookup and one whole walk. The neighbour of
    // the first page backwards is the last one, which is itself a walk of the flat array.
    let visits = after - before;
    assert!(
        visits <= 3 * 5 * PAGES,
        "{visits} nodes visited over {PAGES} pages"
    );
}

/// ISO 32000-2 Table 355's `/Pg` names a page object, and a selected page's is known from the page
/// that was read back. So copying from the last page of a long flat page tree looks for none from the
/// tree's root, where each page of a selection over many was found so (ADR 10603).
#[test]
fn copying_in_reading_order_looks_for_no_page_from_the_root() {
    const PAGES: usize = 2000;
    let last = PAGES + 7;
    let kids = references(8..=last);
    let content = "BT /F1 12 Tf 10 50 Td /P << /MCID 0 >> BDC (word) Tj EMC ET";
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /MarkInfo << /Marked true >> /StructTreeRoot 3 0 R >>"
            .to_owned(),
        format!("<< /Type /Pages /Count {PAGES} /MediaBox [0 0 100 100] /Kids [{kids}] >>"),
        "<< /Type /StructTreeRoot /K 4 0 R /ParentTree 5 0 R >>".to_owned(),
        format!("<< /Type /StructElem /S /P /P 3 0 R /Pg {last} 0 R /K 0 >>"),
        "<< /Nums [0 [4 0 R]] >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
    ];
    objects.resize(last - 1, "<< /Type /Page /Parent 2 0 R >>".to_owned());
    objects.push(
        "<< /Type /Page /Parent 2 0 R /StructParents 0 /Contents 7 0 R \
         /Resources << /Font << /F1 6 0 R >> >> >>"
            .to_owned(),
    );
    let mut viewer = Viewer::new(400, 400, 1.0);
    for command in [
        Command::Open {
            id: DOCUMENT,
            bytes: assembled(&objects).into(),
            password: None,
            fragment: None,
        },
        Command::GoTo(crate::PageTarget::Last),
        Command::Select(crate::Selection::All),
    ] {
        viewer.handle(command).for_each(drop);
    }
    let visited = |viewer: &Viewer| {
        pdf_model::Pages::new(&viewer.documents[&DOCUMENT].document).nodes_visited()
    };
    let before = visited(&viewer);
    let answer = viewer.query(crate::Query::LogicalSelection);
    assert!(
        matches!(&answer, crate::Answer::LogicalSelection(text) if text == "word"),
        "{answer:?}"
    );
    assert_eq!(visited(&viewer), before);
}
