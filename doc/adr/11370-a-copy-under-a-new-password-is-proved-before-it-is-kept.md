# 11370 — A copy under a new password is proved before it is kept

Status: accepted, 2026-12-30. Builds ADR 10974 points 1 to 3 and ADR 11063 point 3 beneath the windows and the command line. Clauses: ISO 32000-2 §7.6.3.1, §7.6.4.
Code: `pdf_transform::protect`, `pdf_syntax::write::standing_copy`.

## Decision

1. **The copy is written whole, by the writer of the clean copy** (ADR 11329): what the document leads to, under a new file key, at revision 6. An update cannot do it: §7.6 encrypts a file with one
   key, and the bytes of before would lie in front of it to be read. So earlier states are not in the copy, and nothing else of it changes.
2. **It is opened again before anybody has it**: with the password, which must open it; without one, which must not; with the second one, which must be known as the owner's; and it must have as many pages.
   What fails is not written, and the sentence says which of these it was. The file is asked, not the writer.
3. **One password alone is both of the standard's.** Algorithm 9 needs an owner's password, and where nobody chose one the only honest value is the user's: a random one would be a key that nobody has, to a door the
   file says exists. The copy then allows everything, since its reader is its owner.
4. **What is held back needs a second password**, for the same reason. The four ticks are the seven bits of Table 22 by what a person means by them: printing is bits 3 and 12, copying bit 5, changing the pages
   bits 4 and 11, notes and filling in bits 6 and 9. Bit 10 stays set, as the table asks of a writer. Two passwords that are the same are refused.
5. **A copy without a password is a copy like it**, with no `/Encrypt`. A document that is encrypted under the empty password has its restrictions taken off in the same way.
6. **What no reader could be given is refused when it is chosen**: a password that §7.6.4.1's preparation refuses or empties. One with signs outside ASCII is taken, with a sentence that a keyboard elsewhere may
   not have them; one longer than 127 bytes too, with a sentence that its end counts for nothing.
7. **A signature does not go into the copy**, since its bytes are others; the report says so as it does for the clean copy.
8. **The passwords go to the worker through a pipe** and are in no argument, name, report or refusal. A test looks for them in every output, name and message, in the letters and in UTF-16.

## Not chosen

*The older revisions for old readers*: the standard deprecates them. *An update that adds `/Encrypt`*: see 1. *A random owner's password*, as some writers put in: the person who made the file could then not change it.
