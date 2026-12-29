# 11213 — One line above the page: its kinds, its order, and the list that keeps every line

Status: accepted, 2026-12-29. Builds ADR [10759](10759-what-the-program-has-to-say-stands-in-one-line-above-the-page.md) for Qt, GTK and the own-drawn window, and departs from the order its point 2
gives in one place (point 2 here). Where the line stands is ADR [11214](11214-the-line-gets-its-row-only-when-the-page-moves-anyway.md). Context: `doc/questions/A2948`. Code:
`crates/viewer-host/src/message_line.rs`, `crates/viewer-core/src/facts.rs`.

## The question

The program knows much about a document that a person never hears: it stands on the terminal, or behind *?*, in the words of the standard. ADR 10759 says one line above the page tells it. Which
sentences go there, in which words, in which order, and where does everything else go?

## Decision

1. **A line answers one question: does the person see, or lose, something because of this?** If not, it is no line. Four kinds: something to *decide*; something was *done*; something *may be
   wrong*; something *can be done* here.
2. **What was just done stands before what may be wrong and what can be done**, where ADR 10759 put it last. Its eight seconds begin only when it can be seen, so put last it would have waited behind
   *This document has fields to fill in* until somebody hid that: a person who saved saw nothing happen. It goes by itself and the line behind it is back. A question still stands before it.
3. **The core gives facts and the host gives words.** `Viewer::facts` says that the cross-reference table was made again or a signature does not fit; `message_line::about` makes a sentence of it, for a
   person who never heard of either. The core's own technical sentences stay as they are, in *Notices*.
4. **A small repair raises no line.** Most pages of the world carry some departure this reader repairs without a loss one could see. A line for each would teach people to hide lines. A page raises one
   only where something of it could not be drawn as stated (`viewer_core::is_a_repair` tells the two apart).
5. **The technical sentences leave the status line** in a window that has the line. They told the wrong person the wrong thing twice.
6. **Once for a document.** A subject said once is not said again, hidden or not, except as the answer to something the person did again: a second save is answered too.
7. **Of several signatures the worst is said**, with the number of them in the longer words.
8. **A name out of a file cannot write the line.** A signer's name is cut to a length and to one line, and the sentence says whether a certificate or only the file gives it.
9. **Nothing before page one.** Not even the facts are asked for until page one was shown. A file that did not open is said at once: there is no page to wait for.
10. **Notices is one list for the program**, not one for a document: a file that did not open has none, and a document that was closed may be the one asked about. It holds every line and everything the
    program prints, with the time, the longer words, and how often. It is bounded at a thousand, and says how many went. *Why?* opens it at the words of that line.
11. **Two things to do at the most**, and each is a command of the menus or *Notices*. The line can do nothing the menus cannot.
12. **It is read aloud** when it comes: Qt announces it, GTK gives it the role of an alert, the own-drawn window a live region. F6 goes to it and back.

## In each window

Qt draws the frame KDE's programs have, in the system's colours. GTK draws GNOME's banner, and a toast for what was done, with GTK's own widgets: libadwaita, which has both, is not a dependency.
The own-drawn window draws a strip of its own and shows *Notices* on the card its licences have; a file that did not open keeps the card it had there, which says the same. In a narrow window the
buttons go behind the last one. In a presentation on the whole screen there is no line; it waits. A document that asks to hide the window's tools does not hide the line.

## What it costs

`Viewer::facts` reads the form's fields up to a bound and the names of attached files, once for a document, after page one. The list keeps up to a thousand sentences. The model holds only plain values,
so the C interface can carry it; the Windows window still shows these things its old way.

## Not chosen

*Every notice a line*: see point 4. *A line for each signature*: a contract of eight signers would have eight. *The order exactly as ADR 10759 has it*: tried, and seen to hide *Saved*.
*A place of their own for things done*, over the page: it covers the page.
