# Q2747 — May the last resort stand in the scope file as you said it?

Asked by round 3246. **Nothing waits on this**: the converter already behaves so, on your words of
2026-12-22, and the text is in place. This asks you to check the wording, because it is the scope file.
The text allows two things that are not built yet: a page's own characters laid invisibly over its
picture, and a whole document as pictures for a fault that no single page holds.

## What changed

You wrote:

> IMO there are very few cases, where there shouldn't be a possible mitigation.  (but all well documented in the profile config files).

The scope file still allowed a page to be archived as a picture only where a font left text that nobody
can read. Your later answers (A694, A707, A717, A1176) had already widened that, and the text had not
followed.

**The old text** of `doc/scope-ratifications.md`:

> **A page photographed as this reader draws it, where no reader could read its text.** An
> archival conversion may replace a page's content with one image of the window's own rendering
> of it — blank marks included, its annotations left drawn over it — where an unembedded
> `Adobe-Identity` font left text that nothing in the file names (often under an Identity
> CMap, which §9.7.5.2 forbids with such a font), and only there: last in the owner's order after
> `--font`, the shipped faces and re-keying, and refused by name wherever the page's readback
> names any character, the interpreter reports more than the fonts it could not draw, or the
> document states a structure tree or optional content. It chooses no font and composes nothing
> — every mark is the producer's as this reader draws it — and it is carried as the named loss
> `text-as-image`, which the report and the file's own history state. Ratified 2026-10-26
> (`doc/questions/Q570`, `A570`: "agreed, please answer"); ADR 2394 is the construction.

**The new text**:

> **A page, or a document, archived as the picture this reader draws of it.** Where a requirement of the target cannot be met by a
> mitigation that keeps more, an archival conversion may write a page's content as one image of the window's own rendering, or
> the whole document as one such image a page. Every mark is the producer's as this reader draws it; the conversion adds none.
> The characters the file itself names for the page may be laid over the image in text rendering mode 3, which marks nothing.
> What the picture loses is named in the report and in the file's history: text, tags, layers, form fields, and any content
> this reader did not draw. It is the last step of a list, taken only by a profile that names it. It is never written
> where no page can be drawn, and never at level U without that text. Ratified 2026-10-26 (A570), widened by A694, A707, A717
> and A1176, and on 2026-12-22 by the project owner: "IMO there are very few cases, where there shouldn't be a possible
> mitigation.  (but all well documented in the profile config files)".

In `CLAUDE.md` one clause changed with it. It said *a page photographed as this reader draws it where no
reader could read its text*. It now says *a page or a document archived as the picture this reader draws
of it, where nothing that keeps more meets the target*.

## What it still refuses

One thing: a picture that claims level U (PDF/A-2u) with no text in it. Level U promises that every
character can be read by a program, and a bare picture has none. Such a document can be archived at level
B or at PDF/A-4 as a picture.

## Recommendation

**Keep the new text**, and keep that one refusal. If you want another wording, write it in the answer and
the next round puts it in.
