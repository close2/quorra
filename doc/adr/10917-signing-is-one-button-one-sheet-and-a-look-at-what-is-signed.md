# 10917 — Signing is one button, one sheet, and a look at what is signed

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3460. Clauses: ISO 32000-2 §12.7.5.5, §12.8.1, §12.8.3.4,
§7.5.6.

## Context

**Elsewhere.** Acrobat: *All tools*, *Use a certificate*, *Digitally sign*, draw a box, choose the identity, *Continue*, appearance and *Lock*,
password, *Sign*, a name for the file, *Save* [A-sign]. PDF-XChange: *Protect*, *Sign Document*, draw, one dialogue [X-sign]. LibreOffice opens
the file in its drawing program [L-help]. Okular: *Tools*, needs a certificate from elsewhere [O-help].

**How it goes wrong.** *Fill & Sign* stands nearer in Acrobat and Foxit and makes a picture (10925). The box must be drawn before one knows
whether one can sign at all. A signature is made under a page whose scripts change it later; Acrobat warns of that [A-warn].

**Better in a specialised tool.** Autofirma signs without a box being drawn, one button on one window [V-auto].

**Ours.** Nothing. A signature field does not answer a click (`crates/viewer-host/src/form.rs:119`, `crates/pdf-model/src/view/fields.rs:1060`).

## Decision

1. ***Sign …*** in the *Sign* menu, and on every empty signature field (10921).
2. **One sheet at the side**, the document stays in sight: *As* (identity, 10918) · *Shown* (*in the field* / *place it* / *not on the page*,
   10919) · *After this* (10920) · *Time* (10922). The last choices are kept, so the second signature is *Sign*, *Enter*.
3. **What one signs is said above the button**: *You are signing 12 pages, as they are now, with 3 filled fields. Signed so far by: Signer One.*
   And, where it is so, *Page 4 can change what it shows by itself* or *This document gets content from elsewhere*, with *Show where*. That is
   §12.8.1's own worry, and the shadow attacks' [K-shadow].
4. **Sign, then a name for the file**, proposed as *contract-signed.pdf* beside the original.
5. **While it goes**: *Asking your card …*, *Getting the time …*, each with *Cancel*; nothing is written until all is there. Then the line of
   10900 over the new file, checked by reading it back.
6. **It goes wrong** in the sheet, not in a window: *The PIN was wrong. 2 tries left.* · *The time server does not answer. Try again, or sign with
   this computer's clock.*
7. **Taking back**: until the file is closed, *Undo* goes back to the unsigned file. After that a signature can be cleared by its signer, by an
   update that says so (10915).
8. What is made: `ETSI.CAdES.detached`, SHA-256 or better, the certificate named in the signature: PAdES B-B at the least.

**Systems.** The sheet's place only. **Beneath.** A writer for §12.8.3 in `pdf-signature`; a digest is sent to whoever holds the key, by a trait;
no key ever enters the confined worker. **Size:** 4 rounds with 10918's file.

**Scope.** CLAUDE.md: what a user does to a document already open is not authoring. A signature fills a field and is appended by §7.5.6. If its
box shows words, those are marks we set; `doc/scope-ratifications.md` would need a line beside the variable-text fields for *a signature's
appearance, made of the certificate's name and the time*.

**Left to the owner.** Is making signatures wanted at all? It is the largest thing in this group.

**In charge.** This ADR for signing; the place of every signing command is the *Sign* heading, as the menu maps have it. The line of trust sources,
reports and marks is in the ADRs it names.

## Not chosen

*Signing over the original*: the unsigned file is then gone. *Asking for a reason and a place*: hardly anyone reads them; they are under *More*.
