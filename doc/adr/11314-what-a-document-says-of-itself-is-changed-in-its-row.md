# 11314 — What a document says of itself is changed in its row

Status: accepted, 2026-12-29. Builds ADR [10837](10837-title-author-and-keywords-are-changed-where-they-are-read.md). Follows ADRs 1473, 4603, 10840 and 11280. Clauses: ISO 32000-2 §14.3.2, §14.3.3,
§7.5.6. Code: `crates/pdf-model/src/metadata/stating.rs`, `crates/pdf-model/src/view/information.rs`, `crates/viewer-core/src/viewer/editing.rs`, `crates/viewer-host/src/about.rs`.

## The question

A file says its title in two places, and only the file system faces could change them. What is an edit of it in a window, and who writes it?

## Decision

1. **The writer is one, and it stands in `pdf-model`.** What `quorra-transform` and the file faces used moves from `pdf-transform` to `metadata::stating`, and the save of a window calls it too. It writes both places,
   and leaves out of a file of version 2.0 the entries that version retires (ADR 1473).
2. **An edit is an entry of the log**: `Edit::SetInformation` says one entry or takes it out, `Edit::TakeOutMetadata` takes one property out of the packet. `ViewState` holds what was said beside the
   document, which is not changed. An undo says what it takes back, *What I Changed* lists it, and the update a save appends carries it.
3. **What cannot be written is refused as it is typed**, with the writer's reason, and not at the save: a packet that cannot be read is not replaced by one that says less.
4. **In *About* the four are rows one types in.** A press or Enter opens the line, Enter says it, Escape leaves it, and going elsewhere says what was typed. An empty line takes the entry out. A row with nothing
   says *nothing yet*, so that it can be found.
5. **Where the two places differ, both stand under the field** with *This file says two things. Which is right?*, and a press on one writes it to both.
6. ***Take the Title from the Page*** stands under a title that is empty or a file's name. It puts the first page's largest line into the field and says nothing of the document: the line is a guess, and Enter takes it.
   It is offered while the first page is in sight, since reading a page for it that nobody looks at would cost time nobody asked for.
7. ***All That Is Known About This File*** is every entry and every property once, in words. Each can be taken out by itself. *Save This List* writes a text beside the document, named after it, over nothing that is
   there.
8. **The title bar and the tab follow** what is said, where the document asks for its title there.
9. **The confined windows** carry the same edits over their protocol. Their panels show what is there and do not change it yet.
10. **The C interface** reads the line to offer with `quorra_title_on_the_page`, and its list of properties stays what it was.

## What it costs

The answer to *Properties* is made anew after such an edit and at no other time. A frame costs a comparison of two numbers.

## Not chosen

- **A dialogue of properties.** It would show again what the panel shows.
- **The title written as soon as it is offered.** The largest line of a page is often a company's name.
- **To replace a packet that cannot be read.** It holds things this program would then have thrown away unread.
