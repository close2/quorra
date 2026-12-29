# 11292 — What is never written into the list of what is not saved

Status: accepted, 2026-12-29. Completes ADR 10983 point 4. Clause: ISO 32000-2 §12.7.5.3, Table 231 bit 14. Code: `KeptEdits::hides`, `left_unsaved::Consent`.

## Decision

1. **A document opened with a password has no list unless the person says so.** At its first change that would be written down, one line says that the changes
   would be gone and why, with *Keep Them Anyway*. Said once for the sitting, kept in no setting: the next such document is another one's secret.
2. **The document's password is in no list, with or without that word.** No command that carries one is recorded.
3. **What is typed into a field that hides it is in no list either** (Table 231 bit 14: such text "should not be echoed visibly to the screen"). The command stays,
   without its words, so that the order of the others is as it was, and it is not made again. The offer says that something of the kind was typed, and the
   window says after it that it has to be typed again.
4. **Where the page in front does not say whether a field hides its text, it is taken to.** Words left out are typed again; words written down cannot be taken
   back.

The line is the person's own state and not the document's: nothing the document says turns the list on or off.
