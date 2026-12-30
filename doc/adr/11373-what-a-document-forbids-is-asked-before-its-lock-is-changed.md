# 11373 — What a document forbids is asked before its lock is changed

Status: accepted, 2026-12-30. Carries out ADR 11063 point 5 in the windows. Clause: ISO 32000-2 §7.6.4.2. Code: `viewer_core::Viewer::allowed`, `viewer_host::locked::Told`.

## Decision

1. **To change a document's lock is to change the document**: another password, or none, sets what every later reader may do. So the operation asked about is the one of Table 22's bit 4, and a person who opened it with the owner's
   password is asked nothing.
2. **The reader's level decides** (`CLAUDE.md`, principle 3). *Off*: nothing is said. *Warn* and *ask*: the dialogue says that whoever made the document asks that nobody changes it and that it is for the person to decide; the
   dialogue's own button is the yes, for a second question on top of one that is already open would ask the same thing. *On*: nothing is opened, and the line has the reason, as for every other command.
3. **`Viewer::allowed` says which of the four it is without doing anything**: freely, warned, asked, or refused with the reasons. A host that builds its own dialogue needs the answer before the operation.
4. **Taking off a password needs one that opens the document**, and the document is open. Where it opened without one, *Save a Copy without a Password…* is dimmed and says so; `protect --none` still writes such a copy,
   without its restrictions, where a file is encrypted under the empty password.

## Not chosen

*An operation of its own for the lock*: Table 22 has no bit for it, and a name of ours would look like one of the document's.
