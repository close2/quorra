//! The outline panel, drawn and clicked with no window at all.
//!
//! `viewer-ui`'s panel is chrome and chrome has no gate — the corpus interprets page one, the
//! oracle rasterises pages it is handed, and neither of them opens a viewer. So the two things
//! that can silently go wrong here are checked directly: that the panel **draws ink where it
//! says it does**, by rasterising it with the same `render-cpu` the oracle is built on, and that
//! a click lands on the row a person aimed at, by asking the same function the window asks.
//!
//! Trap 1's rule applies to an interface as much as to a page: a display list holding the right
//! commands can still draw nothing.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing, and a pixel index over a raster this file sized itself \
              cannot overflow"
)]

use pdf_model::destination::{Destination, Target, View};
use pdf_model::outline::{Item, Outline};
use pdf_render::{Rasterizer as _, TargetSpec, Transform};
use pdf_syntax::ObjectId;
use render_cpu::CpuRasterizer;
use viewer_core::Layer;
use viewer_ui::chrome::{About, Chrome, Content, Hit, Sidebar, Step, Style, Tab};

/// A window this test pretends to have: wide enough for the panel, tall enough for the rows.
const WIDTH: u32 = 400;
/// How tall the pretend window is.
const HEIGHT: u32 = 300;

/// An item with a destination naming an object, which is §12.3.2.2's first form.
fn item(title: &str, page: u32, children: Vec<Item>) -> Item {
    Item {
        // The item's own object. `page + 100` keeps it distinct from the page it points at, so
        // a test that confused the two would fail rather than pass by coincidence.
        id: ObjectId::new(page + 100, 0),
        title: title.to_owned(),
        title_languages: Vec::new(),
        destination: Some(Destination {
            target: Target::Object(ObjectId::new(page, 0)),
            view: View::Fit,
        }),
        open: true,
        italic: false,
        bold: false,
        colour: [0.0, 0.0, 0.0],
        children,
    }
}

/// A sidebar showing nothing but this outline, which is what the outline tests need.
fn only(outline: &Outline) -> Content<'_> {
    Content {
        outline,
        layers: &[],
        attachments: &[],
        external_files: &[],
        articles: &[],
        collection: None,
        information: &NOTHING,
        metadata: None,
        page_count: 0,
        pages: None,
        changes: &[],
    }
}

/// A document that states no §14.3.3 information, which most of them do.
static NOTHING: std::sync::LazyLock<pdf_model::metadata::Information> =
    std::sync::LazyLock::new(pdf_model::metadata::Information::default);

/// Two levels, so that indentation, disclosure and identity all have something to act on.
fn outline() -> Outline {
    Outline {
        items: vec![
            item("Chapter one", 10, vec![item("Section 1.1", 11, Vec::new())]),
            item("Chapter two", 20, Vec::new()),
        ],
        stated_count: None,
        language: None,
    }
}

/// How many pixels of the panel are darker than its background, within a band of rows.
///
/// The background is a light grey (240 of 255) and the hover highlight is 219, so "ink" is
/// anything under 180 — which counts black text and the 107 a dimmed row is set in, and counts
/// neither background. Counting rather than comparing to a golden image: a golden would pin the
/// shape of Liberation Sans, and what is being checked is that glyphs reached the raster at all.
fn ink(panel: &pdf_render::DisplayList, rows: std::ops::Range<u32>) -> usize {
    ink_within(panel, rows, 0..WIDTH)
}

/// [`ink`], counted only inside a range of columns.
fn ink_within(
    panel: &pdf_render::DisplayList,
    rows: std::ops::Range<u32>,
    columns: std::ops::Range<u32>,
) -> usize {
    let raster = CpuRasterizer::new()
        .rasterize(
            panel,
            TargetSpec {
                width: WIDTH,
                height: HEIGHT,
                transform: Transform::IDENTITY,
            },
        )
        .expect("the panel is paths and nothing else");
    let mut dark = 0;
    for y in rows {
        for x in columns.clone() {
            let at = ((y * WIDTH + x) * 4) as usize;
            if raster.data.get(at).is_some_and(|red| *red < 180) {
                dark += 1;
            }
        }
    }
    dark
}

/// The panel draws its heading and its rows, and a hidden panel draws nothing.
/// The middle of one tab in the strip, in logical pixels.
///
/// `chrome`'s `PANEL_WIDTH` divided by the number of tabs, which is what `Sidebar::draw` does —
/// written out here rather than exported, because a test that computed the position with the
/// code under test would follow it into any mistake. **Update the divisor when a tab is added**:
/// two tests failed the day §12.3.4's arrived, on a hard-coded 100.0 that had meant "the second
/// of four" and came to mean "the second of five", and three failed the day §12.4.3's did.
fn tab(index: usize) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "one of six tabs")]
    let middle = (index as f32 + 0.5) / 6.0;
    300.0 * middle
}

#[test]
fn the_panel_puts_ink_on_the_rows_it_lists() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let outline = outline();
    let mut panel = Sidebar::default();

    let hidden = panel.draw(&chrome, only(&outline), HEIGHT, 1.0);
    assert_eq!(ink(&hidden, 0..HEIGHT), 0, "a hidden panel draws nothing");

    panel.toggle();
    let shown = panel.draw(&chrome, only(&outline), HEIGHT, 1.0);
    // The heading sits above the separator and the first row below it; both must have glyphs,
    // because a panel that drew its background and no text would pass any command count.
    assert!(ink(&shown, 0..26) > 40, "the heading has no glyphs");
    assert!(ink(&shown, 26..46) > 40, "the first row has no glyphs");
    assert!(
        ink(&shown, 90..HEIGHT) == 0,
        "three rows, and nothing drawn below them"
    );
}

/// A title §9.6.2.2's fourteen cannot set draws a box per character rather than nothing.
///
/// `doc/todo/27`: the popup window says how many characters it could not set (ADR 0191), and so
/// does every other string this host draws from a document — an outline title, a layer name, an
/// `/Info` value — or a Japanese document's outline would be a panel of empty rows. Trap 5 one
/// clause over: a person shown an empty row has been told the document states nothing there.
#[test]
fn a_title_this_interfaces_font_cannot_set_draws_a_box_for_each_character() {
    // The compiled-in faces alone: with the machine's behind them (ADR 1382) these five characters
    // would be drawn wherever a face on this machine states them, and the box is what every
    // machine draws without one.
    let chrome = Chrome::compiled_in_only().expect("§9.6.2.2's fourteen are compiled in");
    let title = "多边形批注";
    let outline = Outline {
        items: vec![item(title, 10, Vec::new())],
        stated_count: None,
        language: None,
    };
    let mut panel = Sidebar::default();
    panel.toggle();
    let shown = panel.draw(&chrome, only(&outline), HEIGHT, 1.0);
    assert!(
        ink(&shown, 26..46) > 40,
        "five characters with no code drew nothing at all"
    );

    // And the boxes are measured as they are drawn, which is what elision and the popup's title
    // bar depend on: five of them at 0.6 em each, at the panel's 12 logical pixels.
    let width = chrome.width(title, 12.0, Style::default());
    assert!(
        (width - 5.0 * 0.6 * 12.0).abs() < 0.01,
        "a placeholder that is drawn and not measured: {width}"
    );
    assert_eq!(
        chrome.without_a_code(title, Style::default()),
        5,
        "and the count a caller says out loud is unchanged"
    );
}

/// A title no *encoding* of the interface's face can name, which the face itself states anyway.
///
/// The other half of `doc/todo/27` and the whole of ADR 0326. §9.6.5's encoding is 256 codes wide
/// and the compiled-in Helvetica states 668 characters, so a panel that asked for a code got a box
/// for every accented Latin letter, every Greek letter and every Cyrillic letter in a document's
/// own text — 41 of the 54 corpus documents whose panels lost anything lost only these.
///
/// Three assertions, because each fails for a different wrong fix: nothing is counted as missing,
/// nothing is *drawn* as a box (the panel's only even-odd fill is one), and the row is measured
/// with the face's own advances rather than with the placeholder's one width.
#[test]
fn a_title_no_encoding_can_name_is_set_from_the_face_rather_than_boxed() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let title = "Résumé — Пример";
    let outline = Outline {
        items: vec![item(title, 10, Vec::new())],
        stated_count: None,
        language: None,
    };
    let mut panel = Sidebar::default();
    panel.toggle();
    let shown = panel.draw(&chrome, only(&outline), HEIGHT, 1.0);
    assert!(ink(&shown, 26..46) > 40, "the row drew nothing at all");
    assert_eq!(
        chrome.without_a_code(title, Style::default()),
        0,
        "a character the face states is not a character the interface is short of"
    );

    let boxes = shown
        .commands()
        .iter()
        .filter(|command| {
            matches!(
                command,
                pdf_render::Command::Fill {
                    fill_rule: pdf_render::FillRule::EvenOdd,
                    ..
                }
            )
        })
        .count();
    assert_eq!(boxes, 0, "{boxes} placeholder boxes on a row of words");

    // The face's own advances, asked of `pdf-font` directly rather than of the panel: a row
    // measured at 0.6 em a character is a row of placeholders whatever it draws.
    let face = pdf_font::LoadedFont::standard("Helvetica").expect("the same face the panel uses");
    let expected: f32 = title
        .chars()
        .map(|character| {
            face.code_for(character).map_or_else(
                || {
                    face.character_glyph(character)
                        .expect("the face states this character")
                        .advance
                },
                |code| face.advance(code),
            )
        })
        .sum::<f32>()
        * 12.0;
    let width = chrome.width(title, 12.0, Style::default());
    assert!(
        (width - expected).abs() < 0.01,
        "the row measures {width} where the face states {expected}"
    );
}

/// A click follows a destination, a click on the triangle discloses, and neither does the other.
#[test]
fn a_click_lands_on_the_row_it_was_aimed_at() {
    let outline = outline();
    let mut panel = Sidebar::default();
    assert_eq!(
        panel.click((10.0, 40.0), only(&outline), 1.0),
        None,
        "a hidden panel owns no clicks"
    );
    panel.toggle();

    // Outside it: the page's, and the panel says so by answering nothing.
    assert_eq!(panel.click((300.0, 40.0), only(&outline), 1.0), None);
    // In the tab strip: the first of three tabs, which is the one already showing. Answered
    // rather than passed on — a click falling through would start a text selection on a page
    // nobody can see.
    assert_eq!(
        panel.click((tab(0), 8.0), only(&outline), 1.0),
        Some(Hit::Redraw)
    );

    // The first row's title. §12.3.3 asks for the *item* to be activated rather than for its
    // destination to be followed, because the same sentence covers `/A`.
    assert_eq!(
        panel.click((80.0, 36.0), only(&outline), 1.0),
        Some(Hit::Activate(outline.items[0].id))
    );

    // The first row's disclosure triangle, which is the left fourteen pixels.
    assert_eq!(
        panel.click((6.0, 36.0), only(&outline), 1.0),
        Some(Hit::Redraw),
        "the triangle discloses rather than navigating"
    );
}

/// Closing a subtree hides it, and does **not** renumber what is below it.
///
/// The identities are what a toggle is keyed by, and the trap is numbering them by *visible*
/// row: close the first chapter and the second would inherit the first's identity, so the next
/// click would toggle the wrong thing. They are numbered in pre-order over every item instead,
/// and this is what says so.
#[test]
fn closing_a_subtree_does_not_renumber_the_items_below_it() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let outline = outline();
    let mut panel = Sidebar::default();
    panel.toggle();

    let three_rows = ink(&panel.draw(&chrome, only(&outline), HEIGHT, 1.0), 26..90);
    assert_eq!(
        panel.click((6.0, 36.0), only(&outline), 1.0),
        Some(Hit::Redraw),
        "chapter one closes"
    );
    // The frame round the row the keyboard is on is ink of its own.
    panel.leave_the_keyboard();
    let two_rows = ink(&panel.draw(&chrome, only(&outline), HEIGHT, 1.0), 26..90);
    assert!(
        two_rows < three_rows,
        "the closed subtree is still being drawn: {two_rows} against {three_rows}"
    );

    // Chapter two is now the second visible row, and clicking *it* must reach chapter two
    // rather than the section that was hidden.
    assert_eq!(
        panel.click((80.0, 56.0), only(&outline), 1.0),
        Some(Hit::Activate(outline.items[1].id)),
        "the row below a closed subtree is chapter two"
    );

    assert_eq!(
        panel.click((6.0, 36.0), only(&outline), 1.0),
        Some(Hit::Redraw),
        "chapter one opens again"
    );
    panel.leave_the_keyboard();
    assert_eq!(
        ink(&panel.draw(&chrome, only(&outline), HEIGHT, 1.0), 26..90),
        three_rows,
        "reopening restores exactly what closing hid"
    );
}

/// A title longer than the panel is cut with an ellipsis rather than drawn over the page.
#[test]
fn a_long_title_is_elided_to_the_width_available() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let long = "Annex Q (normative) Method for determining something at very great length";
    let mut panel = Sidebar::default();
    panel.toggle();
    let outline = Outline {
        items: vec![item(long, 10, Vec::new())],
        stated_count: None,
        language: None,
    };
    let list = panel.draw(&chrome, only(&outline), HEIGHT, 1.0);
    // The whole title is wider than the panel, so something must have been dropped — and what
    // is drawn must stay inside it. Measured through the same function that laid it out.
    assert!(
        chrome.width(long, 12.0, Style::default()) > 300.0,
        "the fixture is not long enough to elide"
    );
    assert!(ink(&list, 26..46) > 40, "the row has glyphs");
    assert_eq!(
        ink(&list, 26..46),
        ink_within(&list, 26..46, 0..300),
        "a glyph was drawn outside the panel"
    );
}

/// §8.11's layer tab: a switch throws, a locked one does not, and a heading is not a layer.
///
/// The locked case is the clause speaking, not a preference. §8.11.4.3 on Table 99's `/Locked`:
/// "[t]he state of a locked group cannot be changed through the user interface of an interactive
/// PDF processor." So the switch is *drawn* — a person is entitled to see the state — and
/// clicking it produces nothing.
#[test]
fn a_layer_switch_throws_unless_the_document_locked_it() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let layers = vec![
        Layer::Collection {
            label: Some("Plans".to_owned()),
            languages: Vec::new(),
            children: vec![Layer::Group {
                group: ObjectId::new(30, 0),
                name: Some("Walls".to_owned()),
                languages: Vec::new(),
                on: true,
                locked: false,
            }],
        },
        Layer::Group {
            group: ObjectId::new(31, 0),
            name: Some("Watermark".to_owned()),
            languages: Vec::new(),
            on: false,
            locked: true,
        },
    ];
    let outline = Outline::default();
    let content = Content {
        outline: &outline,
        layers: &layers,
        attachments: &[],
        external_files: &[],
        articles: &[],
        collection: None,
        information: &NOTHING,
        metadata: None,
        page_count: 0,
        pages: None,
        changes: &[],
    };
    let mut panel = Sidebar::default();
    panel.toggle();
    // The Layers tab, third of five.
    assert_eq!(
        panel.click((tab(2), 8.0), content, 1.0),
        Some(Hit::Redraw),
        "the Layers tab"
    );

    // Row 0 is the collection's heading; its left edge acts on nothing.
    assert_eq!(panel.click((6.0, 36.0), content, 1.0), Some(Hit::Nothing));
    // Row 1 is the group inside it, indented one level, so its switch is further right.
    assert_eq!(
        panel.click((20.0, 56.0), content, 1.0),
        Some(Hit::SetGroup {
            group: ObjectId::new(30, 0),
            on: false,
        }),
        "an unlocked switch offers the opposite of what is on"
    );
    // Row 2 is the locked group at depth zero.
    assert_eq!(
        panel.click((6.0, 76.0), content, 1.0),
        Some(Hit::Nothing),
        "§8.11.4.3 forbids changing a locked group from the interface"
    );

    // And all three rows are drawn, which is the other half: refusing the click must not mean
    // hiding the state.
    let list = panel.draw(&chrome, content, HEIGHT, 1.0);
    for (row, band) in [(0, 26..46), (1, 46..66), (2, 66..86)] {
        assert!(ink(&list, band) > 20, "row {row} is blank");
    }
}

/// §7.11.4's file tab lists what the document embeds, and says so when it embeds nothing.
///
/// An empty list and a list this program failed to fill look identical on a screen, and only one
/// of them is a fact about the file — so the empty case is a sentence rather than blank space,
/// and this checks there is ink either way.
#[test]
fn the_file_tab_names_what_is_embedded_and_says_when_nothing_is() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let outline = Outline::default();
    let empty = Content {
        outline: &outline,
        layers: &[],
        attachments: &[],
        external_files: &[],
        articles: &[],
        collection: None,
        information: &NOTHING,
        metadata: None,
        page_count: 0,
        pages: None,
        changes: &[],
    };
    let mut panel = Sidebar::default();
    panel.toggle();
    assert_eq!(
        panel.click((tab(3), 8.0), empty, 1.0),
        Some(Hit::Redraw),
        "the Files tab"
    );
    assert!(
        ink(&panel.draw(&chrome, empty, HEIGHT, 1.0), 26..46) > 40,
        "an empty list must say it is empty"
    );

    // A document that does embed one: the row carries the file's name and a click asks for the
    // bytes.
    let Some(bytes) = corpus_bytes("attachment.pdf") else {
        println!("skipped: the doc/pdf.js submodule is not checked out");
        return;
    };
    let document = pdf_syntax::Document::open(bytes).expect("a corpus document");
    let files = pdf_model::attachment::attachments(&document);
    assert!(!files.is_empty(), "the fixture embeds a file");
    let listed = Content {
        outline: &outline,
        layers: &[],
        attachments: &files,
        external_files: &[],
        articles: &[],
        collection: None,
        information: &NOTHING,
        metadata: None,
        page_count: 0,
        pages: None,
        changes: &[],
    };
    assert!(ink(&panel.draw(&chrome, listed, HEIGHT, 1.0), 26..46) > 40);
    // The row's click is §7.11.4 from a person's side: the bytes are inside the document, and
    // the key is the one the `/EmbeddedFiles` tree filed them under.
    assert_eq!(
        panel.click((80.0, 36.0), listed, 1.0),
        Some(Hit::Extract(files[0].name.clone()))
    );
}

/// §14.13.2's external form is a row of the same tab, drawn, and a click on it takes nothing out.
///
/// > The file specification for an associated file represents either a file external to the PDF
/// > file or an embedded file stream (see 7.11.4, "Embedded file streams") within the PDF file.
///
/// The owner's row (`doc/questions/A45`) "carries no save action at all": the document holds no
/// bytes to extract, so the row is drawn and the click is [`Hit::Nothing`] (ADR 2799). And a tab
/// whose only file is outside the document is not empty, so the row is where the empty sentence
/// would have been and a click there is still not an extraction.
#[test]
fn a_file_outside_the_document_is_drawn_in_the_file_tab_and_takes_nothing_out() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let outline = Outline::default();
    let external = [pdf_model::attachment::ExternalAssociatedFile {
        name: "survey.csv".to_owned(),
        relationship: pdf_model::attachment::Relationship::Data,
    }];
    let content = Content {
        outline: &outline,
        layers: &[],
        attachments: &[],
        external_files: &external,
        articles: &[],
        collection: None,
        information: &NOTHING,
        metadata: None,
        page_count: 0,
        pages: None,
        changes: &[],
    };
    let mut panel = Sidebar::default();
    panel.toggle();
    assert_eq!(
        panel.click((tab(3), 8.0), content, 1.0),
        Some(Hit::Redraw),
        "the Files tab"
    );
    let listed = ink(&panel.draw(&chrome, content, HEIGHT, 1.0), 26..46);
    assert!(listed > 40, "the file outside the document is a row");
    let empty = Content {
        external_files: &[],
        ..content
    };
    assert_ne!(
        listed,
        ink(&panel.draw(&chrome, empty, HEIGHT, 1.0), 26..46),
        "the row is the file's, not the sentence an empty tab says"
    );
    assert_eq!(
        panel.click((80.0, 36.0), content, 1.0),
        Some(Hit::Nothing),
        "no save action at all: the document holds no bytes of it"
    );
}

/// §12.3.5's collection: the same files, in folders, with the schema's columns.
///
/// > If this dictionary is present in a PDF document, the interactive PDF processor shall present
/// > the document as a portable collection.
///
/// The files tab *becomes* that presentation where a document states one, rather than a seventh
/// tab: it is the same files, and §12.3.5.2's folder tree is how a collection says they are
/// arranged. **Not one of the 974 corpus documents states a `/Collection`**, so the fixture is
/// written here — trap 8's converse again.
#[test]
fn a_collection_puts_its_files_in_folders_with_the_schemas_columns() {
    use pdf_model::collection::{Collection, Field, FieldKind, Folder, Item};
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let outline = Outline::default();

    let schema = [
        (
            "FN".to_owned(),
            Field {
                kind: FieldKind::FileName,
                name: "File".to_owned(),
                order: Some(1),
                visible: true,
                editable: false,
            },
        ),
        (
            "SZ".to_owned(),
            Field {
                kind: FieldKind::Size,
                name: "Bytes".to_owned(),
                order: Some(2),
                visible: true,
                editable: false,
            },
        ),
        // A field the schema hides is a field the panel does not draw: Table 155's `/V` is "[t]he
        // initial visibility of the field", and a hidden column with a value is the case that
        // separates "read the schema" from "read the item".
        (
            "HD".to_owned(),
            Field {
                kind: FieldKind::Description,
                name: "Hidden".to_owned(),
                order: Some(3),
                visible: false,
                editable: false,
            },
        ),
    ]
    .into_iter()
    .collect();

    let collection = Collection {
        schema,
        folders: Some(Folder {
            id: 3,
            name: "Chapters".to_owned(),
            description: Some("the parts of it".to_owned()),
            item: Item::default(),
            has_thumbnail: false,
            children: Vec::new(),
        }),
        ..Collection::default()
    };
    // Two files: one whose key names folder 3 and one whose key names no folder at all, which
    // §12.3.5.2 puts in the root.
    let files = vec![
        attachment("<3>report.pdf", 4096),
        attachment("readme.txt", 12),
    ];
    let content = Content {
        attachments: &files,
        collection: Some(viewer_ui::chrome::Presentation {
            collection: &collection,
            initial: &pdf_model::collection::Initial::Container,
            order: &[],
            previews: &viewer_host::panel::Previews::new(),
        }),
        ..only(&outline)
    };
    let mut panel = Sidebar::default();
    panel.toggle();
    assert_eq!(panel.click((tab(3), 8.0), content, 1.0), Some(Hit::Redraw));

    // Three rows: the rootless file, the folder, and the file inside it.
    let list = panel.draw(&chrome, content, HEIGHT, 1.0);
    for rows in [26..46, 46..66, 66..86] {
        assert!(ink(&list, rows.clone()) > 40, "row {rows:?} is drawn");
    }
    // The click still extracts, by the *tree's* key — which is what carries the folder number.
    assert_eq!(
        panel.click((80.0, 36.0), content, 1.0),
        Some(Hit::Extract("readme.txt".to_owned())),
        "the rootless file is first, above the folders"
    );
    assert_eq!(
        panel.click((80.0, 56.0), content, 1.0),
        Some(Hit::Nothing),
        "a folder has no bytes to take out, so its row acts through its children"
    );
    assert_eq!(
        panel.click((80.0, 76.0), content, 1.0),
        Some(Hit::Extract("<3>report.pdf".to_owned()))
    );

    // And with no collection the same files are a flat list, which is the case every corpus
    // document is in.
    let flat = Content {
        collection: None,
        ..content
    };
    assert_eq!(
        panel.click((80.0, 36.0), flat, 1.0),
        Some(Hit::Extract("<3>report.pdf".to_owned())),
        "a flat list is the /EmbeddedFiles tree's own order"
    );
}

/// §12.3.5.2: no embedded file falls out of the panel, however oddly its key is written.
///
/// Two sentences of the clause say so (ADR 0711): "[i]f no folder structure is specified,
/// interactive PDF processors should show all files in the collection in a flat list", and "[w]hen
/// folders are used, all files in the `EmbeddedFiles` name tree … shall be treated as members of
/// the folder structure by an interactive PDF processor". A key naming a folder the document never
/// wrote contradicts "[t]he value shall correspond to a folder ID" — the producer's requirement —
/// and the clause states no remedy, so the root is the choice made here.
///
/// A panel drawing fewer files than the document embeds looks exactly like a document that embeds
/// fewer files, which is why this is a defect rather than a presentation question.
#[test]
fn no_embedded_file_is_lost_because_its_key_names_a_folder_that_is_not_there() {
    use pdf_model::collection::{Collection, Folder, Initial, Item};

    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let outline = Outline::default();
    let files = vec![
        attachment("<3>report.pdf", 4096),
        attachment("readme.txt", 12),
    ];
    let both = |collection: &Collection| {
        let content = Content {
            outline: &outline,
            layers: &[],
            attachments: &files,
            external_files: &[],
            articles: &[],
            collection: Some(viewer_ui::chrome::Presentation {
                collection,
                initial: &Initial::Container,
                order: &[],
                previews: &viewer_host::panel::Previews::new(),
            }),
            information: &NOTHING,
            metadata: None,
            page_count: 0,
            pages: None,
            changes: &[],
        };
        let mut panel = Sidebar::default();
        panel.toggle();
        assert_eq!(panel.click((tab(3), 8.0), content, 1.0), Some(Hit::Redraw));
        // Every row this panel draws that a click takes a file out of, in the order it draws them.
        let mut taken = Vec::new();
        let mut row = 36.0;
        while row < f64::from(HEIGHT) {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a row's midpoint in the panel"
            )]
            if let Some(Hit::Extract(name)) = panel.click((80.0, row as f32), content, 1.0) {
                taken.push(name);
            }
            row += 20.0;
        }
        // And the rows are drawn rather than merely counted, which is trap 1 one panel over.
        assert!(ink(&panel.draw(&chrome, content, HEIGHT, 1.0), 26..46) > 40);
        taken.sort();
        taken
    };
    let expected = ["<3>report.pdf".to_owned(), "readme.txt".to_owned()];

    // No `/Folders`: a flat list of all of them, which is the clause's own `should`.
    assert_eq!(both(&Collection::default()), expected);

    // A `/Folders` stating folder 9 only, while a key names folder 3.
    let elsewhere = Collection {
        folders: Some(Folder {
            id: 9,
            name: "Chapters".to_owned(),
            description: None,
            item: Item::default(),
            has_thumbnail: false,
            children: Vec::new(),
        }),
        ..Collection::default()
    };
    assert_eq!(both(&elsewhere), expected);
}

/// §12.3.5.1's `/D`: the row of the initial document is set apart, and an empty tree says so.
///
/// ISO 32000-2 Table 153's `/D` determines "the document that shall be initially presented in the
/// user interface", with three fallbacks stated as `shall`s. The clause states no *appearance*
/// for any of it, so bold is this program's choice — what the test can check is that the four
/// outcomes reach the panel and that only one of them marks a row.
#[test]
fn a_collections_initial_document_is_the_row_set_in_bold() {
    use pdf_model::collection::{Collection, Initial};
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let outline = Outline::default();
    let collection = Collection::default();
    let files = vec![attachment("readme.txt", 12), attachment("report.pdf", 4096)];

    let drawn = |initial: &Initial| {
        let content = Content {
            outline: &outline,
            layers: &[],
            attachments: &files,
            external_files: &[],
            articles: &[],
            collection: Some(viewer_ui::chrome::Presentation {
                collection: &collection,
                initial,
                order: &[],
                previews: &viewer_host::panel::Previews::new(),
            }),
            information: &NOTHING,
            metadata: None,
            page_count: 0,
            pages: None,
            changes: &[],
        };
        let mut panel = Sidebar::default();
        panel.toggle();
        assert_eq!(panel.click((tab(3), 8.0), content, 1.0), Some(Hit::Redraw));
        panel.draw(&chrome, content, HEIGHT, 1.0)
    };

    // The container is what is already on the screen, so no row is marked — the baseline every
    // other case is compared against.
    let plain = drawn(&Initial::Container);
    let (first, second) = (26..46, 46..66);
    let (plain_first, plain_second) = (ink(&plain, first.clone()), ink(&plain, second.clone()));
    assert!(
        plain_first > 40 && plain_second > 40,
        "both files are drawn"
    );

    // "the interactive PDF processor shall select the first item from the list of files to
    // display in its user interface" — which is the first row, and not the second.
    let first_file = drawn(&Initial::FirstFile);
    assert!(
        ink(&first_file, first.clone()) > plain_first,
        "the first row is set apart"
    );
    assert_eq!(
        ink(&first_file, second.clone()),
        plain_second,
        "and the second row is not"
    );

    // A `/D` the tree holds names one row wherever it sits in the list.
    let named = drawn(&Initial::Embedded("report.pdf".to_owned()));
    assert_eq!(
        ink(&named, first.clone()),
        plain_first,
        "the file /D did not name is left alone"
    );
    assert!(
        ink(&named, second.clone()) > plain_second,
        "and the one it named is set apart"
    );

    // "if no files exist in the name tree, the interactive PDF processor shall display an empty
    // preview window" — a sentence rather than a blank panel, which is this file's own habit for
    // a list that is empty because the document said so.
    let empty = Content {
        outline: &outline,
        layers: &[],
        attachments: &[],
        external_files: &[],
        articles: &[],
        collection: Some(viewer_ui::chrome::Presentation {
            collection: &collection,
            initial: &Initial::Empty,
            order: &[],
            previews: &viewer_host::panel::Previews::new(),
        }),
        information: &NOTHING,
        metadata: None,
        page_count: 0,
        pages: None,
        changes: &[],
    };
    let mut panel = Sidebar::default();
    panel.toggle();
    assert_eq!(panel.click((tab(3), 8.0), empty, 1.0), Some(Hit::Redraw));
    let list = panel.draw(&chrome, empty, HEIGHT, 1.0);
    assert!(ink(&list, first) > 40, "the empty tree is said out loud");
}

/// One embedded file, as `Query::Attachments` answers with it.
fn attachment(name: &str, size: i64) -> pdf_model::attachment::Attachment {
    pdf_model::attachment::Attachment {
        name: name.to_owned(),
        file_name: Some(name.rsplit('>').next().unwrap_or(name).to_owned()),
        description: Some("a description the schema hides".to_owned()),
        media_type: None,
        size: Some(size),
        created: None,
        modified: None,
        checksum: None,
        relationship: pdf_model::attachment::Relationship::default(),
        stream: std::sync::Arc::new(pdf_syntax::Stream {
            dict: pdf_syntax::Dictionary::new(),
            data: pdf_syntax::SharedBytes::from(&b""[..]),
            decryption_failed: false,
        }),
        thumbnail: None,
        payload: None,
        related: None,
    }
}

/// §12.4.3's threads, listed and followed — the sixth tab.
///
/// The clause states the structure and makes the *way in* a permission: "[i]nteractive PDF
/// processors may provide navigation facilities to allow the user to follow a thread from one bead
/// to the next". So the panel is this host's answer to that permission, and what it owes is a row
/// per thread and a click that means follow it.
///
/// **Not one of the 974 corpus documents states an article thread**, which is why the fixture is
/// written here: trap 8's converse, and the same position §12.7.4.3's comb and password fixtures
/// are in.
#[test]
fn the_read_tab_lists_a_thread_and_a_click_follows_it() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let outline = Outline::default();
    let empty = Content {
        outline: &outline,
        layers: &[],
        attachments: &[],
        external_files: &[],
        articles: &[],
        collection: None,
        information: &NOTHING,
        metadata: None,
        page_count: 0,
        pages: None,
        changes: &[],
    };
    let mut panel = Sidebar::default();
    panel.toggle();
    assert_eq!(
        panel.click((tab(4), 8.0), empty, 1.0),
        Some(Hit::Redraw),
        "the Read tab"
    );
    assert!(
        ink(&panel.draw(&chrome, empty, HEIGHT, 1.0), 26..46) > 40,
        "an empty list must say it is empty"
    );

    let threads = vec![
        pdf_model::article::Thread {
            id: ObjectId::new(7, 0),
            title: Some("The leading story".to_owned()),
            beads: vec![bead(11), bead(12), bead(13)],
        },
        // A thread with no `/I` is still a thread: Table 158 makes the information dictionary
        // optional, so the row falls back to the clause's own noun and the array's order.
        pdf_model::article::Thread {
            id: ObjectId::new(8, 0),
            title: None,
            beads: vec![bead(14)],
        },
    ];
    let listed = Content {
        outline: &outline,
        layers: &[],
        attachments: &[],
        external_files: &[],
        articles: &threads,
        collection: None,
        information: &NOTHING,
        metadata: None,
        page_count: 0,
        pages: None,
        changes: &[],
    };
    assert!(
        ink(&panel.draw(&chrome, listed, HEIGHT, 1.0), 26..46) > 40,
        "the first thread's title is drawn"
    );
    assert!(
        ink(&panel.draw(&chrome, listed, HEIGHT, 1.0), 46..66) > 40,
        "and the untitled one below it is a row too"
    );
    // The same message §12.3.3's outline sends: the object, not a destination. What activating a
    // thread means is the *document*'s to decide, and `viewer_core::interact` composes §12.6.4.7's
    // own thread action out of it.
    assert_eq!(
        panel.click((80.0, 36.0), listed, 1.0),
        Some(Hit::Activate(ObjectId::new(7, 0)))
    );
    assert_eq!(
        panel.click((80.0, 56.0), listed, 1.0),
        Some(Hit::Activate(ObjectId::new(8, 0)))
    );
}

/// A bead with an object number and nothing else the panel reads.
fn bead(number: u32) -> pdf_model::article::Bead {
    pdf_model::article::Bead {
        id: ObjectId::new(number, 0),
        page: None,
        rect: None,
    }
}

/// A corpus document's bytes, or `None` when the submodule is not checked out.
fn corpus_bytes(name: &str) -> Option<Vec<u8>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs")
        .join(name);
    std::fs::read(path).ok()
}

/// The About card draws `/NOTICE` verbatim, in a face whose columns line up, and scrolls.
///
/// Both licences covering the compiled-in standard 14 fonts require a *binary* distribution to
/// reproduce their notices; `--licences` prints them and `tests/notices.rs` checks the file's
/// content, so what is left to check here is that the card **shows** it — a licence obligation
/// with a surface nobody can read would be worse than the flag alone.
///
/// The fixed pitch is checked rather than assumed: §9.6.2.2's Courier advances every code 600
/// thousandths of an em, and a proportional face would turn the notice's aligned columns into
/// ragged prose.
#[test]
fn the_about_card_shows_the_notice_and_scrolls_it() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    assert!(
        (chrome.mono_advance(10.0) - 6.0).abs() < 0.01,
        "the notice's face is not fixed at 600 thousandths: {}",
        chrome.mono_advance(10.0)
    );

    let notice = include_str!("../../../NOTICE");
    let mut about = About::default();
    let hidden = about.draw(&chrome, notice, WIDTH, HEIGHT, 1.0);
    assert_eq!(ink(&hidden, 0..HEIGHT), 0, "a hidden card draws nothing");

    about.toggle();
    let shown = about.draw(&chrome, notice, WIDTH, HEIGHT, 1.0);
    let top = ink(&shown, 30..120);
    assert!(top > 200, "the card's first lines have no glyphs: {top}");

    // Scrolling moves the text and nothing else: the same band of the card shows different ink
    // afterwards. A card that ignored the scroll would give the identical count.
    about.scroll(400.0, notice.lines().count(), HEIGHT, 1.0);
    let scrolled = about.draw(&chrome, notice, WIDTH, HEIGHT, 1.0);
    assert_ne!(ink(&scrolled, 30..120), top, "the notice did not move");

    // And it cannot be scrolled past its own end: this window is 300 pixels tall and the notice
    // is 123 lines, so the clamp is what stops the card going blank.
    about.scroll(1_000_000.0, notice.lines().count(), HEIGHT, 1.0);
    let far = about.draw(&chrome, notice, WIDTH, HEIGHT, 1.0);
    assert!(
        ink(&far, 30..120) > 200,
        "scrolled past the end and the card is empty"
    );
}

/// §14.3.3's tab shows what the document says about itself, in both places it says it.
///
/// Table 349's every text entry carries a NOTE pointing at an XMP counterpart and §12.2's
/// `/DisplayDocTitle` names `dc:title` outright, so a document with a metadata stream may be saying
/// something else about itself than the dictionary does. **The panel shows both rather than naming
/// the second** (ADR 0186), and the two are kept apart on the screen for the reason the standard
/// keeps them apart: nothing ranks them except §12.2, and only for the title.
#[test]
fn the_document_tab_shows_table_349_and_the_xmp_beside_it() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let outline = Outline::default();
    let information = pdf_model::metadata::Information {
        title: Some("Annual report".to_owned()),
        producer: Some("An exporter".to_owned()),
        created: Some("D:20140314124211+01'00'".to_owned()),
        ..pdf_model::metadata::Information::default()
    };
    let stated = Content {
        outline: &outline,
        layers: &[],
        attachments: &[],
        external_files: &[],
        articles: &[],
        collection: None,
        information: &information,
        metadata: None,
        page_count: 0,
        pages: None,
        changes: &[],
    };
    let mut panel = Sidebar::default();
    panel.toggle();
    // The fourth of four tabs.
    assert_eq!(
        panel.click((tab(5), 8.0), stated, 1.0),
        Some(Hit::Redraw),
        "the About tab"
    );
    // Four fields to type in, whether they say something or not; who made it and when; and what is
    // known besides.
    for (row, band) in (0..7).map(|row: u32| (row, 26 + 20 * row..46 + 20 * row)) {
        assert!(
            ink(&panel.draw(&chrome, stated, HEIGHT, 1.0), band) > 20,
            "row {row}"
        );
    }
    assert_eq!(
        ink(&panel.draw(&chrome, stated, HEIGHT, 1.0), 166..186),
        0,
        "an eighth row with nothing to say"
    );

    let packet = pdf_model::xmp::Xmp::parse(
        br#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
              <rdf:Description rdf:about="" xmlns:pdf="http://ns.adobe.com/pdf/1.3/"
                               pdf:Producer="Another exporter"/></rdf:RDF>"#,
    );
    let with_xmp = Content {
        metadata: Some(&packet),
        page_count: 0,
        pages: None,
        changes: &[],
        ..stated
    };
    assert!(
        ink(&panel.draw(&chrome, with_xmp, HEIGHT, 1.0), 86..126) > 40,
        "a document carrying XMP must have it shown, under its own heading"
    );

    // A stream this reader refused is a different sentence, and it is about us rather than
    // about the document — so it is drawn where a document that stated nothing draws nothing.
    let refused: Result<pdf_model::xmp::Xmp, _> = pdf_model::xmp::Xmp::parse(b"<a></b>");
    assert!(refused.is_err(), "the fixture is unbalanced XML");
    let broken = Content {
        metadata: Some(&refused),
        page_count: 0,
        pages: None,
        changes: &[],
        ..stated
    };
    assert!(
        ink(&panel.draw(&chrome, broken, HEIGHT, 1.0), 146..166) > 40,
        "a stream that would not read must say so"
    );

    // A document that states nothing says so, rather than showing an empty list.
    let silent = Content {
        information: &NOTHING,
        metadata: None,
        page_count: 0,
        pages: None,
        changes: &[],
        ..stated
    };
    assert!(ink(&panel.draw(&chrome, silent, HEIGHT, 1.0), 26..46) > 40);
}

/// §12.3.4's tab draws the miniature the page states, and a click on it shows that page.
///
/// > A PDF document may contain thumbnail images representing the contents of its pages in
/// > miniature form.
///
/// The clause states no size for one, no placement and no list — those are this program's, and
/// what the assertion pins is that the *image* reaches the display list rather than only its
/// label: the ink is counted inside the picture box, above the row's own line of text, and a
/// page with no `/Thumb` is still a row because §12.3.4's NOTE says thumbnails "are not
/// required, and can be included for some pages and not for others".
#[test]
fn the_pages_tab_draws_a_thumbnail_and_a_click_goes_to_its_page() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let outline = Outline::default();
    // A four-sample chequer stands in for a page's miniature: what is under test is that an
    // image reaches the list at all, and a fixture whose samples are known makes the ink exact.
    let image = pdf_render::Image {
        width: 2,
        height: 2,
        data: std::sync::Arc::new(vec![
            0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255,
        ]),
        interpolate: false,
        // §12.3.4's thumbnail, whose alpha is the rectangle it covers (ADR 1022).
        sample_alpha: pdf_render::SampleAlpha::Shape,
        layout: pdf_render::SampleLayout::Rgba,
    };
    // **The panel is fetched a row at a time** (ADR 0564), so what a fixture supplies is what a
    // host has *already* fetched — `viewer_host::Miniatures`, filled for the rows it is about to
    // draw. `page_count` is the document's and is what decides how many rows there are; a row
    // nobody has fetched still draws its number.
    let mut pages: viewer_host::Miniatures<pdf_render::Image> = viewer_host::Miniatures::new();
    drop(pages.row(0, || viewer_host::Held {
        label: "i".to_owned(),
        picture: Some(image),
    }));
    drop(pages.row(1, || viewer_host::Held {
        label: "ii".to_owned(),
        picture: None,
    }));
    let content = Content {
        outline: &outline,
        layers: &[],
        attachments: &[],
        external_files: &[],
        articles: &[],
        collection: None,
        information: &NOTHING,
        metadata: None,
        page_count: 2,
        pages: Some(&pages),
        changes: &[],
    };
    let mut panel = Sidebar::default();
    panel.toggle();
    assert_eq!(
        panel.click((tab(1), 8.0), content, 1.0),
        Some(Hit::Redraw),
        "the Pages tab"
    );

    // The first row is seven row heights tall — the picture, then its label on the last line —
    // so the miniature is in the rows above that line and the second page's row is below it.
    let drawn = panel.draw(&chrome, content, HEIGHT, 1.0);
    assert!(
        ink(&drawn, 30..130) > 200,
        "the miniature is drawn, not only its label"
    );

    // A click on the first row shows the first page, and one on the second shows the second.
    assert_eq!(panel.click((150.0, 60.0), content, 1.0), Some(Hit::GoTo(0)));
    assert_eq!(
        panel.click((150.0, 170.0), content, 1.0),
        Some(Hit::GoTo(1))
    );
}

/// A popup window the core would answer with, at a rectangle in the pretend window's pixels.
fn window(text: &str, title: Option<&str>) -> viewer_core::PopupWindow {
    viewer_core::PopupWindow {
        annotation: ObjectId::new(7, 0),
        parent: Some(ObjectId::new(6, 0)),
        note: None,
        // 200 × 120 at (40, 30), clockwise from the top-left, y downwards.
        quad: [40.0, 30.0, 240.0, 30.0, 240.0, 150.0, 40.0, 150.0],
        title: title.map(str::to_owned),
        text: Some(text.to_owned()),
        modified: Some("D:20260805120000Z".to_owned()),
        subject: None,
        created: None,
        colour: None,
        rich: None,
        replies: Vec::new(),
    }
}

/// How many pixels in a band are a strong red, which only a run whose `color` the note states can
/// put there: the window's own text is black and its paper a pale yellow.
fn red(panel: &pdf_render::DisplayList, rows: std::ops::Range<u32>) -> usize {
    let raster = CpuRasterizer::new()
        .rasterize(
            panel,
            TargetSpec {
                width: WIDTH,
                height: HEIGHT,
                transform: Transform::IDENTITY,
            },
        )
        .expect("the window is paths and nothing else");
    rows.flat_map(|y| (0..WIDTH).map(move |x| ((y * WIDTH + x) * 4) as usize))
        .filter(|&at| {
            raster
                .data
                .get(at..at + 3)
                .is_some_and(|pixel| pixel[0] > 180 && pixel[1] < 90 && pixel[2] < 90)
        })
        .count()
}

/// Table 172's `/RC` is drawn with its formatting: a run the note colours red is red in the window,
/// and the same characters handed over plain are not (ADR 1642). Ink, for the reason the thread's
/// test gives — a display list's length cannot tell a run drawn from a run dropped.
#[test]
fn a_rich_note_is_drawn_in_the_colour_its_run_states() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let plain = window("A red note.", Some("author"));
    let mut rich = window("A red note.", Some("author"));
    let run = |text: &str, colour: Option<pdf_render::Color>| pdf_model::popup::RichRun {
        text: text.to_owned(),
        families: Vec::new(),
        size: pdf_model::popup::Measure {
            per_base: 1.0,
            points: 0.0,
        },
        bold: true,
        italic: false,
        colour,
        underlines: 1,
        underline_by_word: false,
        line_through: false,
        rise: pdf_model::popup::Measure::default(),
        letter_spacing: pdf_model::popup::RichSpacing::default(),
        horizontal_scale: 1.0,
        vertical_scale: 1.0,
    };
    rich.rich = Some(pdf_model::popup::RichNote {
        paragraphs: vec![pdf_model::popup::RichParagraph {
            align: Some(pdf_model::popup::RichAlign::Centre),
            level: 0,
            tag: None,
            runs: vec![
                run("A ", None),
                run(
                    "red",
                    Some(pdf_render::Color {
                        r: 1.0,
                        g: 0.0,
                        b: 0.0,
                        a: 1.0,
                    }),
                ),
                run(" note.", None),
            ],
            tab_interval: None,
            tab_stops: Vec::new(),
        }],
        unapplied: Vec::new(),
    });
    let drawn = |windows: &[viewer_core::PopupWindow]| {
        viewer_ui::chrome::popup_windows(&chrome, windows, WIDTH, HEIGHT, 1.0)
            .expect("one window is drawn")
    };
    assert_eq!(red(&drawn(std::slice::from_ref(&plain)), 50..150), 0);
    assert!(
        red(&drawn(std::slice::from_ref(&rich)), 50..150) > 20,
        "the red run is red"
    );
    assert!(
        ink(&drawn(std::slice::from_ref(&rich)), 55..145) > 100,
        "and the rest is drawn"
    );
}

/// Where a colour lies across a band: the leftmost and rightmost columns holding a strong pixel of
/// it, `channel` 0 for red and 2 for blue, or `None` where none does.
fn columns(
    panel: &pdf_render::DisplayList,
    rows: std::ops::Range<u32>,
    channel: usize,
) -> Option<(u32, u32)> {
    let raster = CpuRasterizer::new()
        .rasterize(
            panel,
            TargetSpec {
                width: WIDTH,
                height: HEIGHT,
                transform: Transform::IDENTITY,
            },
        )
        .expect("the window is paths and nothing else");
    let strong = |pixel: &[u8]| {
        (0..3).all(|at| {
            let value = pixel.get(at).copied().unwrap_or(0);
            if at == channel {
                value > 180
            } else {
                value < 90
            }
        })
    };
    let hits: Vec<u32> = rows
        .flat_map(|y| (0..WIDTH).map(move |x| (x, ((y * WIDTH + x) * 4) as usize)))
        .filter(|&(_, at)| raster.data.get(at..at + 3).is_some_and(strong))
        .map(|(x, _)| x)
        .collect();
    Some((*hits.iter().min()?, *hits.iter().max()?))
}

/// A rich note of one paragraph, each run `(text, families, colour)`, everything else unstyled.
fn rich_note(
    runs: &[(&str, &[&str], pdf_render::Color)],
    shape: impl Fn(&mut pdf_model::popup::RichRun),
) -> viewer_core::PopupWindow {
    let mut note = window("unused", Some("author"));
    note.rich = Some(pdf_model::popup::RichNote {
        paragraphs: vec![pdf_model::popup::RichParagraph {
            align: None,
            level: 0,
            tag: None,
            runs: runs
                .iter()
                .map(|(text, families, colour)| {
                    let mut run = pdf_model::popup::RichRun {
                        text: (*text).to_owned(),
                        families: families.iter().map(|name| (*name).to_owned()).collect(),
                        size: pdf_model::popup::Measure {
                            per_base: 1.0,
                            points: 0.0,
                        },
                        bold: false,
                        italic: false,
                        colour: Some(*colour),
                        underlines: 0,
                        underline_by_word: false,
                        line_through: false,
                        rise: pdf_model::popup::Measure::default(),
                        letter_spacing: pdf_model::popup::RichSpacing::default(),
                        horizontal_scale: 1.0,
                        vertical_scale: 1.0,
                    };
                    shape(&mut run);
                    run
                })
                .collect(),
            tab_interval: None,
            tab_stops: Vec::new(),
        }],
        unapplied: Vec::new(),
    });
    note
}

const RED: pdf_render::Color = pdf_render::Color {
    r: 1.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};
const BLUE: pdf_render::Color = pdf_render::Color {
    r: 0.0,
    g: 0.0,
    b: 1.0,
    a: 1.0,
};

/// How wide a colour's ink is across the body of a window.
fn red_width(chrome: &Chrome, note: &viewer_core::PopupWindow) -> u32 {
    let list =
        viewer_ui::chrome::popup_windows(chrome, std::slice::from_ref(note), WIDTH, HEIGHT, 1.0)
            .expect("one window is drawn");
    let (from, to) = columns(&list, 50..150, 0).expect("the run is drawn red");
    to - from
}

/// A run is set in the family its `font-family` names (ADR 1654): Courier advances every `i` six
/// tenths of an em and Helvetica two-ninths, §9.6.2.2's own metrics, so the same letters in Courier
/// are more than twice as wide.
#[test]
fn a_rich_run_is_set_in_the_face_its_family_names() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let narrow = red_width(
        &chrome,
        &rich_note(&[("iiiiiiii", &["Helvetica"], RED)], |_| {}),
    );
    let wide = red_width(
        &chrome,
        &rich_note(&[("iiiiiiii", &["Courier"], RED)], |_| {}),
    );
    assert!(
        wide > narrow * 2,
        "Courier {wide} px against Helvetica {narrow} px"
    );
}

/// Two runs of one right-to-left paragraph are ordered across the runs by UAX #9 (ADR 1654): the
/// run stored first is read first, so it stands to the right of the one after it.
#[test]
fn a_right_to_left_paragraph_is_ordered_across_its_runs() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    chrome.settle();
    let note = rich_note(
        &[
            ("\u{5e9}\u{5dc}\u{5d5}\u{5dd} ", &[], RED),
            ("\u{5e2}\u{5d5}\u{5dc}\u{5dd}", &[], BLUE),
        ],
        |_| {},
    );
    let draw = || {
        viewer_ui::chrome::popup_windows(&chrome, std::slice::from_ref(&note), WIDTH, HEIGHT, 1.0)
            .expect("one window is drawn")
    };
    drop(draw());
    chrome.settle();
    let list = draw();
    let (red_from, _) = columns(&list, 50..150, 0).expect("the first run is drawn red");
    let (_, blue_to) = columns(&list, 50..150, 2).expect("the second run is drawn blue");
    assert!(
        blue_to < red_from,
        "blue ends at {blue_to}, left of red from {red_from}"
    );
}

/// A tab advances to the paragraph's stop, and the text after it stands there as the stop's side
/// says (ADR 1666): left-aligned, the blue letter begins 120 points — 160 pixels at 96 to the
/// inch — right of the red one's line start; right-aligned, it ends there; with no stop stated,
/// it follows the red letter as though the tab were not there.
#[test]
fn a_tab_advances_to_the_paragraphs_stop() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let stopped = |side: Option<pdf_model::popup::RichTabAlign>| {
        let mut note = rich_note(&[("H", &[], RED), ("\tH", &[], BLUE)], |_| {});
        if let (Some(side), Some(paragraph)) = (
            side,
            note.rich
                .as_mut()
                .and_then(|rich| rich.paragraphs.first_mut()),
        ) {
            paragraph.tab_stops = vec![pdf_model::popup::RichTabStop {
                align: side,
                at: pdf_model::popup::Measure {
                    per_base: 0.0,
                    points: 120.0,
                },
                leader: None,
            }];
        }
        let list = viewer_ui::chrome::popup_windows(
            &chrome,
            std::slice::from_ref(&note),
            WIDTH,
            HEIGHT,
            1.0,
        )
        .expect("one window is drawn");
        let red = columns(&list, 50..150, 0).expect("the red letter is drawn");
        let blue = columns(&list, 50..150, 2).expect("the blue letter is drawn");
        (red, blue)
    };
    let ((red_from, red_to), (blue_from, _)) = stopped(None);
    assert!(
        blue_from > red_to && blue_from - red_to < 8,
        "no stop: blue from {blue_from}, red to {red_to}"
    );
    let ((red_from_left, _), (blue_from, _)) = stopped(Some(pdf_model::popup::RichTabAlign::Left));
    assert_eq!(red_from_left, red_from);
    let gap = blue_from - red_from;
    assert!((155..=165).contains(&gap), "left stop: {gap} px");
    let ((_, _), (_, blue_to)) = stopped(Some(pdf_model::popup::RichTabAlign::Right));
    let gap = blue_to - red_from;
    assert!((155..=165).contains(&gap), "right stop: {gap} px");
}

/// A note of a red run and a blue run whose paragraph states one stop 120 points from its left
/// margin, `align` and `leader`, drawn twice so the chrome's faces have settled.
fn one_stop(
    chrome: &Chrome,
    runs: [&str; 2],
    align: pdf_model::popup::RichTabAlign,
    leader: Option<pdf_model::popup::RichLeader>,
) -> pdf_render::DisplayList {
    let mut note = rich_note(&[(runs[0], &[], RED), (runs[1], &[], BLUE)], |_| {});
    if let Some(paragraph) = note
        .rich
        .as_mut()
        .and_then(|rich| rich.paragraphs.first_mut())
    {
        paragraph.tab_stops = vec![pdf_model::popup::RichTabStop {
            align,
            at: pdf_model::popup::Measure {
                per_base: 0.0,
                points: 120.0,
            },
            leader,
        }];
    }
    let draw = || {
        viewer_ui::chrome::popup_windows(chrome, std::slice::from_ref(&note), WIDTH, HEIGHT, 1.0)
            .expect("one window is drawn")
    };
    drop(draw());
    chrome.settle();
    draw()
}

/// A tab in a paragraph read right to left reaches leftward, chapter 2's *Tab Stops* (page 61),
/// to a stop placed from the left margin (ADR 1679): the red Hebrew letter stands at the right,
/// and the blue one after the tab ends at the stop — `after` is the start edge, the right in such
/// a paragraph — 120 points, 160 pixels, right of the margin a left-to-right line starts at.
#[test]
fn a_right_to_left_tab_reaches_leftward_to_its_stop() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    chrome.settle();
    let margin = one_stop(
        &chrome,
        ["H", "H"],
        pdf_model::popup::RichTabAlign::Left,
        None,
    );
    let (margin, _) = columns(&margin, 50..150, 0).expect("the red letter is drawn");
    let list = one_stop(
        &chrome,
        ["\u{5d0}", "\t\u{5d1}"],
        pdf_model::popup::RichTabAlign::After,
        None,
    );
    let (red_from, _) = columns(&list, 50..150, 0).expect("the red letter is drawn");
    let (blue_from, blue_to) = columns(&list, 50..150, 2).expect("the blue letter is drawn");
    assert!(
        blue_to < red_from,
        "blue {blue_from}..{blue_to}, red from {red_from}"
    );
    let reach = blue_to - margin;
    assert!(
        (155..=165).contains(&reach),
        "the stop is {reach} px from the margin"
    );
}

/// A stop's leader fills the room its tab advances across (chapter 2's *Tab Leader Pattern*,
/// pages 63 to 65; ADR 1679): the tab is the blue run's, so with a rule or dots the blue ink
/// begins next to the red letter, and without one it begins only at the stop.
#[test]
fn a_tab_leader_fills_the_room_before_its_stop() {
    use pdf_model::popup::{RichLeader, RichLeaderPattern, RichRuleStyle, RichTabAlign};
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    chrome.settle();
    let blank = one_stop(&chrome, ["H", "\tH"], RichTabAlign::Left, None);
    let (_, red_to) = columns(&blank, 50..150, 0).expect("the red letter is drawn");
    let (blank_from, _) = columns(&blank, 50..150, 2).expect("the blue letter is drawn");
    assert!(
        blank_from > red_to + 100,
        "no leader: blue from {blank_from}, red to {red_to}"
    );
    for pattern in [
        // Three points thick, so that the rule covers whole pixels and reads as the blue it is.
        RichLeaderPattern::Rule {
            style: RichRuleStyle::Solid,
            thickness: Some(pdf_model::popup::Measure {
                per_base: 0.0,
                points: 3.0,
            }),
        },
        RichLeaderPattern::Dots,
    ] {
        let list = one_stop(
            &chrome,
            ["H", "\tH"],
            RichTabAlign::Left,
            Some(RichLeader {
                pattern: pattern.clone(),
                width: None,
            }),
        );
        let (from, to) = columns(&list, 50..150, 2).expect("the blue leader and letter are drawn");
        assert!(
            from < red_to + 12 && to > blank_from,
            "{pattern:?}: blue {from}..{to}, red to {red_to}, the stop's letter from {blank_from}"
        );
    }
}

/// A list item's tag stands at its paragraph's start edge (ADR 1666): the right of a paragraph
/// read right to left, so the red tag is right of the blue Hebrew it numbers.
#[test]
fn a_right_to_left_list_items_tag_is_at_its_right() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    chrome.settle();
    let mut note = rich_note(&[("\u{5e9}\u{5dc}\u{5d5}\u{5dd}", &[], BLUE)], |_| {});
    if let Some(paragraph) = note
        .rich
        .as_mut()
        .and_then(|rich| rich.paragraphs.first_mut())
    {
        let mut tag = paragraph.runs.first().cloned().expect("one run");
        tag.text = "1.".to_owned();
        tag.colour = Some(RED);
        paragraph.tag = Some(tag);
    }
    let draw = || {
        viewer_ui::chrome::popup_windows(&chrome, std::slice::from_ref(&note), WIDTH, HEIGHT, 1.0)
            .expect("one window is drawn")
    };
    drop(draw());
    chrome.settle();
    let list = draw();
    let (red_from, _) = columns(&list, 50..150, 0).expect("the tag is drawn red");
    let (_, blue_to) = columns(&list, 50..150, 2).expect("the paragraph is drawn blue");
    assert!(
        blue_to < red_from,
        "the paragraph ends at {blue_to}, left of the tag from {red_from}"
    );
}

/// `letter-spacing` widens a run by its spacing after every glyph, and a horizontal scale by its
/// factor, as a field's appearance sets them (ADR 1654).
#[test]
fn a_runs_letter_spacing_and_horizontal_scale_are_drawn() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let plain = red_width(&chrome, &rich_note(&[("HHHH", &[], RED)], |_| {}));
    let spaced = red_width(
        &chrome,
        &rich_note(&[("HHHH", &[], RED)], |run| {
            run.letter_spacing = pdf_model::popup::RichSpacing::Length(pdf_model::popup::Measure {
                per_base: 0.0,
                points: 6.0,
            });
        }),
    );
    let scaled = red_width(
        &chrome,
        &rich_note(&[("HHHH", &[], RED)], |run| run.horizontal_scale = 2.0),
    );
    // Three gaps of six points, eight pixels each at 96 to the inch.
    assert!(
        spaced >= plain + 20,
        "spaced {spaced} px against {plain} px"
    );
    assert!(
        scaled * 10 >= plain * 18,
        "scaled {scaled} px against {plain} px"
    );
}

#[test]
fn a_popup_window_puts_its_note_on_the_page() {
    // §12.5.6.14's window is chrome, so no gate in this tree can see it — the same argument the
    // panel's own tests make, one clause over. Ink inside the window's body and none outside it.
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let windows = [window(
        "A note whose words this face can set.",
        Some("author"),
    )];
    let list = viewer_ui::chrome::popup_windows(&chrome, &windows, WIDTH, HEIGHT, 1.0)
        .expect("one window is drawn");
    // The title bar is rows 30 to about 50; the body is under it.
    assert!(ink(&list, 55..145) > 100, "the note's words are drawn");
    assert!(ink(&list, 32..48) > 20, "and its title bar carries the /T");
    assert_eq!(ink(&list, 160..HEIGHT), 0, "and nothing below the window");

    assert!(
        viewer_ui::chrome::popup_windows(&chrome, &[], WIDTH, HEIGHT, 1.0).is_none(),
        "no open window is no display list at all"
    );
}

/// §12.5.6.2's thread is drawn under the note it replies to, rather than in a window of its own.
///
/// Table 172: "[i]nteractive PDF processors shall not display replies to an annotation
/// individually but together in the form of threaded comments." `pdf_model::popup` folds each
/// reply's own window into one `PopupWindow` (ADR 1090), and this is the other half of the
/// sentence — a host that received the thread and drew only `text` would obey the letter by
/// losing the words, which is the failure trap 5 is about.
///
/// The assertion is ink, because nothing about the display list's *length* distinguishes a
/// thread that was drawn from one whose glyph fill was deleted.
#[test]
fn a_threads_replies_are_drawn_under_the_note_they_answer() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let mut threaded = window("A note.", Some("author"));
    threaded.replies = vec![
        pdf_model::popup::Comment {
            annotation: ObjectId::new(8, 0),
            parent: Some(ObjectId::new(9, 0)),
            depth: 1,
            title: Some("a reviewer".to_owned()),
            text: Some("A reply whose words this face can set.".to_owned()),
            modified: None,
            subject: None,
            created: None,
            rich: None,
        },
        pdf_model::popup::Comment {
            annotation: ObjectId::new(10, 0),
            parent: Some(ObjectId::new(11, 0)),
            depth: 2,
            title: Some("author".to_owned()),
            text: Some("And an answer to it.".to_owned()),
            modified: None,
            subject: None,
            created: None,
            rich: None,
        },
    ];
    let plain = window("A note.", Some("author"));

    let drawn = |window: &viewer_core::PopupWindow| {
        let list = viewer_ui::chrome::popup_windows(
            &chrome,
            std::slice::from_ref(window),
            WIDTH,
            HEIGHT,
            1.0,
        )
        .expect("one window is drawn");
        ink(&list, 55..145)
    };
    assert!(
        drawn(&threaded) > drawn(&plain),
        "the thread puts more on the page than the note alone: {} vs {}",
        drawn(&threaded),
        drawn(&plain)
    );
    // And it stays inside the window the file sized, which is the document's rectangle and not
    // this host's to grow.
    let list =
        viewer_ui::chrome::popup_windows(&chrome, &[threaded], WIDTH, HEIGHT, 1.0).expect("drawn");
    assert_eq!(ink(&list, 160..HEIGHT), 0, "and nothing below the window");
}

#[test]
fn a_note_this_interfaces_font_cannot_set_says_so() {
    // Six of the corpus's seven open popups are in Chinese and §9.6.2.2's Helvetica states no
    // code for one character of it. Drawing a blank window would be this program telling a
    // person the note is empty (trap 5).
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let windows = [window("多边形批注", None)];
    let list = viewer_ui::chrome::popup_windows(&chrome, &windows, WIDTH, HEIGHT, 1.0)
        .expect("one window is drawn");
    assert!(
        ink(&list, 55..145) > 50,
        "the sentence about what could not be set is drawn"
    );
}

/// The find bar draws what was typed into it, and a hidden one draws nothing.
///
/// Trap 1's rule again, and it is the reason this test exists rather than an assertion about a
/// command count: a bar whose glyph fill was deleted would still push a background rectangle and
/// still hold a display list of the right length. The columns are split at the label so that the
/// *string* is counted rather than the word "Find:" — deleting `Chrome::text`'s glyph fill fails
/// the second assertion, and deleting the background fails neither, which is what makes them two.
#[test]
fn the_find_bar_draws_what_was_typed_into_it() {
    let chrome = match Chrome::new() {
        Ok(chrome) => chrome,
        Err(error) => panic!("the fourteen are compiled in: {error}"),
    };
    let mut bar = viewer_ui::chrome::FindBar::default();
    assert!(
        bar.draw(&chrome, WIDTH, 1.0).is_none(),
        "a bar nobody opened is not on the screen"
    );

    assert!(bar.toggle(), "and one that was opened is");
    let empty = bar.draw(&chrome, WIDTH, 1.0).expect("the bar is shown");
    // **Light ink on a dark bar, so the panel's own counter is the wrong way round here.** The
    // sidebar is white paper with black glyphs and [`ink`] counts dark pixels; a find bar is dark
    // furniture with pale text, so what is counted is the *pale* pixels. Saying that out loud is
    // cheaper than making the bar white to suit a test.
    let furniture = pale(&empty);
    assert!(
        furniture > 0,
        "the bar draws its caret and label: {furniture}"
    );

    assert!(bar.typed("transparency"), "the keys reach the string");
    let typed = bar.draw(&chrome, WIDTH, 1.0).expect("the bar is shown");
    assert!(
        pale(&typed) > furniture,
        "twelve glyphs of ink more than an empty box"
    );

    // And the note the last `Event::Searched` produced, which is to the right of the box.
    bar.note = "3 page(s) left".to_owned();
    let noted = bar.draw(&chrome, WIDTH, 1.0).expect("the bar is shown");
    assert!(pale(&noted) > pale(&typed), "the sentence is drawn too");

    assert!(bar.backspace(), "and the string can be shortened");
    assert!(!bar.toggle(), "closing it says so");
    assert!(
        bar.needle.is_empty() && bar.note.is_empty(),
        "and forgets what was typed"
    );
    assert!(bar.draw(&chrome, WIDTH, 1.0).is_none());
}

/// How many pale pixels a display list draws in the top 30 rows — [`ink`]'s inverse.
///
/// The threshold is 120 rather than [`ink`]'s 180 because the bar's own paper is 41 and its ink
/// 237, and every glyph edge lands between them: measured, the brightest pixel an empty bar
/// produces is 199, so a threshold above that would count nothing at all and one at the paper
/// would count the whole bar.
fn pale(bar: &pdf_render::DisplayList) -> usize {
    let raster = CpuRasterizer::new()
        .rasterize(
            bar,
            TargetSpec {
                width: WIDTH,
                height: 30,
                transform: Transform::IDENTITY,
            },
        )
        .expect("the bar is paths and nothing else");
    let mut light = 0;
    for y in 0..30_u32 {
        for x in 0..WIDTH {
            let at = ((y * WIDTH + x) * 4) as usize;
            if raster.data.get(at).is_some_and(|red| *red > 120) {
                light += 1;
            }
        }
    }
    light
}

/// §12.7.5.4's options are drawn where the list says they are, and picked there too.
///
/// **The one test that has to be here rather than in `viewer-host`**: the two native hosts obey
/// Table 233 bit 19 by *choosing a widget*, so their toolkits are what draw a list and place a
/// row. This host draws its own, which means the geometry is ours and so is the way it can be
/// wrong — a list that shows one option and acts on another is a defect no gate in this tree
/// rasterises, because chrome is not a page.
///
/// So both halves of the one layout are asked: `option_at` for every row's own middle, and ink
/// inside that row's band. Trap 1's rule in an interface — a display list holding the right
/// commands can still draw nothing.
#[test]
fn a_choice_fields_options_are_drawn_on_the_rows_a_press_picks() {
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let options: Vec<String> = ["Red", "My favourite colour", "Blue"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    // A widget near the top of the window, so the list has room under it: 40..60 down, 30..230
    // across, which is the shape `Query::Fields` answers with.
    let over = [30.0, 40.0, 230.0, 40.0, 230.0, 60.0, 30.0, 60.0];
    let list = viewer_ui::chrome::ChoiceList::of(
        &chrome,
        over,
        &options,
        // §12.7.5.4's `/V`, "a text string representing the selected item": the third.
        &[2],
        0,
        (WIDTH, HEIGHT, 1.0),
    )
    .expect("three options are three rows");
    let drawn = list.draw(&chrome, WIDTH, HEIGHT);

    for (index, option) in options.iter().enumerate() {
        let point = list
            .row_middle(index)
            .expect("every option of three is on the screen");
        assert_eq!(
            list.option_at(point),
            Some(index),
            "the middle of the row drawn for {option} picks it"
        );
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a row this layout placed inside a 300 px window, so positive and small"
        )]
        let row = point.1 as u32;
        assert!(
            ink(&drawn, row - 4..row + 4) > 0,
            "{option} is set on the row that picks it"
        );
    }

    // A point outside every row is not a row, which is the press that dismisses the list.
    assert_eq!(list.option_at((5.0, 5.0)), None);
    assert!(!list.covers((5.0, 5.0)));
    assert!(list.covers(list.row_middle(0).expect("the first row")));
}

/// §12.3.6's `FreeForm` is a scatter a person can click, and the same scatter that was drawn.
///
/// ISO 32000-2 §12.3.6:
///
/// > The FreeForm layout provides a simple layout, in which thumbnails for each item in the
/// > collection contents are displayed at a random location on the view.
///
/// and, of what selecting one does, "an interactive PDF processor should display the attachment".
/// The place is `viewer_host::panel::scattered`'s and the surface is this window's, so what a test
/// can hold is the property that makes the two halves one layout: the thumbnail a person sees at a
/// point is the file a click there names, and a point with no thumbnail under it names none
/// (ADR 1251).
#[test]
fn a_free_form_thumbnail_is_where_the_click_finds_it() {
    use pdf_model::collection::{Collection, Initial, Layout, Navigator, View};
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    let outline = Outline::default();
    let collection = Collection {
        view: View::Navigator,
        navigator: Some(Navigator {
            layouts: vec![Layout::FreeForm],
        }),
        ..Collection::default()
    };
    let files = vec![attachment("readme.txt", 12), attachment("report.pdf", 4096)];
    let previews = viewer_host::panel::Previews::new();
    let content = Content {
        outline: &outline,
        layers: &[],
        attachments: &files,
        external_files: &[],
        articles: &[],
        collection: Some(viewer_ui::chrome::Presentation {
            collection: &collection,
            initial: &Initial::Container,
            order: &[],
            previews: &previews,
        }),
        information: &NOTHING,
        metadata: None,
        page_count: 0,
        pages: None,
        changes: &[],
    };
    let mut panel = Sidebar::default();
    panel.toggle();
    assert_eq!(panel.click((tab(3), 8.0), content, 1.0), Some(Hit::Redraw));

    // The surface this window gives the scatter: the panel's width less one thumbnail, and a
    // square-ish run of rows for however many files there are. Both halves of the layout compute
    // it the same way, which is the property under test.
    let side = 56.0_f32;
    let room = (300.0 - side, 2.0 * (side + 12.0 * 1.7));
    let strip = 12.0 * 1.7 + 6.0;
    for name in ["readme.txt", "report.pdf"] {
        let (across, down) = viewer_host::panel::scattered(name);
        let at = (
            across * room.0 + side * 0.5,
            strip + down * room.1 + side * 0.5,
        );
        assert_eq!(
            panel.click(at, content, 1.0),
            Some(Hit::Extract(name.to_owned())),
            "the thumbnail at {at:?} is {name}"
        );
    }

    // The scatter is drawn, and it is drawn where the clicks landed: ink in the band the two
    // thumbnails occupy, and the panel is not a list of rows down its left edge.
    let list = panel.draw(&chrome, content, HEIGHT, 1.0);
    // The band the surface occupies, in whole device rows: the tab strip's foot to the foot of
    // the lowest place a thumbnail can take, which for two files is two rows of the square.
    let band = 27..(27 + 153 + 56);
    assert!(
        ink(&list, band) > 40,
        "the thumbnails and their labels are on the surface"
    );
}

/// A tab naming a file in Chinese is set from a face this machine offers, and is not boxes
/// (ADR 1382) — once the search, which runs off the drawing thread, has landed (ADR 1406).
///
/// A file name is not a document's text and no clause states how an interface draws it; the
/// compiled-in faces state no glyph for these characters, so without the machine's faces each is
/// [`Chrome`]'s box. Where the machine offers no face that states them, the test says so and
/// skips, as ADR 1154's tests do: the answer is the machine's, not the code's.
#[test]
fn a_tab_naming_a_file_in_chinese_is_set_from_the_machines_face() {
    let label = "多边形批注.pdf";
    let offered = label.chars().filter(|c| !c.is_ascii()).all(|character| {
        pdf_font::substitute::installed_covering(
            pdf_font::substitute::Request {
                family: pdf_font::substitute::Family::SansSerif,
                bold: false,
                italic: false,
                standard: false,
            },
            &[character],
        )
        .is_some()
    });
    if !offered {
        eprintln!("skipped: this machine offers no face stating {label:?}'s characters");
        return;
    }
    let chrome = Chrome::new().expect("§9.6.2.2's fourteen are compiled in");
    // The first ask never searches on this thread (ADR 1406): all five are the box while the
    // machine is asked, and the search is on a thread of its own.
    assert_eq!(
        chrome.without_a_code(label, Style::default()),
        5,
        "a character nobody has answered is the box on the frame that asked"
    );
    chrome.settle();
    assert!(
        chrome.take_arrivals(),
        "the landing is what a window draws again on"
    );
    assert_eq!(
        chrome.without_a_code(label, Style::default()),
        0,
        "every character is set from a face, so none is counted as missing"
    );
    let strip = viewer_ui::chrome::DocumentStrip {
        labels: vec!["plain.pdf".to_owned(), label.to_owned()],
        focused: 1,
    };
    let drawn = strip
        .draw(&chrome, WIDTH, 1.0)
        .expect("two tabs draw a strip");
    let boxes = drawn
        .commands()
        .iter()
        .filter(|command| {
            matches!(
                command,
                pdf_render::Command::Fill {
                    fill_rule: pdf_render::FillRule::EvenOdd,
                    ..
                }
            )
        })
        .count();
    assert_eq!(boxes, 0, "no placeholder box is drawn in the strip");
    let inked = ink_within(&drawn, 0..24, WIDTH / 2..WIDTH);
    assert!(inked > 40, "the second tab's label drew ink: {inked}");
    // Against the compiled-in chrome, the same label is five boxes: the difference is the machine's
    // face and nothing else.
    let compiled = Chrome::compiled_in_only().expect("compiled in");
    assert_eq!(compiled.without_a_code(label, Style::default()), 5);
}

/// A note's caret stands where its window draws the text, and a press there finds the same place
/// (ADR 1739): `chrome::popup_caret` and `chrome::popup_offset` read the one layout
/// `chrome::popup_windows` draws, so each place a caret can stand round-trips through a press.
///
/// The text has a run of two spaces, which the window draws as one, and a second paragraph: the
/// run has one place for a caret, and the paragraph's first place is on a line below the first.
#[test]
fn a_note_s_caret_stands_where_its_window_draws_the_text_and_a_press_there_finds_it() {
    let chrome = Chrome::compiled_in_only().expect("§9.6.2.2's fourteen are compiled in");
    let note = window("one  two\nthree", Some("A"));
    let places = [0, 1, 2, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14];
    let mut previous: Option<(f32, f32)> = None;
    for offset in places {
        let ((x, top), (_, bottom)) = viewer_ui::chrome::popup_caret(&chrome, &note, offset, 1.0)
            .unwrap_or_else(|| panic!("a place for offset {offset}"));
        assert!(
            (40.0..=240.0).contains(&x) && top >= 30.0 && bottom <= 150.0,
            "offset {offset} at {x}, {top}..{bottom} is inside the window"
        );
        assert_eq!(
            viewer_ui::chrome::popup_offset(&chrome, &note, (x, f32::midpoint(top, bottom)), 1.0),
            Some(offset),
            "a press on the caret at offset {offset} puts it back there"
        );
        if let Some((was_x, was_top)) = previous {
            if offset == 9 {
                assert!(
                    top > was_top,
                    "the second paragraph is on a line below the first"
                );
            } else {
                assert!(
                    x > was_x && (top - was_top).abs() < f32::EPSILON,
                    "offset {offset} is right of the one before it on the same line"
                );
            }
        }
        previous = Some((x, top));
    }
    // The second of the two spaces is not a place of its own: it stands where the first does.
    assert_eq!(
        viewer_ui::chrome::popup_caret(&chrome, &note, 4, 1.0),
        viewer_ui::chrome::popup_caret(&chrome, &note, 3, 1.0)
    );
}

/// A carriage return followed by a line feed is one paragraph break in the note's window (ADR
/// 1798): §12.5.6.2 makes the carriage return the separator and §3.23 the pair one end-of-line
/// marker, so `"one\r\ntwo"` draws its second paragraph on the line under the first, where
/// `"one\ntwo"` draws it — and `"one\n\ntwo"`, two breaks, is the control that draws an empty
/// line between. The byte between the two halves of the pair is no place for a caret.
#[test]
fn a_carriage_return_and_line_feed_are_one_paragraph_break_in_a_note_s_window() {
    let chrome = Chrome::compiled_in_only().expect("§9.6.2.2's fourteen are compiled in");
    let caret = |text: &str, offset| {
        viewer_ui::chrome::popup_caret(&chrome, &window(text, Some("A")), offset, 1.0)
            .unwrap_or_else(|| panic!("a place for offset {offset} of {text:?}"))
    };
    let pair = caret("one\r\ntwo", 5);
    assert_eq!(
        pair,
        caret("one\ntwo", 4),
        "the pair breaks where a line feed does"
    );
    assert!(
        (caret("one\r\ntwo", 0).0.0 - pair.0.0).abs() < f32::EPSILON,
        "and starts its paragraph at the edge"
    );
    let (_, two_breaks) = caret("one\n\ntwo", 5);
    assert!(
        two_breaks.1 > pair.1.1,
        "two breaks draw an empty line the pair does not: {} against {}",
        two_breaks.1,
        pair.1.1
    );
    let note = window("one\r\ntwo", Some("A"));
    let ((x, top), (_, bottom)) = caret("one\r\ntwo", 3);
    assert_eq!(
        viewer_ui::chrome::popup_offset(&chrome, &note, (x, f32::midpoint(top, bottom)), 1.0),
        Some(3),
        "the end of the first paragraph is a press's place"
    );
    assert_eq!(
        caret("one\r\ntwo", 4),
        caret("one\r\ntwo", 3),
        "between the carriage return and the line feed stands where the paragraph ends"
    );
}

/// A rich note's caret stands at the glyphs `rich::draw` lays out and on the `/Contents` offsets
/// their characters are (ADR 1770): every place round-trips through a press, a run twice the
/// window's size is on the same line as its neighbours, the double space `/Contents` holds where
/// the window draws one has one place, and a paragraph read right to left places its later
/// offsets further left.
#[test]
fn a_rich_note_s_caret_stands_at_its_glyphs_and_a_press_there_finds_it() {
    let chrome = Chrome::compiled_in_only().expect("§9.6.2.2's fourteen are compiled in");
    let run = |text: &str, per_base: f32| pdf_model::popup::RichRun {
        text: text.to_owned(),
        families: Vec::new(),
        size: pdf_model::popup::Measure {
            per_base,
            points: 0.0,
        },
        bold: false,
        italic: false,
        colour: None,
        underlines: 0,
        underline_by_word: false,
        line_through: false,
        rise: pdf_model::popup::Measure::default(),
        letter_spacing: pdf_model::popup::RichSpacing::default(),
        horizontal_scale: 1.0,
        vertical_scale: 1.0,
    };
    let paragraph = |runs| pdf_model::popup::RichParagraph {
        align: None,
        level: 0,
        tag: None,
        runs,
        tab_interval: None,
        tab_stops: Vec::new(),
    };
    // "A  red word." then, after a carriage return, a Hebrew word: `/Contents` as a file holds
    // it, the `/RC` as chapter 27 resolves it.
    let mut note = window("A  red word.\r\u{5e9}\u{5dc}\u{5d5}\u{5dd}", Some("A"));
    note.rich = Some(pdf_model::popup::RichNote {
        paragraphs: vec![
            paragraph(vec![run("A ", 1.0), run("red", 2.0), run(" word.", 1.0)]),
            paragraph(vec![run("\u{5e9}\u{5dc}\u{5d5}\u{5dd}", 1.0)]),
        ],
        unapplied: Vec::new(),
    });
    let caret = |offset| {
        viewer_ui::chrome::popup_caret(&chrome, &note, offset, 1.0)
            .unwrap_or_else(|| panic!("a place for offset {offset}"))
    };
    let round_trip = |offset| {
        let ((x, top), (_, bottom)) = caret(offset);
        assert!(
            (40.0..=240.0).contains(&x) && top >= 30.0 && bottom <= 150.0,
            "offset {offset} at {x}, {top}..{bottom} is inside the window"
        );
        assert_eq!(
            viewer_ui::chrome::popup_offset(&chrome, &note, (x, f32::midpoint(top, bottom)), 1.0),
            Some(offset),
            "a press on the caret at offset {offset} puts it back there"
        );
        (x, top)
    };
    let mut previous: Option<(f32, f32)> = None;
    for offset in [0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12] {
        let (x, top) = round_trip(offset);
        if let Some((was_x, was_top)) = previous {
            assert!(
                x > was_x && (top - was_top).abs() < f32::EPSILON,
                "offset {offset} is right of the one before it on the same line"
            );
        }
        previous = Some((x, top));
    }
    // The line is as tall as its tallest run, so the caret reaches its em.
    let ((_, top), (_, bottom)) = caret(0);
    assert!(bottom - top > 2.0 * 12.0, "{top}..{bottom}");
    assert_eq!(
        caret(2),
        caret(1),
        "the double space has one place each side"
    );
    let first_top = previous.map_or(0.0, |(_, top)| top);
    let mut previous: Option<f32> = None;
    for offset in [13, 15, 17, 19, 21] {
        let (x, top) = round_trip(offset);
        assert!(top > first_top, "the second paragraph is on a line below");
        if let Some(was_x) = previous {
            assert!(x < was_x, "offset {offset} is left of the one before it");
        }
        previous = Some(x);
    }
}

/// The control (trap 13): a window whose `/RC` holds characters `/Contents` does not has no place
/// to give, and the caret stays at the note's end.
#[test]
fn a_rich_note_that_is_not_its_contents_gives_no_place_for_a_caret() {
    let chrome = Chrome::compiled_in_only().expect("§9.6.2.2's fourteen are compiled in");
    let plain = window("A red word.", Some("A"));
    assert!(viewer_ui::chrome::popup_caret(&chrome, &plain, 2, 1.0).is_some());
    let mut rich = plain;
    rich.rich = Some(pdf_model::popup::RichNote {
        paragraphs: Vec::new(),
        unapplied: Vec::new(),
    });
    assert_eq!(viewer_ui::chrome::popup_caret(&chrome, &rich, 2, 1.0), None);
    assert_eq!(
        viewer_ui::chrome::popup_offset(&chrome, &rich, (60.0, 70.0), 1.0),
        None
    );
}

/// How dark the darkest pixel of one tab's name is.
fn darkest(panel: &pdf_render::DisplayList, index: usize) -> u8 {
    let raster = CpuRasterizer::new()
        .rasterize(
            panel,
            TargetSpec {
                width: WIDTH,
                height: HEIGHT,
                transform: Transform::IDENTITY,
            },
        )
        .expect("the panel is paths and nothing else");
    let middle = tab(index);
    (0..HEIGHT.min(24))
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .filter(|(x, _)| (f64::from(*x) - f64::from(middle)).abs() < 22.0)
        .filter_map(|(x, y)| raster.data.get(((y * WIDTH + x) * 4) as usize).copied())
        .min()
        .expect("the strip has pixels")
}

/// A list with nothing in it keeps its place, its name dimmed, and says why; one with something in it
/// is as dark as ever, and an outline still being read is not an empty one (ADR 10758 point 2).
#[test]
fn an_empty_list_is_dimmed_in_its_place_and_says_why() {
    let chrome = Chrome::new().expect("the interface's own face");
    let (full, empty) = (outline(), Outline::default());
    let mut panel = Sidebar::default();
    panel.toggle();

    assert_eq!(panel.why_empty(Tab::Contents, only(&full)), None);
    let why = panel.why_empty(Tab::Layers, only(&full));
    assert_eq!(why, Some("No layers in this document."));
    let drawn = panel.draw(&chrome, only(&full), HEIGHT, 1.0);
    let (contents, layers) = (Tab::Contents.index(), Tab::Layers.index());
    assert!(
        darkest(&drawn, contents) < 60,
        "{}",
        darkest(&drawn, contents)
    );
    assert!(darkest(&drawn, layers) > 90, "{}", darkest(&drawn, layers));

    // It can still be turned to, and nothing in it acts.
    assert_eq!(
        panel.click((tab(layers), 8.0), only(&full), 1.0),
        Some(Hit::Redraw)
    );
    assert_eq!(
        panel.click((80.0, 36.0), only(&full), 1.0),
        Some(Hit::Nothing)
    );

    panel.outline_being_read(true);
    assert_eq!(panel.why_empty(Tab::Contents, only(&empty)), None);
    panel.outline_being_read(false);
    assert_eq!(
        panel.why_empty(Tab::Contents, only(&empty)),
        Some("No contents in this document.")
    );
}

/// A click leaves the keyboard in the list; the keys then walk the rows that are shown, open and close
/// what is under one, and act on it (ADR 10758 point 5).
#[test]
fn the_keyboard_walks_the_list_a_click_left_it_in() {
    let outline = outline();
    let content = only(&outline);
    let mut panel = Sidebar::default();
    panel.toggle();
    assert!(
        !panel.has_the_keyboard(),
        "opening it leaves the page its keys"
    );

    let clicked = panel.click((80.0, 36.0), content, 1.0);
    assert_eq!(clicked, Some(Hit::Activate(outline.items[0].id)));
    assert!(panel.has_the_keyboard());

    let mut step = |step| panel.step(step, content, HEIGHT, 1.0);
    let section = Hit::Activate(outline.items[0].children[0].id);
    let second = Hit::Activate(outline.items[1].id);
    assert!(section.goes_there() && !Hit::Extract(String::new()).goes_there());
    step(Step::Down);
    assert_eq!(step(Step::Act), section);
    step(Step::Up);
    assert_eq!(step(Step::Close), Hit::Redraw);
    assert_eq!(step(Step::Close), Hit::Nothing, "it is closed already");
    step(Step::Down);
    assert_eq!(step(Step::Act), second, "a closed item's section is passed");
    step(Step::First);
    assert_eq!(step(Step::Open), Hit::Redraw);
    step(Step::Last);
    assert_eq!(step(Step::Act), second);
    step(Step::Down);
    assert_eq!(step(Step::Act), second, "the last row is the last");
    step(Step::PageUp);
    assert_eq!(step(Step::Act), Hit::Activate(outline.items[0].id));

    panel.toggle();
    panel.toggle();
    assert!(!panel.has_the_keyboard(), "a panel put away gives it back");
}

/// The row the keyboard goes to is brought into sight: after a walk of a long list down to its end, a
/// click in the panel lands on its last rows.
#[test]
fn the_row_the_keyboard_is_on_is_in_sight() {
    let long = Outline {
        items: (0..60)
            .map(|at| item(&format!("Chapter {at}"), at + 1, Vec::new()))
            .collect(),
        stated_count: None,
        language: None,
    };
    let content = only(&long);
    let mut panel = Sidebar::default();
    panel.toggle();
    for _ in 0..60 {
        panel.step(Step::Down, content, HEIGHT, 1.0);
    }
    let foot = (80.0, 295.0);
    assert_eq!(
        panel.click(foot, content, 1.0),
        Some(Hit::Activate(long.items[59].id))
    );
    panel.step(Step::PageUp, content, HEIGHT, 1.0);
    panel.step(Step::Down, content, HEIGHT, 1.0);
    let Hit::Activate(up) = panel.step(Step::Act, content, HEIGHT, 1.0) else {
        panic!("an outline item activates");
    };
    let at = long.items.iter().position(|item| item.id == up);
    assert!(
        at.is_some_and(|at| (44..52).contains(&at)),
        "a page of this list is a dozen rows, and it moved to {at:?}"
    );
}
