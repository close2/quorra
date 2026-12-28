# The scope of an editor: a proposal, word for word

By round 3463, 2026-12-28. **Status: taken on 2026-12-28** ([A2948](../questions/A2948-may-the-plan-for-an-editor-begin-and-in-which-form.md)), but for *a paragraph set again*, which is
asked when its stage is near. **The words in force are those of `CLAUDE.md` and [`scope-ratifications.md`](../scope-ratifications.md)**; this page keeps what was asked.

## Why the old test does not fit an editor

The line today asks: *does the operation invent marks?* It was drawn for programs that write files with nobody watching, and it has served well there. A person
who changes a date in a contract does put new marks on a page. They are not ours: the person gave them. The danger the line guards against is another one, that
**the program decides what a page says**. So the new test asks who decides.

> **Who gives the marks?** Every mark on a page has an owner: the producer who wrote it, or a person who gave it to a document they have open. This program owns
> none. It may work out what follows from what they gave, by a rule it can state. It never decides what a page says.

How it sorts:

| | who gives the marks | side |
|---|---|---|
| a word changed, a picture put in, a line drawn | the person | in |
| *page 3 of 12* at the foot of each page | the person gives the pattern, counting is a rule | in |
| a letter taken from a font that looks alike | the person, after being shown it | in |
| the box of a signature | the certificate and the clock, in fixed words | in |
| text recognised in a scan | the producer's picture; what we read is laid under it unseen | in, marked as recognised |
| a paragraph set again | the person gives the words, the producer the edges; **we choose where the lines break** | in only if part 2 is taken |
| a web page or a text file made into a PDF | we choose everything but the words | out |
| an edit an agent suggested and a person took from the list | the person, by taking it | in |
| a page designed, a chart drawn; what an agent suggested and nobody took | we do, or nobody | out |
| fields, tags or a paragraph guessed | nobody, until a person says yes | a proposal on the screen; never written unasked |

## Part 1. `CLAUDE.md`, in place of the bullet *Authoring content from nothing*

The first paragraph and the one on assembling:

> - **Authoring content from nothing** — we do not compose pages: no page layout, no chart drawing, no "HTML to PDF", no document begun from an empty page, and no
>   words of this program's own. No clause whose subject is deciding what marks a page should contain falls on this project.
>
>   **Assembling documents from existing documents is in scope**: splitting, merging, reordering, rotating, cropping, resizing, extracting and optimising, one whole page
>   laid over another, several whole pages on one sheet, and a page that holds one picture file whole. Every mark in the output is a producer's, and the writer this
>   requires emits structure, never content.
>
>   **Editing a document that is open is in scope.** What a *person* does to a document they have open is theirs: an annotation, a field filled or added, a line of the
>   page changed or added, a thing on the page moved, sized, replaced or taken away, the same words or picture put on many pages, a layer, a bookmark, a page label, a
>   title, a tag, a signature.

In place of the paragraph that begins *The boundary line that keeps the exclusion enforceable*, up to its sentence on variable text:

>   The boundary line that keeps the exclusion enforceable: **who gives the marks?** Every mark has an owner, the producer who wrote it or a person who gave it to a
>   document they have open. This program works out what follows from what they gave, by a rule it states, and never decides what a page says. Three duties come with
>   it. **What nobody touched stays as it was**, letter for letter. **What this program had to choose** — another font, a line that moves — is shown to the person
>   before it is kept. **What it guessed** — a field, a paragraph, a tag — is a proposal until a person takes it, and with nobody at the window it is not written.
>
>   A tool that runs with no person at a window writes only what its command or its profile states; an archive carries nothing a person did not state there or the
>   document did not hold.

The sentence on the five amendments stays. In the paragraph *What a user does to a document already open*, the first sentence becomes:

>   What a person does to a document already open is written back by §7.5.6's incremental update: the new objects and a new cross-reference section appended, never a
>   rewrite of what was there. The producer's bytes stay in the file, byte for byte, under whatever the person added. Two things are written as a new file, because an
>   update cannot do them: a redaction, and a copy that is asked to forget what was.

The paragraph on `pdf_syntax::Document` stays as it is: an edit is a log beside the document, content edits too.

## Part 2. One more sentence, for later: a paragraph set again

Not needed before stage 11 of the [plan](plan.md). It is the one place where this program would break lines on a page. Added at the end of *Editing a document that is
open is in scope*:

>   A paragraph a person changes may be set again within the edges its producer gave it, from the changed line down and only when the person asks.

And *no page layout* above gains *beyond that paragraph*.

## Part 3. Principle 2, one small file before page one

> **Nothing eager** keeps its words, with one exception: a single file of settings, bounded at a few kilobytes and read in one call, that holds only what page one's own
> look needs — the window's size, the page colours, the layout, and a restriction's level the person changed. Its cost is counted by `launch_path`.

## Part 4. Principle 3, the C libraries by name

> **Two more are named, each used only when a person asks for it**: Tesseract, for text in a picture, in a locked worker that is given pixels and gives back characters; and
> the driver of a person's own card or token (PKCS#11), in a process of its own that is given a digest and a PIN and never the document.

## Part 5. `doc/scope-ratifications.md`

A heading *What a person does to a document already open*, in place of *What a user does to a document already open*:

> What a person does to a document they have open is not authoring. The marks are theirs. In scope: an annotation; a field filled or added, its order, and a sum over fields
> written in the forms every reader knows; a line of the page changed or added, its look with it; a thing on the page moved, sized, replaced or taken away; the same thing put
> on many pages, with page numbers, dates and Bates numbers counted by this program from the pattern the person gave; layers, bookmarks, page labels, title and the
> other document information; tags, and the words for a picture. **The test is who gives the marks**, and three duties bind it: what nobody touched stays where it was; what
> this program had to choose is shown before it is kept; what it guessed is written only after a person took it.
>
> It is written back by §7.5.6's incremental update, and the producer's bytes stay in the file. `pdf_syntax::Document` is not changed by an edit: a content edit is an entry in the
> log beside it, and the interpreter is given the changed stream in place of the old one. A redaction and a clean copy are new files.
>
> On the far side: a document begun from an empty page; a page whose arrangement this program chooses; words, pictures or drawings made by this program, or by
> an agent and taken by nobody; a guess written with nobody asked; a change to a file made by a tool to which nobody stated it.
>
> Ratified *date* (`doc/questions/Q2948`, `A2948`: "*the owner's words*"); ADRs 10800, 10805, 10810, 10820 and 10834 are the constructions. It is reopened if an edit is
> asked to move what nobody touched, or to write what nobody saw.

Two new amendments, after the fifth:

> ### Text recognised in a producer's picture
>
> **Text recognised in a producer's picture**, laid over that picture in text rendering mode 3, which marks nothing. It is written only when a person saves it or a command asks
> for it, the picture is not replaced, a page that has text already is left alone, and what was recognised is marked as recognised wherever it is shown or copied. On the
> far side: a word corrected by what is probable, and a scan redrawn in type. Ratified *date* (`Q2948`, `A2948`); ADR 10952 is the construction.
>
> ### The box of a signature
>
> **A signature's appearance, made of the certificate's name, the time, and the reason and place the person typed**, in fixed words, with a picture the person chose. It says nothing
> this program has not from one of them, and it does not say *valid*. Ratified *date* (`Q2948`, `A2948`); ADRs 10917 and 10919 are the construction.

In *Assembling documents from existing documents*, the list of operations gains *cropping, resizing, one page laid over another, several pages on one sheet, a picture file as a
page*, and one sentence:

> A page that holds a picture file holds it whole and at its own size, with its bytes unchanged where a filter of the standard carries them, and nothing beside it; a sheet of several pages holds
> those pages and, where a person asked for them, lines to cut along.

In *A redaction's `/RO` is on the near side; its `/OverlayText` and `/IC` are not*, one sentence, which answers `doc/questions/A834` item 3 rather than setting it aside:

> A plain fill of one colour, without words, may be drawn over the place **after** the content is gone and only there, where the person asks for it; it is never drawn where a removal was
> refused. `/OverlayText` stays on the far side.

## What stays excluded

A document from an empty page, page layout, charts, HTML or office files into PDF, text or pictures made by a model that no person took, a tag tree guessed for a whole file and written unasked, the look of a page
rebuilt in Word, playing with 3D, scripts beyond this document and this viewer.

## What each stage needs

| stage of the plan | needs |
|---|---|
| 0 to 6 | nothing but Part 1's words on bookmarks, page labels and titles, which today's *an annotation added, a field filled* does not name; the fill of a redaction, if wanted |
| 2 | Part 3, if a dark page shall not flash white first |
| 7, 10 | Part 1 |
| 8 | the box of a signature; Part 4 for cards |
| 9 | recognised text; Part 4 for Tesseract; the picture as a page |
| 11 | Part 2 |
