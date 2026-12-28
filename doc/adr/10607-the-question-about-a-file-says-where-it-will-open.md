# 10607 — The question about a file says where it will open

Status: accepted. Session 3412. Finding 3194-O09. Clauses: ISO 32000-2 §12.6.4.3 (Table 203), §12.6.4.4 (Table 204), §12.6.4.6 (Table 207), §12.6.4.7.
Amends ADR 1335.

## Context

Before a file a link names is opened, a person is asked, and the question says whether the file opens beside the document or in its place. For
an article thread in another file, and for the outer file of an embedded go-to, it said "in place" where the file opened beside. Where the
document had unsaved edits the reason given was a new window the link had not asked for. And a link that states `/NewWindow false` out of
such a document was asked about although it was then declined whatever the person said.

## Decision

1. The event says "beside" where the action asks for a new window, and where it states no preference and the document holds edits no save has
   written. A thread action has no such entry and counts as stating no preference.
2. The sentence names both reasons for an action that may state one. The event does not say which it was.
3. A go-to with `/NewWindow false` out of a document with unsaved edits is declined before the question, and the reason is said. A launch is not: Table 207
   has the entry ignored where the file is no PDF, which only its bytes tell. Its file is asked for, a PDF is then declined with the reason, and anything
   else goes to the host. The question about such a launch says "in its place", which holds for no PDF as long as the edits are unsaved.

## Not chosen

*Declining before the question where the host has offered no name for a second document.* The finding asked for it. Every host offers the name together with
the file, after the question, so this would decline every such link.
