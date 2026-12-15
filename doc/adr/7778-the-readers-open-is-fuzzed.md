# 7778 — The reader's open is fuzzed

Session 2946. Status: **accepted**. Answers 2366-Z04. Context: ISO 32000-2 §12.4.2, §12.3.3, §7.9.6,
§7.9.7; `viewer_core::Viewer`; `fuzz/fuzz_targets/fetched_import.rs`.

## Decision

A target `open`: the fuzzed file handed to `Viewer::handle(Command::Open)` as a host hands one, then
the page count, each page's label and geometry up to 64, and the outline, layers, attachments,
external files, collection, articles, properties, opening, preferences, signatures and fields.

Its one assertion beyond "no panic": **the label the viewer gives page i equals
`PageLabels::read(&document).label(i)`** over the same bytes opened by `pdf_syntax` under
`Limits::DEFAULT`, which is what the viewer opens with — a viewer answering differently would show
a label the file does not state. **A portfolio is outside the comparison**: §12.3.5.1's `/D` names
the embedded document shown first, and the viewer presents that one, so its labels are that
document's. The first run found this on a real portfolio whose cover states `/PageLabels` nowhere
and whose initial document labels its page `1`: the harness's property was wrong, not the viewer,
and the file is kept as a seed. Seeds: `seed_page.py`'s `open` arm, one document of each file
structure and each set of the entries read beyond page one.
