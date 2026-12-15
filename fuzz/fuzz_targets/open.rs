//! Fuzzes the reader's own open: a fuzzed file handed to `viewer_core::Viewer` the way a host hands
//! it one, then the questions a window asks of an open document beyond page one's content (review
//! 2366, Z04).
//!
//! `document` walks the catalogue and the first page chain, `page` interprets page one, and
//! neither reaches what the viewer reads on every open and on first use: §12.4.2's page-label
//! number tree, §12.3.3's outline, §7.9.6's and §7.9.7's name and number trees under the
//! attachments, the articles and the collection, the document's properties and preferences, and
//! the signatures' sentences. Here every one of them runs on fuzzed bytes, under the limits the
//! viewer opens with (`Limits::DEFAULT`).
//!
//! Properties: no panic, no unbounded loop, and **the label the viewer gives a page is the one
//! §12.4.2's tree gives it**: `PageLabels::read` over the same bytes opened by `pdf_syntax` is the
//! reading, and a viewer that answered differently would be showing a label the file does not
//! state — except in a portfolio, whose initial document the viewer presents (§12.3.5.1).

#![no_main]

use libfuzzer_sys::fuzz_target;
use viewer_core::{Answer, Command, DocumentId, Event, Query, Viewer};

/// The pages whose labels are asked: a label lookup walks the number tree once per page, and a
/// file of many pages says nothing new about the tree past its first ranges.
const MOST_LABELS: usize = 64;

fuzz_target!(|data: &[u8]| {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let failed = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: data.to_vec().into(),
            password: None,
            fragment: None,
        })
        .any(|event| matches!(event, Event::OpenFailed { .. }));
    if failed {
        return;
    }
    let Answer::Count(pages) = viewer.query(Query::PageCount) else {
        return;
    };
    // A portfolio is the exception: §12.3.5.1's `/D` names the embedded document shown first, and
    // the viewer presents that one, so its labels are that document's tree and not the cover's.
    let reading =
        pdf_syntax::Document::open_with_limits(data.to_vec(), pdf_syntax::Limits::DEFAULT)
            .ok()
            .filter(|document| {
                document.catalog().is_ok_and(|catalog| {
                    document.get_key(&catalog, "Collection").as_dict().is_none()
                })
            })
            .map(|document| pdf_model::page_label::PageLabels::read(&document));
    for index in 0..pages.min(MOST_LABELS) {
        let shown = match viewer.query(Query::PageLabel(index)) {
            Answer::Label(label) => Some(label),
            _ => None,
        };
        if let Some(labels) = &reading {
            assert_eq!(
                shown,
                labels.label(index),
                "page {index}'s label is not the one its number tree states"
            );
        }
        let _ = viewer.query(Query::PageGeometry(index));
    }
    for query in [
        Query::Outline,
        Query::Layers,
        Query::Attachments,
        Query::ExternalFiles,
        Query::Collection,
        Query::Articles,
        Query::Properties,
        Query::Opening,
        Query::Preferences,
        Query::Signatures,
        Query::Fields,
    ] {
        let _ = viewer.query(query);
    }
});
