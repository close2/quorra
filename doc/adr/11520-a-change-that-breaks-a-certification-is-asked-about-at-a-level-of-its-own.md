# 11520 — A change that breaks a certification is asked about, at a level of its own

Status: accepted, 2026-12-31. Builds ADR [10926](10926-before-a-signed-document-is-changed-the-person-learns-what-that-does-to-the-signatures.md) points 2 and 3. Amends the words of point 2's first button. Clauses: ISO 32000-2 §12.8.2.2 (Table 257), §12.7.5.5
(Table 236's `/P`), §12.8.6. Code: `pdf_model::restriction::Operation::BreakCertification`, `Viewer::certified_standing`, `viewer_host::message_line::signed`, `native_window::requests::answer_instead`.

## Context

What a certifying signature allows was asked at the level of the change itself: annotating, modifying. Those levels are `off` as delivered, because what a document's maker wishes is the reader's to set. So a person learned only after the change, in the
line, that somebody's signature would be lost by it. The loss is another person's and cannot be taken back in the file that is sent.

## Decision

1. **One more operation in the one policy**: a change that Table 257 or Table 236 does not permit is asked about at *Changing what a certificate protects*, beside the change's own level, and the stricter of the two decides. The four levels are the
   reader's, as everywhere; `ask` is what is delivered. The model says what is forbidden, the viewer asks once, a host words it.
2. **Three answers**: *Go On* · *Work on a Copy without Signatures* · *Leave It as It Is*. The question names who certified the document and what they allow, once their signature has been checked and fits; before that it names nobody.
3. **A yes is asked for once in a document, a no each time.** A no leaves the change undone, so the next one is a new question. After a yes the line that ADR 11339 raises at the first change is not raised: it would say the same again.
4. **The copy is the clean copy with nothing ticked** (ADR 11519), named *contract-unsigned.pdf*, made in the confined worker, and its line has *Open the Copy*. It holds what the person had changed before, and not the change that was asked about.
5. **In the C interface** a question may have a third label, and its button a call of its own that hands back the next act. A caller that does not ask for the label shows two buttons as before. The confined windows have the question with two answers,
   since their worker gives out no whole file.

*Leave It as It Is* takes the place of *Fill in only*: at the first level nothing may be filled in and at the third comments are allowed, and a button says what it does, which is nothing.

## Not chosen

*The level of the change itself raised to `ask`*: it would ask about every encrypted file's wishes as well. *Opening the copy by itself*: a tab that comes to the front while somebody works elsewhere is one nobody asked for.
