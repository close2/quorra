# 10923 — Many documents are signed in one go, with a look at each, and a company seals without a window

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3460. Clauses: ISO 32000-2 §12.8.3.4; ETSI EN 319 142-1.

## Context

**Elsewhere.** PDF Studio: a list of files or folders, a folder for the results, a pattern for names [Q-batch]. Autofirma has it as a command
[V-auto]. In Acrobat's pages read: nothing. Acrobat Sign has seals for companies [A-cloud].

**How it goes wrong.** Forty files signed unread. The PIN forty times, or once for an unknown number. The tenth fails, and which were signed?

**Better in a specialised tool.** The EU service signs many documents, and seals on a server [D-demo].

**Ours.** Nothing. `quorra-transform` has the shape for work without a window.

## Decision

1. ***Sign several …***: files are dropped on the sheet of 10917. Left the list, right the page. The arrows go from one to the next, and a grey
   dot turns full for each one looked at.
2. **The button counts**: *Sign 40 documents*, and below it *12 of them you have not looked at*. It is said and not forbidden.
3. **One PIN for the lot, with the number in the question**: *for 40 signatures*. Where a card wants it each time, that is said beforehand.
4. **The place**: in the field of the same name, else at the same place as in the first, else not on the page.
5. **Each file is finished by itself.** At the end *38 signed, 2 not*, the two on top with the reason and *Again*. Nothing signed is thrown away.
6. **A company's seal**: `quorra-transform sign --identity … --policy … IN OUT`, the key in a card, a module or a cloud (10924), never on a
   command line; a line of log for each document with its digest. A seal is a certificate for an organisation, and is shown so (10908).

**Systems.** Without a window: a service's identity on Windows, a socket for the module on Linux. **Beneath.** 10917's writer. **Size:** 1 round
for the window, 1 for the command.

**Scope.** As 10917. **Left to the owner.** Nothing.

## Not chosen

*A watched folder that signs whatever falls in*: a signature is a decision; for a seal the command and the system's own timer do it. *Signing
without a list.*
