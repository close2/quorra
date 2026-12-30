# 11329 — A clean copy is written whole, and read again before anybody is told it is clean

Status: accepted, 2026-12-30. Builds ADR 10842 point 3 beneath the windows. Clauses: ISO 32000-2 §7.5.6, §7.6, §12.3.4, §12.5.6.2, §14.3.2, §14.3.3, §14.5. Code: `pdf_transform::clean`, `pdf_syntax::write::standing_copy`, the verb `clean` of `quorra-transform`.

## Decision

1. **The copy is the document as it stands, in a file with one end.** Every object that something leads to crosses as it is, with its letters and marks; nothing is drawn again and nothing is composed. The bytes that go in are those a
   save would write, so a person's changes are in the copy.
2. **Gone from every copy**: the earlier states, the objects nothing leads to, the private data that programs left for themselves (§14.5), and the small pictures of the pages (§12.3.4), which show a page as it was on the day they were made. No
   reader shows any of them; a small picture is drawn anew by whoever wants one.
3. **Gone where it is asked**: the notes (every markup annotation of §12.5.6.2, with its replies and its window; a link, a field and a clip are none), who and when (the author, the programs, the dates, in the document's own record, its packet, its
   notes, its files, its layers and beside the picture in a JPEG), and the dots of pictures that a screen and a desk printer do not show. The title, the subject and the keywords stay: they say what a document is.
4. **The copy is opened again and read.** How many ends it has, whether an object is in it that nothing leads to, and whether what was to go is in it anywhere. What is found is named, and only a copy in which nothing was found is called clean.
   The question is asked of the file with the reader every file is opened with, so a fault of the writer is seen by something that is not the writer.
5. **A password stays, both of them.** The copy is encrypted under the document's own handler and key. Where that cannot be done, as for a document locked to a person's certificate, nothing is written and the reason is said: a copy that anybody
   can open is not what somebody who wrote a password asked for.
6. **A signature goes with the bytes it signed.** Its value is left out and its field stays, empty; the number of them is said.
7. **A file that had to be mended to be read has no clean copy.** What such a file holds is a guess, and a proof about a guess is none.

## What a clean copy does not say

The files inside stay as they were put there, unread, and their number is said. The text, the pictures' own content and the fonts are not searched for a name. The file's permanent identifier (§14.4) stays, as ADR 3971 decided for every writer. The
names of programs in a form's own packets (Annex K) and what a program that saved web pages wrote about where they came from are not looked for.

## Not chosen

*The archive's writer*: it changes what a page is painted with, to reach another standard. *`smaller` with everything ticked*: it takes out what a person did not ask about, and its proof is a size. *Calling the copy clean because the writer meant it
so*: the letter of ADR 10842 was sent by somebody who believed a program.
