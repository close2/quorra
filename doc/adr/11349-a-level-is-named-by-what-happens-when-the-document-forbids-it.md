# 11349 — A level is named by what happens when the document forbids the thing

Status: accepted, 2026-12-30. Changes the words of [1145](1145-a-document-may-depart-from-the-windows-levels-and-a-menu-is-what-sets-both.md)'s menu and of
[11346](11346-one-dialogue-holds-the-settings-and-one-the-levels-of-a-document.md)'s rows. Code: `viewer_host::restriction::in_words`.

## The question

Under *What a document forbids* a row read *Printing … Off*. Whoever does not read the sentence over the rows takes that for *printing is switched off*. It means the opposite: the
document's ban is, and printing works. *On* was as wrong the other way. What are the four levels to be called, so that a row is right when it is read alone?

## Decision

1. The words say what happens where the document forbids the thing and the person asks for it:

   | level | in the file and at the start | in a window |
   |---|---|---|
   | the ban is ignored | `off` | *Allow Anyway* |
   | the ban holds | `on` | *Obey the Document* |
   | a question first | `ask` | *Ask Me* |
   | it is done, and said | `warn` | *Allow with a Warning* |

2. **One table**, `in_words`, for the settings, for *What This Document May Do*, for the menu a window of the C interface builds from the same rows, and for what a window says when a
   level was chosen. The help of `quorra-transform` explains its four words by these.
3. **The way back is called *As in Settings* everywhere**, with the level that is where there is room for it.
4. **The words of the file and of the command line stay.** `restrictions.print = off` says what is off, and people's files and scripts have it.
5. **What a document asks of the machine keeps its words.** *Running its scripts … Off* names the thing that is off.

## Not chosen

*Warn Me*, beside *Ask Me*: read alone it leaves open whether the thing is then done. *Ignore the Ban* for the first: right, and a reproach to the person who chose it.
*A longer sentence over the rows*: it was there, and it is what nobody reads.
