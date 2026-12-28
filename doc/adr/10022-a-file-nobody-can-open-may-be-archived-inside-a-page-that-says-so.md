# 10022 — A file nobody can open may be archived inside a page that says so

> **Amended by ADRs 10104 and 10287**: a file whose stated pages are missing has a sentence of its own, and a name past 255 units of UTF-16 is cut and not refused; the file inside is dated by its file system.
> **Amended by ADR 10627**: an envelope is also written for a file encrypted for a certificate, for one encrypted by a method this program does not know, and for one whose list of pages cannot be read.

Status: accepted, 2026-12-24. Context: ISO 19005-4 sections 6.9 and Annex A (level F); ISO 32000-2 §7.6.4, §7.7.3.2 and §7.11.4;
the owner's `doc/questions/A2750`. Code: `crates/pdf-archive-convert/src/envelope.rs`, `config.rs`, `crates/pdf-transform/src/lib.rs`.
Tests: `tests/envelope.rs`, `crates/quorra-transform/tests/profiles.rs`.

## The question

A file whose password nobody has, a file that is no PDF, and a PDF without a page all end in a refusal. That is right: there is
nothing to draw. A company that owes one archive file for each arrival still has nothing to file. May the program write one?

## Decision

**Yes, where a profile asks for it, and no shipped profile does.** `[profile] unopenable-source = "envelope"`. The output is a
PDF/A-4f file of one page. The page says what arrived: the file's name, its size, its SHA-256, and why it was not opened. The file is
attached unchanged.

- **It is not a conversion.** The document stays refused, the report says that it needs a person, and the exit status is 5, that of
  a run that refused a document though it wrote something.
- **Only at 4f**, the one target whose files may carry any file. At another target the envelope is refused by name beside the
  document's own refusal. The target is known only when the file is met, so the profile itself reads at every target.
- **The words are the program's** and no profile can add to them: the facts above and one of three fixed sentences. The page is
  laid out as the statement of a conversion's losses is. `doc/scope-ratifications.md` bounds the exception.
- **The file is untrusted and is never opened again.** It is measured, digested and copied. Its name is cleaned as an attachment's
  is. It is at most 256 MiB, asked before it is read.
- The envelope goes through the converter's own check like any output, so one that did not conform would not be written.

A PDF whose page tree holds no page, `/Count 0`, was converted to an archive of no page. It is refused now, in the words of the
third kind of file, with or without an envelope.

## Not in it

A file encrypted for a certificate nobody here holds, one under a handler this program does not know, and one of which no
structure can be read are not among the three kinds the owner answered for. They stay refused; `doc/questions/Q2783` asks.
A list of passwords and the file kept beside the archive are the question's other two ways and are built apart.

## Not taken

- *An envelope as the last step of a profile's problem.* None of the three is a requirement a document fails; the refusal comes before
  any is judged. A key of the profile's own says so.
- *Exit status 0.* The arrival would drop out of the list somebody works through.
