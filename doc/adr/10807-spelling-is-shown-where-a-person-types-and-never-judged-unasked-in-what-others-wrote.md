# 10807 — Spelling is shown where a person types, and never judged unasked in what others wrote

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §14.9.2. Touches 10800, 10805 and the comments.

## Context

**Elsewhere.** Acrobat: a dialogue for comments, fields and text, a list of accepted words [A-spell]. FlexiPDF: F7, the whole document too, *Change*,
*Change all*, *Add*, and a link to choose the language [S-spell]. PDFelement: a red wave while one types, a right click for proposals [W-guide].
Bluebeam checks marks and fields, and can *mark* mistakes in the page as comments [B-menu].

**How it goes wrong.** A scanned or badly mapped text is all mistakes [S-spell]; checking in the wrong language is worse than none.

**Better in a specialised tool.** The systems' own text fields. On macOS a red line, a control-click, *Ignore* and *Learn*, the same in every program
[P-macspell]; Windows offers its checker and the person's word list to any program [P-winspell]; on Linux Enchant stands in front of whatever checker
is installed [P-enchant].

**Ours.** Nothing. The language of the typed text is a setting (`crates/viewer-host/src/preferences.rs:46`), and the document's own language is read
(§14.9.2).

## Decision

1. **A wave under words the person typed**: notes, free text, fields that do not forbid it, and lines of the page once changed. Right click: up to
   five proposals, *Add to dictionary*, *Ignore here*.
2. **The page others wrote is not waved.** *Check spelling…* in the Edit heading goes through it on demand as a list in the side panel, in 10802's
   form; each proposal can be taken as an edit or as a *correction mark* (10829). Pages whose text has no reliable reading are left out and counted.
3. **The language** is the one the text states (§14.9.2), then the person's setting. If there is no dictionary for it, the panel says so and nothing
   is waved.
4. **The dictionary is the system's**: the spell service on macOS and Windows, Enchant through a broker on Linux. We carry none, and no word is sent
   anywhere.
5. The words added are the person's, kept by the system where it does that.

**Systems.** As in 4. The GTK window can use its toolkit's checker for its own text fields.

**Beneath.** A port in `viewer-host`, one answer for each word list. Enchant is a C library in the host, outside the sandbox, fed with words from a
document: it needs a line in `doc/stack.md` and its reason in writing. **Size:** 3 rounds.

**Scope.** None.

**Left to the owner.** The C dependency on Linux; the pure Rust readers of Hunspell files would need study first.

## Not chosen

*Waves over the whole page*: a reader opens a page to read it. *A service on the network*: the words are the document's.
