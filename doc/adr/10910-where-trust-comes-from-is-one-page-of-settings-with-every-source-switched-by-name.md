# 10910 — Where trust comes from is one page of settings, with every source switched by name

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3460. Clauses: RFC 5280 section 6.1.1; ETSI TS 119 612.

Keeps ADR 1039, that nothing is trusted that nobody chose: the EU's lists were chosen by the owner for the program as delivered, are named on this page, and are one switch to turn off.

## Context

**Elsewhere.** Acrobat loads its own list and the EU's, and leaves Windows' store off, with a remark that switching it on may lower security
[A-prefs, A-eutl]. Okular and LibreOffice take the store of a Firefox profile where there is one [O-help]. Edge does not say what it uses.

**How it goes wrong.** Three programs give three answers over one file, and none says from which list. A web browser's roots vouch for web sites
and not for people. With LibreOffice, whether a signature is good depends on whether Firefox was ever started.

**Better in a specialised tool.** The EU service names the list, the country, the provider and the kind of service behind each result [D-doc].

**Ours.** `--trust-anchors` and `--trusted-lists` (`policy.rs:3052`, `:3067`), and *Fetch the trusted lists* (Shift+T). No page of settings; a
person without a terminal can trust nobody, and so sees *cannot be confirmed* on every document.

## Decision

1. ***Settings*, *Signatures*, *Whom to believe***, a list with switches, a sentence each, and the day it was last loaded:

| source | delivered | sentence |
|---|---|---|
| *Your company* | shown where set (10911) | *Set by your administrator.* |
| *European Union* | on, with the copy the program came with | *Authorities the member states supervise. Needed to recognise qualified signatures.* |
| *This computer* | off | *Authorities Windows / your Mac / your system trusts, mostly for web sites.* |
| *Certificates you trust* | | the person's own, each with *Take back* |

2. **Asked once, at the first signed document that would need it**, in the line and not in a window, where the EU's lists do not know the signer: *To confirm who signed, choose whom to
   believe.* *Choose*. The page opens with what each switch means. After that never again.
3. **Every confirmation names its source**: *Confirmed by: Example Root, on the list of Austria.*
4. **The system's store counts for signatures only where the certificate allows signing documents or e-mail**; roots kept for web sites alone are
   left out.
5. **Adobe's list is not offered** until it is settled whether it may be used (question for the owner). Mozilla's is not: it is made for web sites
   and mail.
6. Loading a list anew is asked for with its address, as today. The shipped copy is read on the first signed document that needs it, never before page one; past its own *next update* it still counts, and the
   line says how old it is.

**Systems.** Windows: the user's and the machine's root store. macOS: the keychain's trust settings. Linux: the distribution's bundle. Read
outside the confined worker, passed in as data.

**Beneath.** Three readers, one trait; the settings file. **Size:** 3 rounds.

**Scope.** In scope. **Answered** (`doc/questions/A2948`). The EU's lists are on, with a copy shipped in the program (item 13).

## Not chosen

*Everything on*: ADR 1039's reason stands. *Using a browser's profile unasked.*
