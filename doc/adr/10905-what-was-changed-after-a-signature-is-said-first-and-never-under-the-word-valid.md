# 10905 — What was changed after a signature is said first, and never under the word valid

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3460. Clauses: ISO 32000-2 §12.8.1, §12.8.2.2, §7.5.6.

Amends the words of ADR 3937, not its verdict.

## Context

**Elsewhere.** Foxit: an icon of its own, and a list of changes [F-valid, F-version]. Acrobat: *with unsigned changes after the last signature*
[A-forum]. LibreOffice: *partially signed*. Firefox knows it, by its source, and shows nothing [M-panel] (seen).

**How it goes wrong.** This is the incremental saving attack [K-isa]: append a new page, leave the signature whole. Many of the programs tried in
2018 fell to it [K-2018].

**Better in a specialised tool.** The EU service compares **pictures**: the signed version's page against the present one's [D-doc]. No list of
permitted objects can be tricked past that.

**Ours.** The word *valid* is about the signed revision, by ADR 3937. The sentence goes on *the document has not changed since it was signed*
(`crates/viewer-core/src/notes.rs:4109`), also over a page whose sum was replaced (finding F1). The count of changed objects stands far below, as
*a change this program will not put a name to*.

## Decision

1. **Two statements, never one**: about the signed version (*whole*, *broken*), and about this page (*what was signed*, *changed since*). The line
   leads with the page.
2. **How loud a change is said, and in which words**, is ADR 11105: quiet, told or loud, by what it does to a reader. A comment that covers nothing is told and not
   warned of; a value unlike its picture is loud, though its kind is permitted.
3. **Where the change is**, is found by ADR 11103: objects choose the pages; strokes, words and drawn pictures, comments included, show the place. Pictures alone
   miss white text on white and a script. It is shown by the layer of ADR 11102, against every signature that holds (ADR 11104).
4. **Unnamed is never called harmless.**
5. The line is amber and not red: nobody broke a signature, and the signed version is a click away (10906).

**Systems.** None. **Beneath.** `Compared` (`notes.rs:3225`). **Size:** 1 round, which mends F1; the rest is in ADRs 11103 to 11105.

**Scope.** In scope. **Left to the owner.** F1 ahead of the plan?

**In charge.** This ADR for the two statements; ADRs 11103 to 11105 for finding, baseline and loudness.

## Not chosen

*Calling the signature invalid*: §12.8.1 has it cover its bytes, and those are whole. *Red*: a comment by a colleague is no forgery. *Pictures
only*: a hidden change matters to a machine that reads the file.
