//! What a hostile file can make the window's own reads do, each case run alone in a child process
//! under a processor-time bound and, where the finding is memory, a counted one (review 2498's
//! harness C8, ADR 4325).
//!
//! Review 2498's R12: these reads run in the window's process — at open, on every frame, on every
//! turn or focus change — where ADR 1809's stop, the confined worker killed, does not reach. The
//! owner's `doc/questions/A1743` gives them a work allowance with a typed cut instead, or, where
//! the shape is a fact rebuilt per question or a scan inside a loop, the memo or the index that
//! bounds them better (ADRs 4455 to 4462).

use std::fmt::Write as _;
use std::time::Duration;

use pdf_model::Pages;
use pdf_model::view::ViewState;
use pdf_syntax::Document;

use crate::hostile_shapes::{self, Bounds};

/// The bound a counted test runs under: `memory` bytes, and a processor bound past which the
/// child is a failure rather than a wait.
fn counted(processor: Duration, memory: usize) -> Bounds {
    Bounds::new(processor, memory).counted_by(
        crate::counting_allocator::count_from_here,
        crate::counting_allocator::peak,
    )
}

/// A one-page file: the catalog states `catalog`, the page `page`, and `rest` follows as objects
/// 4 onward.
fn one_page(catalog: &str, page: &str, rest: Vec<Vec<u8>>) -> pdf_syntax::SyntaxResult<Document> {
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>").into_bytes(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] {page} >>").into_bytes(),
    ];
    objects.extend(rest);
    Document::open(hostile_shapes::file(&objects, 1, ""))
}

/// `first 0 R`, `first + step 0 R`, … for `count` objects, separated by spaces.
fn listed(first: u32, step: u32, count: u32) -> String {
    let mut text = String::new();
    for at in 0..count {
        let _ = write!(
            text,
            "{} 0 R ",
            first.saturating_add(step.saturating_mul(at))
        );
    }
    text
}

/// Whether `document` recorded a cut of the bound named `name`.
fn cut(document: &Document, name: &str) -> bool {
    document.cuts().iter().any(|cut| cut.bound.name == name)
}

/// Review 2496's B05: a list box whose `/Opt` names one mebibyte string a hundred thousand times.
/// Each element was decoded to its own `String` on every `form::fields` call and every appearance
/// built — a hundred gibibytes from a file of two megabytes. Charged to one allowance of decoded
/// text (ADR 4455), the read stops and says so, under 64 MiB counted.
#[test]
fn a_list_box_naming_one_large_string_from_every_option_is_cut_by_name() {
    let outcome = hostile_shapes::in_a_child(counted(Duration::from_secs(20), 64 << 20), || {
        let widget = format!(
            "<< /Type /Annot /Subtype /Widget /FT /Ch /T (L) /Rect [0 0 100 100] /P 3 0 R \
             /DA (/Helv 12 Tf 0 g) /Opt [{}] >>",
            hostile_shapes::references(5, 100_000)
        );
        let large = format!("({})", "a".repeat(1 << 20)).into_bytes();
        let document = one_page(
            "/AcroForm << /Fields [4 0 R] >>",
            "/Annots [4 0 R]",
            vec![widget.into_bytes(), large],
        )
        .expect("the file opens");
        let page = Pages::new(&document).get(0).expect("the page");
        let fields = pdf_model::form::fields(&document, &page, &ViewState::of(&document));
        assert_eq!(fields.len(), 1, "the list box is a field");
        drop(pdf_model::interpret(&document, &page));
        assert!(
            cut(&document, "model/displayed-text-bytes"),
            "the options' cut is recorded: {:?}",
            document.cuts()
        );
    });
    outcome.assert_within_bounds();
}

/// Review 2496's B06: ten thousand options labelled `(a)`, a `/V` naming `(a)` ten thousand
/// times, and `/I` naming every option. Each value scanned every option, and each tie scanned `/I`
/// and the values chosen: 10^12 comparisons from 150 kilobytes, on every frame. Indexed by label
/// (review 2498's R08), the selection is read in well under a second.
#[test]
fn a_choice_field_of_identical_labels_selects_in_bounded_time() {
    let outcome =
        hostile_shapes::in_a_child(Bounds::new(Duration::from_secs(1), usize::MAX), || {
            const COUNT: usize = 10_000;
            let options = "(a) ".repeat(COUNT);
            let mut indices = String::new();
            for index in 0..COUNT {
                let _ = write!(indices, "{index} ");
            }
            let widget = format!(
                "<< /Type /Annot /Subtype /Widget /FT /Ch /Ff 2097152 /T (L) /Rect [0 0 100 100] \
             /P 3 0 R /DA (/Helv 12 Tf 0 g) /Opt [{options}] /V [{options}] /I [{indices}] >>"
            );
            let document = one_page(
                "/AcroForm << /Fields [4 0 R] >>",
                "/Annots [4 0 R]",
                vec![widget.into_bytes()],
            )
            .expect("the file opens");
            let page = Pages::new(&document).get(0).expect("the page");
            let fields = pdf_model::form::fields(&document, &page, &ViewState::of(&document));
            assert_eq!(fields.len(), 1, "the list box is a field");
        });
    outcome.assert_within_bounds();
}

/// Review 2496's B11: a page of 50 000 text annotations, each with its pop-up window and each a
/// reply to the last, whose window the page lists last, is read as one window holding the 49 999
/// replies, in the page's order.
///
/// **The finding's claim, linear rather than P², is a count, and is asserted where it can be
/// counted** (ADR 7477): `popup::thread` decides the threading from identities alone, generic in
/// the key, and its unit test `a_page_of_replies_to_one_note_threads_in_comparisons_linear_in_the_page`
/// counts the comparisons. A ratio of two wall times, read here before, failed under load. The
/// child's processor bound is the hostile-shape harness's guard against a read that never ends.
#[test]
fn a_page_of_replies_to_one_note_threads_into_the_note_s_window() {
    let outcome =
        hostile_shapes::in_a_child(Bounds::new(Duration::from_secs(60), usize::MAX), || {
            const NOTES: u32 = 50_000;
            // Objects from 4: each note `n` is followed by its window `n + 1`; the last note is the
            // one every other replies to.
            let host = 4 + 2 * (NOTES - 1);
            let mut objects = Vec::new();
            let mut annots = String::new();
            for at in 0..NOTES {
                let note = 4 + 2 * at;
                let window = note + 1;
                let replies = if note == host {
                    String::new()
                } else {
                    format!("/IRT {host} 0 R")
                };
                objects.push(
                    format!(
                        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /Contents (n{at}) \
                         /Popup {window} 0 R {replies} >>"
                    )
                    .into_bytes(),
                );
                objects.push(
                    format!(
                        "<< /Type /Annot /Subtype /Popup /Rect [0 0 50 50] /Parent {note} 0 R >>"
                    )
                    .into_bytes(),
                );
                let _ = write!(annots, "{note} 0 R {window} 0 R ");
            }
            let document =
                one_page("", &format!("/Annots [{annots}]"), objects).expect("the file opens");
            let page = Pages::new(&document).get(0).expect("the page");
            let popups = pdf_model::popup::popups(&document, &page, &ViewState::of(&document));
            assert_eq!(popups.len(), 1, "one window, the note's");
            let window = popups.first().expect("the note's window");
            assert_eq!(
                window.text.as_deref(),
                Some("n49999"),
                "the note's own text"
            );
            let texts: Vec<Option<&str>> = window
                .replies
                .iter()
                .map(|reply| reply.text.as_deref())
                .collect();
            let expected: Vec<String> = (0..NOTES - 1).map(|at| format!("n{at}")).collect();
            assert!(
                texts
                    .iter()
                    .copied()
                    .eq(expected.iter().map(|text| Some(text.as_str()))),
                "the replies, in the page's order: {} of them",
                texts.len()
            );
        });
    outcome.assert_within_bounds();
}

/// Review 2497's D02: a structure element whose `/K` names one element 65 536 times, whose own
/// `/K` names a third 65 536 times. Every child was resolved into its own dictionary before the
/// walk asked whether it had been reached, so one call copied the middle element 65 536 times —
/// 160 GiB from a megabyte of file. Passed over once reached (ADR 4461), the walk and the
/// children both stay under 64 MiB counted.
#[test]
fn a_structure_element_named_from_every_child_is_resolved_once() {
    let outcome = hostile_shapes::in_a_child(counted(Duration::from_secs(20), 64 << 20), || {
        let document = one_page(
            "/StructTreeRoot 4 0 R",
            "",
            vec![
                b"<< /Type /StructTreeRoot /K [5 0 R] >>".to_vec(),
                format!("<< /S /P /K [{}] >>", hostile_shapes::references(6, 65_536)).into_bytes(),
                format!(
                    "<< /S /Span /K [{}] >>",
                    hostile_shapes::references(7, 65_536)
                )
                .into_bytes(),
                b"<< /S /Span >>".to_vec(),
            ],
        )
        .expect("the file opens");
        let tree = pdf_model::structure::Tree::of(&document).expect("a structure tree");
        let walk = tree.walk(&document);
        assert_eq!(walk.items.len(), 3, "each element is reached once");
        let first = document.get(pdf_syntax::ObjectId::new(5, 0));
        let children = tree.identified_children(&document, first.as_dict());
        assert_eq!(
            children.len(),
            1,
            "one element named 65 536 times is one child"
        );
    });
    outcome.assert_within_bounds();
}

/// Review 2497's D06, the outline: 65 536 items in one `/Next` chain, each titled by one
/// mebibyte string. Each title was decoded on its own — 64 GiB from three megabytes, read at
/// open. Charged to the outline's allowance of decoded text (ADR 4455), the read stops at the cut
/// and records it, under 256 MiB counted.
#[test]
fn an_outline_whose_items_share_one_large_title_is_cut_by_name() {
    let outcome = hostile_shapes::in_a_child(counted(Duration::from_secs(20), 256 << 20), || {
        const ITEMS: u32 = 65_536;
        // Object 4 is the outline, 5 the title, the items from 6.
        let mut objects = vec![
            format!("<< /Type /Outlines /First 6 0 R /Count {ITEMS} >>").into_bytes(),
            format!("({})", "t".repeat(1 << 20)).into_bytes(),
        ];
        objects.extend(hostile_shapes::chain(6, ITEMS, |_, next| {
            let next = next.map_or_else(String::new, |next| format!("/Next {next} 0 R"));
            format!("<< /Title 5 0 R /Parent 4 0 R /Dest [3 0 R /Fit] {next} >>").into_bytes()
        }));
        let document = one_page("/Outlines 4 0 R", "", objects).expect("the file opens");
        let outline = pdf_model::outline::Outline::read(&document, &Pages::new(&document));
        assert!(
            !outline.items.is_empty(),
            "the items before the cut are read"
        );
        assert!(
            cut(&document, "model/displayed-text-bytes"),
            "the titles' cut is recorded: {:?}",
            document.cuts()
        );
    });
    outcome.assert_within_bounds();
}

/// Review 2497's D06, the threads: `/Threads` naming one thread 1024 times, its `/I /Title` one
/// mebibyte. The title was decoded once an entry; the thread is now read once, under 16 MiB.
#[test]
fn a_thread_named_from_every_threads_entry_is_read_once() {
    let outcome = hostile_shapes::in_a_child(counted(Duration::from_secs(20), 16 << 20), || {
        let document = one_page(
            &format!("/Threads [{}]", hostile_shapes::references(4, 1024)),
            "",
            vec![
                b"<< /Type /Thread /I << /Title 5 0 R >> >>".to_vec(),
                format!("({})", "t".repeat(1 << 20)).into_bytes(),
            ],
        )
        .expect("the file opens");
        let articles = pdf_model::article::Articles::read(&document);
        assert_eq!(articles.threads.len(), 1, "one thread, read once");
    });
    outcome.assert_within_bounds();
}

/// Review 2497's D08, the time: 8192 elements typed `/R0`, and a `/RoleMap` of 2^15 entries in
/// which `/R0` reaches `/P` in 48 steps. Each element's role walked the chain, resolving the map
/// at every step; walked once per type (ADR 4462), every element's role is answered within the
/// processor bound. The copy each resolution makes is review 2498's R04, not this test's.
#[test]
fn a_long_role_map_chain_is_walked_once_per_type() {
    let outcome =
        hostile_shapes::in_a_child(Bounds::new(Duration::from_secs(5), usize::MAX), || {
            let mut map = String::new();
            for step in 0..47 {
                let _ = write!(map, "/R{step} /R{} ", step + 1);
            }
            map.push_str("/R47 /P ");
            for filler in 0..(1 << 15) {
                let _ = write!(map, "/F{filler} /P ");
            }
            let kids = "<< /S /R0 >> ".repeat(8192);
            let document = one_page(
                "/StructTreeRoot 4 0 R",
                "",
                vec![
                    b"<< /Type /StructTreeRoot /K [6 0 R] /RoleMap 5 0 R >>".to_vec(),
                    format!("<< {map} >>").into_bytes(),
                    format!("<< /S /Document /K [{kids}] >>").into_bytes(),
                ],
            )
            .expect("the file opens");
            let tree = pdf_model::structure::Tree::of(&document).expect("a structure tree");
            let mut roles = std::collections::BTreeMap::new();
            for (_, child) in tree.walk(&document).items {
                if let pdf_model::structure::Child::Element(element) = child {
                    *roles
                        .entry(tree.mapped_role(&document, &element).name)
                        .or_insert(0_usize) += 1;
                }
            }
            assert_eq!(
                roles.get("P"),
                Some(&8192),
                "every /R0 maps to /P: {roles:?}"
            );
        });
    outcome.assert_within_bounds();
}

/// Review 2497's D09: a tagged page of 4096 widgets and a structure tree of 2^17 object
/// references naming them in turn, its tab order asked ten times, as ten Tab presses ask it.
/// Each answer walked the whole tree and scanned the page's annotations per item; with one walk
/// per document (ADR 4462) and sets (review 2498's R08) the ten fit the processor bound: about
/// two seconds alone and four under a full suite, where the scans took ten.
#[test]
fn a_tagged_pages_tab_order_is_asked_against_one_walk() {
    let outcome =
        hostile_shapes::in_a_child(Bounds::new(Duration::from_secs(6), usize::MAX), || {
            const WIDGETS: u32 = 4096;
            const PER_ELEMENT: u32 = 65_536;
            const ELEMENTS: u32 = 2;
            // Object 4 is the tree's root, 5 and 6 its elements, the widgets from 7.
            let first_widget = 5 + ELEMENTS;
            let mut objects = vec![
                format!(
                    "<< /Type /StructTreeRoot /K [{}] >>",
                    listed(5, 1, ELEMENTS)
                )
                .into_bytes(),
            ];
            for element in 0..ELEMENTS {
                let mut kids = String::new();
                for at in 0..PER_ELEMENT {
                    let widget = first_widget + (element * PER_ELEMENT + at) % WIDGETS;
                    let _ = write!(kids, "<< /Type /OBJR /Obj {widget} 0 R /Pg 3 0 R >> ");
                }
                objects.push(format!("<< /S /Form /K [{kids}] >>").into_bytes());
            }
            let mut annots = String::new();
            for widget in 0..WIDGETS {
                objects.push(b"<< /Type /Annot /Subtype /Widget /Rect [0 0 1 1] >>".to_vec());
                let _ = write!(annots, "{} 0 R ", first_widget + widget);
            }
            let document = one_page(
                "/StructTreeRoot 4 0 R /MarkInfo << /Marked true >>",
                &format!("/Tabs /S /Annots [{annots}]"),
                objects,
            )
            .expect("the file opens");
            let page = Pages::new(&document).get(0).expect("the page");
            let page_id = pdf_syntax::ObjectId::new(3, 0);
            let view = ViewState::of(&document);
            for _ in 0..10 {
                let order = pdf_model::tab_order::order(&document, &view, &page, page_id);
                assert_eq!(order.len(), WIDGETS as usize, "every widget in the order");
            }
        });
    outcome.assert_within_bounds();
}

/// Review 2497's D03: a file of 20 000 objects whose page tree leads nowhere, its 2000 pages
/// found by scanning. Every `Pages::new` scanned the whole file again, and a viewer makes one for
/// every page arriving on screen and every thumbnail: 2000 × 20 000. Read once per document (ADR
/// 4459), every page is asked for within the processor bound.
#[test]
fn a_page_tree_found_by_scanning_is_scanned_once() {
    let outcome =
        hostile_shapes::in_a_child(Bounds::new(Duration::from_secs(3), usize::MAX), || {
            const PAGES: u32 = 2000;
            const OBJECTS: u32 = 20_000;
            let mut objects = vec![
                b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
                b"<< /Type /Pages /Kids [] /Count 0 >>".to_vec(),
            ];
            for number in 3..=OBJECTS {
                objects.push(if number < 3 + PAGES {
                    b"<< /Type /Page /MediaBox [0 0 10 10] >>".to_vec()
                } else {
                    b"<< /Filler true >>".to_vec()
                });
            }
            let document =
                Document::open(hostile_shapes::file(&objects, 1, "")).expect("the file opens");
            for index in 0..PAGES as usize {
                assert!(
                    Pages::new(&document).get(index).is_some(),
                    "page {index} is found"
                );
            }
        });
    outcome.assert_within_bounds();
}

/// Review 2496's B09: the field table was rebuilt from nothing on every question, walking every
/// page's `/Annots` for the every-page table. A thousand pages, one field each, and the table
/// asked a thousand times, as focus changes ask it: kept beside the document (ADR 4458), the
/// walk is made once.
#[test]
fn the_field_table_is_walked_once_per_document() {
    let outcome =
        hostile_shapes::in_a_child(Bounds::new(Duration::from_secs(3), usize::MAX), || {
            const PAGES: u32 = 1000;
            // Pages from 3, each followed by its widget, which a page's `/Annots` lists and `/Fields`
            // omits, so the every-page recovery has to find it.
            let mut objects = vec![
                b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] >> >>".to_vec(),
                format!(
                    "<< /Type /Pages /Kids [{}] /Count {PAGES} >>",
                    listed(3, 2, PAGES)
                )
                .into_bytes(),
            ];
            for at in 0..PAGES {
                let page = 3 + 2 * at;
                objects.push(
                    format!(
                        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{} 0 R] >>",
                        page + 1
                    )
                    .into_bytes(),
                );
                objects.push(
                    format!(
                        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (f{at}) /Rect [0 0 1 1] \
                     /P {page} 0 R >>"
                    )
                    .into_bytes(),
                );
            }
            let document =
                Document::open(hostile_shapes::file(&objects, 1, "")).expect("the file opens");
            for _ in 0..1000 {
                let table = pdf_model::view::widgets_by_field_name(&document);
                assert_eq!(table.len(), PAGES as usize, "every page's field");
            }
        });
    outcome.assert_within_bounds();
}

/// Review 2497's D05, its last part: 65 536 page label ranges, each naming one range dictionary
/// whose `/P` is one 64 KiB string. Each range decoded the prefix for itself — four gibibytes from
/// a file under two megabytes, at open, before page one. Charged to one allowance of decoded text
/// (ADR 4455), the read stops at 2^24 bytes, keeps every range, and records the cut.
#[test]
fn page_label_ranges_naming_one_long_prefix_are_cut_by_name() {
    const RANGES: u32 = 1 << 16;
    let outcome = hostile_shapes::in_a_child(counted(Duration::from_secs(20), 64 << 20), || {
        let mut nums = String::new();
        for first in 0..RANGES {
            let _ = write!(nums, "{first} 4 0 R ");
        }
        let document = one_page(
            &format!("/PageLabels << /Nums [{nums}] >>"),
            "",
            vec![
                b"<< /S /D /P 5 0 R >>".to_vec(),
                format!("({})", "p".repeat(64 << 10)).into_bytes(),
            ],
        )
        .expect("the file opens");
        let labels = pdf_model::page_label::PageLabels::read(&document);
        assert!(labels.label(0).is_some(), "the first range is read");
        assert!(
            cut(&document, "model/displayed-text-bytes"),
            "the prefixes' cut is recorded: {:?}",
            document.cuts()
        );
    });
    outcome.assert_within_bounds();
}
