# 10925 — A picture of a signature is called a picture

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3460. Clauses: ISO 32000-2 §12.5.6.12, §12.8.1.

## Context

**Elsewhere.** Preview: *Sign*, drawn on the trackpad, held before the camera [Y-preview]. Acrobat *Fill & Sign*. Foxit: *Quick PDF Sign*,
*self-signed signatures (ink signatures)* [F-quick]. Papers has two entries, *Add Visual Signature* and *Sign Digitally…* [P-view].

**How it goes wrong.** One word for two things. People think the picture proves who signed, that the box on the page *is* the digital signature,
and that a printed copy still has it. Whoever receives the picture can cut it out and sign with it.

**Better in a specialised tool.** Papers' naming.

**Ours.** Neither. 10830 (round 3459) makes stamps and sends one here.

## Decision

1. **Two commands with two words**: *Sign …* (10917) and ***Put my handwriting here***. The second does not have the word *sign* in the program,
   in any language.
2. **It is easy**, since most people need just this: draw with the mouse, a finger or a pen; a photograph, whose paper is made clear; or typed. It
   is kept as a stamp and offered first next time. A click puts it on the line, the date beside it by *Tab*.
3. **Said once, at the first use, beside the picture**: *This is a picture. It does not prove who put it there, and it does not notice changes.
   For that, use Sign …* No window, no box to tick.
4. **After placing it, the file has no signature's line and no plate.** The panel says *No digital signatures*, and never calls the picture one.
5. **Both at once**: the picture in the box of a real signature (10919), offered where the person has a certificate.
6. **In a document that arrives**, a drawn frame that reads like a digital signature is told as part of the page (ADR 11107). A picture of handwriting is not
   guessed at; *Is this signed?* answers for every document.
7. **Kept in the system's store for secrets**, and never sent; *Put my handwriting here* asks before the document that holds it is changed by
   somebody else's script.
8. On a signed document it counts as a change, and that is said before (10926).

**Systems.** Pen and trackpad as each system gives them. **Beneath.** 10830's stamp, an ink path or a picture. **Size:** 1 round after 10830.

**Scope.** In scope: an annotation. **Left to the owner.** The command's name.

**In charge.** This ADR for a picture of a signature, its command and its words; ADR 10830 for stamps, among which it is kept.

## Not chosen

*Calling it an electronic signature*: in law it may well be one, and that is why people take it for more. *Refusing it*: the world works with it.
