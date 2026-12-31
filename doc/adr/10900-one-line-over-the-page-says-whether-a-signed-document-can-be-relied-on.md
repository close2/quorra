# 10900 — One line over the page says whether a signed document can be relied on

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3460. Clauses: ISO 32000-2 §12.8.1.
Built by ADRs 11213, 11272, 11337 to 11339 and 11528; what each leaves open stands in it.

## Context

**Elsewhere.** A bar over the page with a badge, coloured, and a button to the panel: Acrobat [A-prefs, A-validate], Okular [O-code], LibreOffice
(seen). Firefox hides it under a button in the toolbar (seen). Foxit has a bar for certified files only [F-valid].

**How it goes wrong.** *At least one signature has problems* says neither which nor what to do; the thread about it is the most read of those
found [A-forum2]. *Partially signed* is not understood as *changed since*. The word *valid* is about a version, the person looks at a page.

**Better in a specialised tool.** The EU service gives one of three results with a reason [D-doc].

**Ours.** All sentences are joined into one status line, which is cut off (`crates/viewer-host/src/native_window.rs:2698`,
`crates/viewer-gtk/src/host/window.rs:58`). The title says *signatures not checked yet* (`crates/viewer-host/src/status.rs:56`).

## Decision

1. **A signed document has a line of its own over the page**, in every window, until it is closed; it comes back from *View*. An unsigned document
   has one only where a page looks signed (ADR 11107), and that is never said as if it were a fault.
2. **It answers in this order: who, what about this page, what to do.** One signature (several: 10901):

| state | mark | words | button |
|---|---|---|---|
| being checked | grey dots | *Signed. Checking the signature …* | |
| confirmed, nothing since | green, tick in a seal | *Signed by Anna Berg, Example Ltd, on 3 May 2027. You see what was signed.* | *Details* |
| confirmed, changed since | amber, exclamation mark | *This is not what Anna Berg signed. 1 place on page 1 is different.* | *Go there*, *Show what was signed* |
| signer not known | amber, question mark | *Unchanged since it was signed. Who signed cannot be confirmed; the certificate says Anna Berg.* | *Why?* |
| not to be relied on | red, cross | *Do not rely on this: what Anna Berg signed was altered or damaged. Nobody can tell where.* | *Details* |
| looks signed, is not | grey, dashed ring | *This file holds no digital signature. What looks like one on page 1 is part of the page.* | *What does that mean?* |

3. **Colour is never alone**: shape and words say the same, and a screen reader is told the line when it changes.
4. **The line stands outside the page**, in the window's own colours, so that no document can draw one. What it says is tied to its place on the page by
   the strip beside it (ADRs 11102, 11106).
5. *Valid* is not used in the line. It is the standard's word for a check, and stands in the panel's details.
6. The line comes after the first page and moves nothing: its height is kept free from the moment a signature is seen in the file.

**Systems.** The bar of each toolkit; on Windows an information bar. Same words everywhere.

**Beneath.** A summary made in `viewer-core` from the verdicts, given to windows as data and not as sentences. **Size:** 2 rounds.

**Scope.** In scope. **Left to the owner.** The words, above all *Do not rely on this*.

## Not chosen

*A badge in the toolbar only* (Firefox): it is not seen. *A window that must be answered*: people learn to click it away. *Green for a certificate
one does not know*: Nitro's yellow is right there.
