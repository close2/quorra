# 10827 — The numbers a reader sees for pages are set on the pages themselves

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §12.4.2 (Table 161), §7.9.7. Stands on 10822 only for its place in the window.

## Context

**Elsewhere.** Acrobat: thumbnails, *Page labels*, a dialogue: pages from, to, *begin new section*, style, prefix, start, or *extend the section
before* [A-labels]. PDF-XChange similar, in a dialogue for page numbers [X-pages]. It changes what the program shows, not what is printed on the page.

**How it goes wrong.** Few people know it exists; they add printed numbers and still have to go to 27 for page 15. The dialogue speaks of sections.

**Better in a specialised tool.** *Not found.*

**Ours.** Labels are read and shown, and one can go to a page by them (`crates/pdf-model/src/page_label.rs`). Split and merge write them.

## Decision

1. **In the grid and the Pages panel the number under a page is a field**: click it, type `1` under the page where the text begins, and all after it
   count on, until the next that was typed. `i` under the first page counts in Roman numerals up to there; `A-1` gives a prefix and counts. That
   covers the three things people want.
2. **What will change is shown pale** under the pages while one types; Enter keeps, Escape leaves.
3. A page where counting begins has a small mark; Delete there takes the beginning away.
4. ***Read them from the pages***: where a number stands at the same place on most pages (10815's twins), the panel offers *The pages say 1 to 312.
   Use these numbers?* once, in a line, and never again if one closes it.
5. Written as the number tree of Table 161, whole, as an edit: the tree is small.

**Systems.** None.

**Beneath.** A writer of the number tree as an edit; `split.rs` and `merge.rs` have one. **Size:** 1 round, 1 for the fourth point.

**Scope.** Not a mark on a page. As 10819: ask once.

**Left to the owner.** That reading.

## Not chosen

*The dialogue with sections*: the clause's words, not a person's. *Printing the labels on the page* here: that is 10820, and it offers these as `#`.
