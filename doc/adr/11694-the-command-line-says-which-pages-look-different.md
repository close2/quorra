# 11694 — The command line says which pages of an archive look different

Status: accepted and built. Session 3559. Carries out point 4 of ADR 11054.
Code: `crates/quorra-transform/src/bin/quorra-transform/changes.rs`, `crates/pdf-archive-convert/src/facts/seen.rs`.

## Decision

**`archive … --show-changes`** holds the written archive against the document and says on standard error how many pages look different, and for each in how many places,
the largest first, and whether a loss announced it. Standard output keeps the listing or the JSON.

**The exit status is settled before the first page is compared**, and nothing found changes it. With `-o -` there is no file to compare, which is a mistake in the
command.

**Announced** means: a loss whose sentence tells a person that a page may look different, and that names the page, or names none, or names so many that its list was cut
before it. `Loss::may_be_seen` is that set, and a test holds it against the sentences.

## What it found

At `as-shown`, over the first documents of the corpora in `doc/` and then all of those under a megabyte and a half: five of some three hundred had a page that looked
different and was not announced, all from one cause, which is ADR 11696's.
