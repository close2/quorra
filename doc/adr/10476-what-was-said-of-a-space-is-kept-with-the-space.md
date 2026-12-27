# 10476 — What reading a colour space had to say is kept with the space, and said each time it is used

Status: accepted. Session 3385. Findings 3384-C02 and C07, 3376-N04. ISO 32000-2 §8.6.8, §11.6.6 and §11.4.7. Extends
[ADR 10418](10418-what-was-put-in-place-of-a-damaged-colour-space-is-said-on-the-page.md).

Code: `NamedSpace::told` (`crates/pdf-model/src/content/named_spaces.rs`), `Heard` (`crates/pdf-model/src/content/icc_spaces.rs`),
`DocumentMemo::profile` (`crates/pdf-model/src/content/document_memo.rs`), `Interpreter::blending_space_of` and
`Interpreter::hear_blending_space` (`crates/pdf-model/src/content/colour.rs`).

## Context

A space that had something to say was not remembered, so that each `cs` would say it again. Such a space was read again at each `cs`, its
function and its table with it. Three other places remembered the space and not the news: a group's `/CS`, read before the first
operator; the page's own `/CS`, read before there is a report; and the document's memory, from which every page after the first is
answered. Whether a page was told depended on who had read the space first.

## Decision

**A space is remembered with what was said of it**, by its stream where the stream's profile is used and by its name otherwise
([ADR 10525](10525-an-alternate-is-held-by-the-dictionary-that-named-it.md)). Every answer from a memory says it again. The page's report is a set, so the page has
it once. It has to be said again rather than once: a run may be taken back, its report with it, while the memory stays.

**A group's `/CS` is heard where the group is drawn**, and the page's where the page is finished. The functions that choose what a group is
composited in read the entry for themselves and hold no report. Only the space of an isolated group is heard, since no other is used.

## What it costs

- A page whose group states a damaged space is told so though no mark is painted in that space by name. The group is composited in it.
- An operator that meets a remembered space with news allocates its name, to report under. A sound space does not.
