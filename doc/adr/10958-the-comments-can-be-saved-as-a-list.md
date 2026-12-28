# 10958 — The comments can be saved as a list

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Clauses: ISO 32000-2 §12.5.6.2. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Print or save a summary: PDF-XChange groups and sorts by page, kind, author, date, subject or colour, can leave replies out and
writes several formats [X-summary]; Acrobat puts it into the print dialogue, comments beside the page with lines or on pages of their own [A-summary].
It goes wrong on crowded pages, where lines cross.

**In special tools.** Zotero turns all highlights into a note, each with a link to its page [Z-zotero].

**In ours.** Nothing, and no list to save yet (ADR 10957).

## Decision

Yes, small.

1. In the Comments tab, **Save the list…**: text, Markdown, HTML or a table, chosen by the name's ending.
2. It saves what the tab shows, in its order and with its filter, and says so in its first line.
3. Each line has page, marked words, comment, author, day, state. In Markdown and HTML the page is a link into the file at that page.
4. **Copy the list** beside it, because it often goes into a message.

This is better than a page with crossing lines, and it is what people do with a summary: work through it elsewhere.

**Beneath the window.** The link is a fragment by page, which our own reader follows already.

**Scope.** None of `CLAUDE.md` needs to change: what is written is a list in another format and no PDF page.

**Size.** One round after ADR 10957.

**In charge.** This ADR for writing the list out; point 6 of ADR 10832 leads here.

## Not chosen

- A summary as a PDF page: composing a page from text is excluded, and a browser prints the HTML.
- A summary in sentences by an assistant (ADR 10987).
