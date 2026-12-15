//! Fuzzes opening a whole document.
//!
//! The widest target: cross-reference parsing, the scan-based recovery path, object stream
//! expansion and filter decoding all run here. It is also the one that mirrors what a
//! viewer actually does with a file it was handed, so a crash here is a crash on opening
//! an attachment.
//!
//! Traversal is included because reaching the catalogue and the first page is where cycles
//! in the object graph bite, and a cycle that loops forever is as bad as a panic.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_syntax::{Document, Limits, Object};

fuzz_target!(|data: &[u8]| {
    // `Limits::DEFAULT`, the limits every window opens with: a fuzzed configuration the product
    // never ships fuzzes neither the nesting nor the sizes it does (review 2366, Z05; ADR 7774).
    let limits = Limits::DEFAULT;

    let Ok(document) = Document::open_with_limits(data.to_vec(), limits) else {
        return;
    };

    // §7.3.7's damaged dictionaries: a second scan of the file's `obj` candidates, reading each
    // one's entries as far as they are readable. It is here rather than in `object` because it
    // needs a whole file rather than one object, and it is here at all because the code has to be
    // *in* the binary for the target to test it (ADR 0264). Every input this target is given is
    // exactly the population it is about — bytes that are not a conforming file.
    let _ = document.damaged_dictionaries();

    // Opening is not enough: the object graph must also be safe to walk.
    let Ok(catalog) = document.catalog() else {
        return;
    };

    let pages = document.get_key(&catalog, "Pages");
    let Some(pages) = pages.as_dict() else { return };

    // Descend the page tree. A `/Kids` cycle must terminate by the bound rather than by
    // exhausting memory.
    let mut node = pages.clone();
    for _ in 0..16 {
        let kids = document.get_key(&node, "Kids");
        let Some(kids) = kids.as_array() else { break };
        let Some(first) = kids.first() else { break };
        let child = document.resolve(first);
        let Some(child) = child.as_dict() else { break };
        node = child.clone();
    }

    // And decode whatever content the leaf claims to have.
    match document.get_key(&node, "Contents") {
        Object::Stream(stream) => {
            let _ = document.decoded_stream_data(&stream);
        }
        Object::Array(items) => {
            for item in items.iter().take(16) {
                if let Some(stream) = document.resolve(item).as_stream() {
                    let _ = document.decoded_stream_data(stream);
                }
            }
        }
        _ => {}
    }
});
