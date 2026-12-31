# 11491 — A print of what is no longer what was signed waits for a word

Status: accepted, 2026-12-31. Builds point 6 of ADR 11106, but for the sentence of the help. Clauses: ISO 32000-2 §12.8.1.
Code: `message_line::on_paper`, `printing::on_paper::OnPaper`, `native_window/saves.rs`.

## Context

The line over the page says that a document was changed after somebody signed it. Paper has no line. Whoever gets the sheet sees a signature's picture and a page the signer never saw.

## Decision

1. **The print waits, and the line asks**: *Nothing is printed yet: this is not what Anna Berg signed any more*, with *Show What Was Signed* and *Print Anyway*. This is how the
   first save asks where it goes (ADR 11288), so it is the same in every window, and no toolkit's print dialogue is taken apart for it.
2. **What was signed is shown before it is printed.** It opens in its tab, and the line there offers *Print…*. A person sees the page that will be on the paper, which a button that
   printed at once would not let them.
3. **It is asked once for a document**, and only where the signature fits what it is for and something was changed that the signers do not allow. A filled field of a certified form is
   not asked about, and where nobody knows what was signed there is nothing to offer.
4. **Nothing waits for a check.** A print asked for before the signatures were looked at goes on: the line says *not checked* no longer than a moment, and a print key that sometimes does
   nothing would be worse.

## Left open

What the person changed themselves and has not saved is not asked about; they know of it. Full screen has no line, and a print from there goes on. The help does not say yet that a picture
of a screen proves nothing. The windows whose document is read in a locked process do not ask.
