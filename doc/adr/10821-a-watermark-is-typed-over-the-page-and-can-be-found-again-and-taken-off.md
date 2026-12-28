# 10821 — A watermark is typed over the page and can be found again and taken off

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §8.10, §11.6.4.4, §12.5.6.22, §14.8.2.2.2. Reopens the same line as 10820.

## Context

**Elsewhere.** *Add watermark*: text or a picture or a page of a file, angle, how much one sees through it, above or below, size against the page,
pages, preview [A-mark] [X-mark] [N-mark] [F-manual]. Backgrounds are the same below the page [X-back].

**How it goes wrong.** Acrobat's *Update* changes the first and removes all others, and may fail on a file with fields [A-markupd]. Below the page it
is not seen where a white area covers it: scans have one over the whole page. In front of the text, copied text has *DRAFT* between its words.

**Better in a specialised tool.** *Not found*: every maker has the same dialogue.

**Ours.** Not drawn by us; those in files are drawn. The batch suite left it out on purpose (RFC 0009 §5).

## Decision

If the owner moves the line:

1. ***Mark every page*** in the Pages heading lays a word on the page in view, large, across, grey, a third seen through, and one types: *DRAFT*,
   *COPY*, a name, a date. Its frame turns and sizes on the page (10810's grips). The bar has colour, how strong, *above or below*, pages. A picture
   or a page of a file by *Picture…*.
2. **Below, but unseen**: where a page has something opaque over all of it, the bar says *cannot be seen on 12 scanned pages* with *lay it above
   there*.
3. **One form, one artifact of kind *Background* or a layer of its own**, as the person ticks; so it is not read aloud, not in the way of copying, and
   can be taken off again in one step, by any program that asks.
4. ***Remove marks from every page*** finds ours, those that say they are one, and twins (10815), in a list.
5. **A background colour** is the same with an empty word. *White under everything* is the use people have for it.
6. **For one copy to one person** (a name on each copy sent) the batch tool, with a table of names.

**Systems.** None.

**Beneath.** With 10820 one writer. **Size:** 2 rounds after 10820.

**Scope.** As 10820: the same sentence, which names the watermark itself.

**Left to the owner.** The line; it can be moved for 10820 and not for this.

## Not chosen

*Watermark annotations*: a reader who switches annotations off sees none, and a person who wants *DRAFT* there wants it there. *Pretending
protection*: the window says it can be removed.
