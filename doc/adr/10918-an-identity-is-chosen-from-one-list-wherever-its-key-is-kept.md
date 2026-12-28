# 10918 — An identity is chosen from one list, wherever its key is kept

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3460. Clauses: RFC 5280 section 4.2.1.3; ISO 32000-2
§12.8.3.4.

## Context

**Elsewhere.** A list in the signing dialogue: files, Windows' store, cards by a PKCS#11 driver, roaming, cloud [A-sign, A-plan, A-roam].
PDF-XChange: *system store or the local computer* [X-opts]. Nitro on a Mac: the keychain, which asks for leave [N-mac]. Okular: the first of three
Mozilla stores that exists [O-help].

**How it goes wrong.** Several certificates of the same name, of which one can sign. Attaching a driver by a path. Making an identity oneself in
the same dialogue, with a page that recommends 1024 bits *for stronger encryption* [A-self], which is wrong.

**Better in a specialised tool.** Autofirma takes what the system has and says which certificate is chosen [V-auto].

**Ours.** Nothing for signing; opening a document encrypted for a certificate has its own way to a key.

## Decision

1. **One list, a picture for where the key is**: *Anna Berg, Example Ltd · on your card · until May 2029*. Only certificates that may sign
   documents and are in force stand there; *Show the others* says why each is not.
2. **Sources, in this order of building**: a file (`.p12`), copied nowhere, its password asked each time; the system (Windows' store, the Mac's
   keychain), which also covers most cards; PKCS#11, for Linux and for what the system does not see; the cloud (10924).
3. **A PKCS#11 driver runs in a process of its own**, started for a signing and ended after it, and gets a digest and a PIN, no document. It is
   somebody's C library; CLAUDE.md principle 3 asks for both the wall and this reason: without it no card works on Linux.
4. **The PIN is typed in the system's own window** where there is one; ours otherwise. It is never kept, and the tries left are said.
5. ***Make one yourself …*** stands last: name, e-mail, password; ECDSA P-256 or RSA 3072, five years. Before *Make*: *Others will see that the
   same key signed. They will not see that it is you, until you tell them these six words* (10909). The same words come with *Send my
   certificate*.
6. **Where the list is empty**: *You have no certificate yet*, with *Make one yourself*, *Open a file*, *Insert your card*, and *Where to get
   one*, which opens the EU's list of providers and names no company.

**Systems.** As in 2. **Beneath.** A trait *signs this digest*; four implementations. **Size:** file 1, Windows 1, Mac 1, PKCS#11 2, making 1.

**Scope.** CLAUDE.md: what a user does to a document already open is not authoring.

**Answered** (`doc/questions/A2948`). Yes to the card's driver, in a process of its own (item 9).

## Not chosen

*A store of our own for keys*: one more place to lose them. *Choosing for the person where several fit.*
