# 10104 — An envelope tells a file without a page from one whose pages are missing, and takes any name

Status: accepted, 2026-12-25. Context: ISO 32000-2 §7.7.3.2 and §7.11.4; the owner's `doc/questions/A775` and `A2750`. Amends ADR
10022. Code: `crates/pdf-archive-convert/src/envelope.rs`, `crates/pdf-transform/src/lib.rs`. Tests: `tests/envelope.rs`.

## The question

A file cut short on its way states five pages and holds none. The page said "there is nothing in it to show", and told the person to ask
for the document that was meant. And a Japanese name of 86 characters is 258 bytes: such a file got no envelope at all.

## Decision

**Two fixed sentences for the third kind of file.** One states no page. The other states pages of which none could be found, and what it
needs is the same file again. `doc/scope-ratifications.md` allows the page its fixed words and nothing else, so the number of pages is
in the report and not on the page.

**The name is bounded by 255 units of UTF-16**, which is how NTFS and exFAT count a name. A longer one is cut between two
characters and keeps its extension. The page says that it was cut, and the report from how many characters. A name is no
reason to leave a file without its envelope.
