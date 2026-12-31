//! What a list of finds is read from: every page's words, how strictly they are searched, and which
//! pages cannot be (ISO 32000-2 §9.10.2, §O.2.2; ADRs 11479 to 11481).

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;

use viewer_core::{
    Answer, Command, DocumentId, Edit, Event, Find, FindDirection, Matching, Query, Unsearched,
    Viewer, WordsReader,
};

const ID: DocumentId = DocumentId(1);

/// A document of these contents, a page each. `/F` is Helvetica, `/N` a font of drawings whose one
/// name is in no list §9.10.2 names, with no `/ToUnicode`, and `/P` a picture.
fn file(contents: &[&str]) -> Vec<u8> {
    let first = 9_usize;
    let kids: Vec<String> = (0..contents.len())
        .map(|at| format!("{} 0 R", first + 2 * at))
        .collect();
    let kids = kids.join(" ");
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Kids [{kids}] /Count {} >>",
            contents.len()
        ),
        "<< /Font << /F 4 0 R /N 5 0 R >> /XObject << /P 8 0 R >> >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] /FontMatrix [0.001 0 0 0.001 0 0] \
         /CharProcs << /quorra1 6 0 R >> /Encoding << /Type /Encoding /Differences [1 /quorra1] >> \
         /FirstChar 1 /LastChar 1 /Widths [600] >>"
            .to_owned(),
        "<< /Length 37 >>\nstream\n600 0 0 0 500 700 d1 0 0 500 700 re f\nendstream".to_owned(),
        "null".to_owned(),
        "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace \
         /DeviceGray /Length 1 >>\nstream\n0\nendstream"
            .to_owned(),
    ];
    for (at, content) in contents.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents {} 0 R /Resources 3 0 R >>",
            first + 2 * at + 1
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
    }
    let mut file = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(file.len());
        write!(file, "{} 0 obj\n{object}\nendobj\n", index + 1).expect("a string takes it");
    }
    let (table, size) = (file.len(), objects.len() + 1);
    write!(file, "xref\n0 {size}\n0000000000 65535 f \n").expect("the same");
    for offset in offsets {
        writeln!(file, "{offset:010} 00000 n ").expect("the same");
    }
    write!(
        file,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
    )
    .expect("the same");
    file.into_bytes()
}

fn does(viewer: &mut Viewer, command: Command) -> Vec<Event> {
    viewer.handle(command).collect()
}

fn opened(contents: &[&str]) -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    does(
        &mut viewer,
        Command::Open {
            id: ID,
            bytes: file(contents).into(),
            password: None,
            fragment: None,
        },
    );
    viewer
}

fn reader(viewer: &Viewer) -> WordsReader {
    viewer.words().expect("a document is open")
}

/// Lines from the top of the page down.
fn lines(of: &[&str]) -> String {
    let mut content = String::from("BT /F 12 Tf 16 TL 40 360 Td");
    for line in of {
        write!(content, " ({line}) Tj T*").expect("a string takes it");
    }
    content + " ET"
}

/// The number, the marks on the page and the search through the document are one rule: what a person
/// asked for holds in all of them.
#[test]
fn a_place_found_beside_the_window_is_one_the_window_finds() {
    let page = lines(&["The theme of the", "end is THE end"]);
    let mut viewer = opened(&[&page]);
    for (whole_words, same_capitals, many) in [
        (false, false, 4),
        (true, false, 3),
        (false, true, 2),
        (true, true, 1),
    ] {
        let matching = Matching {
            whole_words,
            same_capitals,
        };
        viewer.match_as(matching);
        let places = reader(&viewer)
            .read(0)
            .expect("page one")
            .find("the", matching);
        assert_eq!(places.len(), many, "{matching:?}");
        let Answer::Found(marked) = viewer.query(Query::Find("the")) else {
            panic!("the page is read");
        };
        assert_eq!(marked.len(), many, "{matching:?}");
        does(&mut viewer, Command::Select(viewer_core::Selection::None));
        for place in &places {
            let events = does(
                &mut viewer,
                Command::Find(Find::Start {
                    needle: "the".to_owned(),
                    direction: FindDirection::Forward,
                }),
            );
            assert!(
                events.iter().any(|event| matches!(
                    event,
                    Event::Searched { found: Some(found), .. } if found.range == *place
                )),
                "{matching:?} {place:?}: {events:?}"
            );
            assert_eq!(viewer.selected_words(ID), Some((0, *place)));
        }
    }
}

/// A row of the list pressed: its page is in front and its words are the selected ones.
#[test]
fn a_find_of_the_list_is_shown_and_selected() {
    let mut viewer = opened(&["", &lines(&["one word", "another word"])]);
    let page = reader(&viewer).read(1).expect("page two");
    let place = page.find("word", Matching::default())[1];
    let events = does(
        &mut viewer,
        Command::Find(Find::Show {
            page: 1,
            range: place,
        }),
    );
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::Searched { found: Some(found), remaining: 0, .. }
                if (found.page, found.range) == (1, place)
        )),
        "a search that ran is over, and what is found is this: {events:?}"
    );
    assert_eq!(viewer.selected_words(ID), Some((1, place)));
    let Answer::Selected(selected) = viewer.query(Query::Selection) else {
        panic!("something is selected");
    };
    assert_eq!(selected.text, "word");
    does(
        &mut viewer,
        Command::Find(Find::Show {
            page: 7,
            range: (0, 1),
        }),
    );
    assert_eq!(viewer.selected_words(ID), Some((1, place)), "no such page");
}

/// A page that is a picture, one whose letters have no names, and those that hide nothing: an empty
/// one, one with a picture beside its words, and one with a single mark that has no name.
#[test]
fn a_page_that_cannot_be_searched_says_why() {
    let picture = "q 300 0 0 300 50 50 cm /P Do Q";
    let nameless = "BT /N 20 Tf 40 300 Td <010101> Tj ET";
    let words = lines(&["words"]);
    let viewer = opened(&[
        picture,
        nameless,
        "",
        &format!("{picture} {words}"),
        &format!("BT /N 20 Tf 40 300 Td <01> Tj ET {words}"),
    ]);
    let reader = reader(&viewer);
    let unsearched: Vec<_> = (0..5)
        .map(|page| reader.read(page).expect("a page").unsearched())
        .collect();
    assert_eq!(
        unsearched,
        [
            Some(Unsearched::OnlyPictures),
            Some(Unsearched::NamelessLetters),
            None,
            None,
            None
        ]
    );
    assert!(reader.read(5).is_none());
    reader.stop().cancel();
    assert!(reader.read(0).is_none(), "nobody waits for it");
}

/// The words round a find are cut between words, their line ends are spaces, and the page's edges cut
/// nothing.
#[test]
fn a_find_stands_among_its_words() {
    let long = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen";
    let viewer = opened(&[&lines(&[long, "needle", long, long])]);
    let page = reader(&viewer).read(0).expect("page one");
    let at = |needle| page.around(page.find(needle, Matching::default())[0]);
    let around = at("needle");
    assert_eq!(around.found, "needle");
    assert_eq!(
        around.before,
        "\u{2026}ten eleven twelve thirteen fourteen "
    );
    assert_eq!(
        around.after,
        " one two three four five six seven eight nine ten eleven twelve thirteen\u{2026}"
    );
    let first = at("one");
    assert_eq!((first.before.as_str(), first.found.as_str()), ("", "one"));
}

/// An edit elsewhere leaves a page as it was read; one of the page itself does not.
#[test]
fn only_a_page_that_moved_is_read_again() {
    let mut viewer = opened(&[&lines(&["one"]), &lines(&["two"])]);
    let earlier = reader(&viewer);
    let (one, two) = (earlier.read(0).expect("one"), earlier.read(1).expect("two"));
    let before = viewer.words_count(ID);
    assert!(!reader(&viewer).has_moved(&earlier, &one));
    does(&mut viewer, Command::Select(viewer_core::Selection::All));
    does(
        &mut viewer,
        Command::Edit(Edit::Markup {
            kind: pdf_model::view::Markup::Highlight,
            colour: [1.0, 1.0, 0.0],
        }),
    );
    let now = reader(&viewer);
    assert_ne!(viewer.words_count(ID), before);
    assert!(now.has_moved(&earlier, &one));
    assert!(!now.has_moved(&earlier, &two));
}
