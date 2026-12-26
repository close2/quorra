# 10227 — What a person has open is asked for its pages one way

Session 3331. Status: **accepted**. Context: ISO 32000-2 §12.7.8.3.3, §7.7.3, §12.5.1 (Table 31's
`/Tabs`), Table 197, §12.7.6.2 (Table 240 bit 8); ADRs 6205, 9694, 10082; findings 3329-C01,
3329-C02, 3329-C04.
Code: `crates/pdf-model/src/view/added_pages.rs` (`ViewState::pages_of`),
`crates/pdf-model/src/page.rs` (`AddedPage`), `crates/viewer-core/src/open/pages.rs` (`Open::pages`,
`Open::index_of`).
Test: `crates/viewer-core/tests/one_way_to_ask_for_a_page.rs`,
`crates/viewer-core/tests/named_pages_and_threads.rs`, `crates/pdf-model/tests/submission.rs`.

## The problem

An import adds a page. The document is immutable, so the page tree does not hold it, and `Pages`,
which reads the tree, answered that there is no such page. One function knew better, `Open::page`,
and whoever drew the page asked it. Whoever wanted to know anything else of a page asked `Pages`:
the tab key found no field on it, its fields' `/PO` was not performed, a script's focus on its
field turned no page, a link on it went nowhere, a submission left its comments out. Each was
silent, because "there is no such page" is an answer.

## The alternatives

- **Mend the callers that were found.** Nothing tells the author of the next one.
- **Put the page in the tree** through the supplement. The tree's nodes are the producer's objects,
  and a supplement holds none of those: it would be a changed document under the numbers of the
  file, which every comparison with the file rests on not happening.
- **Another type for the pages of what is open.** The functions that take `&Pages` — a destination's
  page, a structure element's, an action's — would each need a second form.
- **The same type, made the other way.** Taken.

## The decision

**`ViewState::pages_of(document)` is the pages a person has open**, as a `Pages`: the tree's, and
after them each one an import added. `len`, `get`, `every`, `index_of` and `indices` all count
them, so a function that takes `&Pages` answers for an added page without knowing there are any.
In `viewer-core` it is `Open::pages`. `ViewState::appended_page` is gone: `get` is what it was.

**`Pages::new` is the pages of a file**, and a test reads the sources of `viewer-core`,
`viewer-host` and the view state and holds every use of it to a list, each with its reason. It
fails for a new one. It is a search for a spelling, which is cheap and can be got round; a type
could not be, and would cost a second form of every function above.

What was looked at, and what stands:

| place | asks now | because |
|---|---|---|
| `viewer-core` tab key, page events, visibility, posters, rich media, transitions, presentation steps, thumbnails, logical selection, links and actions, fragments, a script's focus | what is open | a page is a page there |
| view state: comments, markup, scripts' page count, words, page states, page turns, page events, a script's page turn; the submission's annotations | what is open | the same |
| `Open::outline`, `Open::page_indices`, the scripts' bookmarks | the file | the outline is the file's; `Open::index_of` asks for added pages after the tree |
| opening a document, `Preparation` | the file | nothing can have been added |
| replacements, embedded and remote files, previews of attachments | the file | another file, open nowhere |
| `notes.rs` | the file | whether the file's own tree was readable |
| reading templates to import | the file | what is imported from, this file or a second |
| the save's splice | the file | the tree the added pages are written into |
| field recovery over every page | the file | an added page's fields are listed by the form that came with it |
| filing an attachment, §12.6.4.5's document parts, page labels, output intents, the archive and transform crates | the file | they are about the file's own objects, or have no view state |
| `viewer-host`, the toolkits, the C interface | neither | none constructs `Pages`; each asks the viewer |

**A page made from a template of this document has no object of its own**, and so no identity:
`Page::id` is none, and `index_of` does not take the template for it. The tab order needs the
identity only for `/Tabs` `/S`, where a page that no structure element has content on is in the
array's order; it takes an optional one, and the fields of such a page are stops too.

## Consequences

- A document nothing was added to pays one empty list.
- Two copies of one template of this document name the same annotations, so a focus on one is a
  focus on both until the save gives them objects. That was so for every other question.
