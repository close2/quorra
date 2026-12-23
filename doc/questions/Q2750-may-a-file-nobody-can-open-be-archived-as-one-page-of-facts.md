# Q2750 — May a file nobody can open be archived as one page of facts, with the file inside?

Source: round 3248, 2026-12-23; review 3248 section 5, A775, `doc/scope-ratifications.md`.
Status: **open** — answered when `A2750-may-a-file-nobody-can-open-be-archived-as-one-page-of-facts.md` exists beside this file. No merge
waits for it.

## The situation

Three kinds of file give the converter nothing to draw: a PDF whose password nobody has, a file that is no PDF, and a PDF without a
single page. Every profile refuses the first two and names why. The third is refused where the file states pages it does not hold,
and a coming round refuses the rest (3239-M15). A company must still keep them, because they arrived.

The ways to deal with such a file:

1. **Ask.** A list of passwords, or the sender. Loses nothing, needs a person.
2. **Keep it beside.** The file unchanged, with its digest and the reason, in the list of files that need a person. Loses nothing.
   There is no PDF/A file for it.
3. **An envelope.** A PDF/A-4f file of one page that says what arrived, how large it was, its digest and why it could not be opened,
   with the file
   inside. Every document then has an archive. The cost: the archive is valid and nobody can read the document, so a check that only asks
   for valid PDF/A files reports success. Public archives read for the review do not take 4f. It also needs an exception to the rule
   that this
   program composes no page from nothing.
4. **Refuse and hand over nothing.** Today's behaviour.

You said that it is "better to have something, than to call the client". You also agreed, in A775, that a file with none of its pages
is refused rather than archived as a statement. The two pull in different directions here.

## The question

May the converter offer the envelope?

1. **No.** Ways 1 and 2 get built, and such a file stays in the list that needs a person.
2. **Yes, as an option no shipped profile takes.** A company that needs one PDF/A file for each arrival can turn it on. It always ends
   in the list that needs a person.
3. **Yes, and `received-documents` takes it.**

Recommended: 2. Ways 1 and 2 get built in any case. The envelope is honest where somebody asked for it, and misleading as a default.
With 2, no profile's answer to these files changes.
