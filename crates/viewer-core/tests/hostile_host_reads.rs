//! What a hostile file can make the window's own reads do on a page turn, run alone in a child
//! process under a processor-time bound (review 2498's harness C8, ADR 4325; R12).

#[path = "../../../tools/conformance/test-support/hostile_shapes.rs"]
mod hostile_shapes;

use std::fmt::Write as _;
use std::time::Duration;

use hostile_shapes::Bounds;
use pdf_model::destination::destinations_resolved;
use viewer_core::{Command, DocumentId, Event, PageTarget, Viewer};

const DOCUMENT: DocumentId = DocumentId(1);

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

/// Review 2497's D11, the time: an outline of 1024 items, each a go-to whose §12.3.2.3 structure
/// destination names one element whose page is stated only by the last of its 500 children.
/// Every turn resolved every item's destination, searching the element for its page each time,
/// to find the section the title bar names. Resolved once beside the outline by the preparation
/// (ADR 4460), the preparation resolves each item's destination once and ten turns after it
/// resolve none, counted on this thread by `pdf_model::destination::destinations_resolved` rather
/// than timed against the preparation, which raced the machine (ADR 8726). The processor-time
/// bound around the child is the hang guard, not the claim (ADR 5021).
#[test]
fn a_page_turn_names_its_section_without_resolving_the_outline_again() {
    let outcome =
        hostile_shapes::in_a_child(Bounds::new(Duration::from_secs(60), usize::MAX), || {
            const PAGES: u32 = 16;
            const ITEMS: u32 = 1024;
            const CHILDREN: usize = 500;
            // 1 the catalog, 2 the page tree, 3 the outline, 4 the structure tree, 5 its element,
            // the pages from 6, the items after.
            let first_page = 6;
            let first_item = first_page + PAGES;
            let mut children = "<< /S /Span >> ".repeat(CHILDREN - 1);
            let _ = write!(children, "<< /S /Span /Pg {} 0 R /K 0 >>", first_page + 3);
            let mut objects = vec![
                b"<< /Type /Catalog /Pages 2 0 R /Outlines 3 0 R /StructTreeRoot 4 0 R >>".to_vec(),
                format!(
                    "<< /Type /Pages /Kids [{}] /Count {PAGES} >>",
                    listed(first_page, 1, PAGES)
                )
                .into_bytes(),
                format!("<< /Type /Outlines /First {first_item} 0 R /Count {ITEMS} >>")
                    .into_bytes(),
                b"<< /Type /StructTreeRoot /K [5 0 R] >>".to_vec(),
                format!("<< /S /Sect /P 4 0 R /K [{children}] >>").into_bytes(),
            ];
            for _ in 0..PAGES {
                objects.push(b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_vec());
            }
            objects.extend(hostile_shapes::chain(first_item, ITEMS, |number, next| {
                let next = next.map_or_else(String::new, |next| format!("/Next {next} 0 R"));
                format!(
                    "<< /Title (S{number}) /Parent 3 0 R /A << /S /GoTo /D [{first_page} 0 R /Fit] \
                 /SD [5 0 R /Fit] >> {next} >>"
                )
                .into_bytes()
            }));
            let mut viewer = Viewer::new(600, 800, 1.0);
            viewer
                .handle(Command::Open {
                    id: DOCUMENT,
                    bytes: hostile_shapes::file(&objects, 1, "").into(),
                    password: None,
                    fragment: None,
                })
                .for_each(drop);
            let preparation = viewer.preparation().expect("the outline is still to read");
            let before = destinations_resolved();
            let prepared = preparation.run();
            assert_eq!(
                destinations_resolved() - before,
                ITEMS as usize,
                "the preparation resolves each item's destination once"
            );
            viewer.prepared(prepared).for_each(drop);
            let before = destinations_resolved();
            for index in 4..=13 {
                let events: Vec<Event> = viewer
                    .handle(Command::GoTo(PageTarget::Index(index)))
                    .collect();
                assert!(
                    events.iter().any(|event| matches!(
                        event,
                        Event::PageChanged {
                            section: Some(_),
                            ..
                        }
                    )),
                    "the turn to page {index} names its section"
                );
            }
            assert_eq!(
                destinations_resolved() - before,
                0,
                "ten turns name their sections without resolving the outline again"
            );
        });
    outcome.assert_within_bounds();
}
