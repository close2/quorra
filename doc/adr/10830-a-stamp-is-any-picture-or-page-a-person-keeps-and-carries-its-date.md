# 10830 — A stamp is any picture or page a person keeps, and carries its date

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3459. Clauses: ISO 32000-2 §12.5.5, §12.5.6.12, §12.7.8.

## Context

**Elsewhere.** A tool with a drop-down of stamps, the present one under the pointer, a click puts it [X-stamp]. Acrobat: from a PDF or picture, a
category and a name [A-stamp]. PDF-XChange: also from what is marked on a page, turned and sized with handles [X-stamp]. Bluebeam keeps them in the
tool chest [B-chest].

**How it goes wrong.** Making one's own is a dialogue in a dialogue. The clause's own names (*Approved*, *Draft*, …) have no picture prescribed, so
every program draws its own.

**Better in a specialised tool.** Bluebeam: any thing on the page goes into a set by its menu, and comes back as an exact copy (*drawing mode*)
[B-modes].

**Ours.** Stamps in files are drawn. None is made.

## Decision

1. ***Stamp*** in the tools of 10828, with a drop-down of the person's stamps as pictures, the last on top; it hangs on the pointer half seen, a click
   puts it, the wheel with Ctrl sizes it.
2. **Making one**: drop a picture or a PDF on the drop-down; or *Keep as stamp* in the menu of anything held (10810, 10831). Its name is the file's.
3. **Words we bring**: the fourteen names of the clause, set in one plain frame in the window's language, written with the clause's name, so that
   other programs know them. Our artwork is a choice and is said to be one.
4. **Fields in a stamp**: a stamp's picture may be a text with `date`, `name`, `file`, filled when it is put down, in the person's own way of writing
   dates; name from the setting that exists (`crates/viewer-host/src/preferences.rs:46`). The date stands in the mark as words, not as something that
   changes later.
5. **A stamp is not a signature**, and nothing says it is. The picture of a signature kept as a stamp is asked about once: *This does not sign
   anything* with a way to round 3460's signing.
6. Its appearance is the picture or the page as a form (§12.5.5), so it looks the same elsewhere. Table 184's `/IT` says which it is, `StampImage` or
   `StampSnapshot`, and then `/Name` is left out, as the table demands.

**Systems.** Where the pictures are kept: each system's place for a program's data.

**Beneath.** An annotation whose appearance is a picture; for a PDF, a page as a form (10826). **Size:** 2 rounds.

**Scope.** In scope: an annotation.

**Left to the owner.** The plain frame's look.

## Not chosen

*Scripts in stamps*: a date and a name are what they are used for. *A shop of stamps.*
