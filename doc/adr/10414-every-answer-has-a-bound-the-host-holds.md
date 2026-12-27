# 10414 — Every answer that crosses the wire has a bound the host holds

Status: accepted. Session 3373. Review 3208 finding B14. Extends ADRs 3931, 4041 and 10413.

## Context

A worker reads a hostile file, so what it answers is the file's. A bound the worker keeps is no bound. This lists every kind of
answer, what bounds it on the host's side, and what was mended.

## The transport, under every worker

| answer | bound | what happens past it |
|---|---|---|
| any frame | `MAX_MESSAGE`; the buffer grows as bytes arrive (ADR 3931) | the frame is refused |
| a request for a resource | `MAX_RESOURCE_REQUEST` bytes, `MAX_RESOURCE_REQUESTS` in a worker's life | answered with nothing |
| a notice | `MAX_NOTICE` bytes; none is kept | read past |
| time | none, by decision: the host's `Canceller` ends the worker | — |

## pdf-vfs

| answer | bound |
|---|---|
| a list | `MOST_LISTED` entries, and no more than the bytes left can hold. **Mended**: the count was the worker's |
| an inventory | `MOST_INVENTORY` bytes, names of 255 bytes, and as many images as a directory lists. **Mended** |
| a refusal, a warning, a reason | `SENTENCE_BYTES`, escaped. `MOST_WARNINGS` warnings, and the rest counted. **Mended** |
| a document's joined text | the stream limit the mount was given. **Mended** |
| what the host remembers of answers | `MOST_NOTED` bytes. **Mended**: the notes had no ceiling of their own |

## viewer-confined

| answer | bound |
|---|---|
| a list in a reply | no more than the bytes left can hold; pages at `MOST_PAGES` |
| a display list | its count against the least an operation takes |
| pixels | the renderer's extent and pixel ceilings, and the exact size |
| a refusal | `SENTENCE_BYTES` |
| a script call | `MAX_RUNNERS` runners, each run under the script worker's budgets; a call keeps nothing |

A reply is decoded before its kind is compared with the question's. What that costs is bounded by the frame, so it is left.
The memory budget of pages left behind counts their encoded bytes; a decoded list is a fixed multiple of them.

## pdf-transform

| answer | bound |
|---|---|
| outputs open at once | `OpenedSinks::MOST_OPEN` (ADR 4041) |
| outputs in a pass, and a name | `MOST_NAMED`, `LONGEST_NAME`. **Mended**: the broker kept every name |
| bytes written in a pass | `MOST_WRITTEN`. **Mended**: a worker could fill the disk |
| lines printed in a run | `Said::MOST` bytes, and past it the run ends. **Mended** |
| the archive panel's lines | a sentence each, `MOST_LINES` of them, and the rest counted. **Mended** |
| the archive panel's outputs, held in memory | `MOST_HELD` bytes together. **Mended** |

ADR 4041 left the number of outputs to the verb. It is still the verb's below a count no document reaches.

## Media, script, codecs and printing

| answer | bound |
|---|---|
| decoded samples and pictures | the exact size the request implies; checked by the host |
| a film's tables | `MAX_ACCESS_UNITS`, `MAX_TOP_LEVEL_BOXES`, `MAX_WAVE_WINDOWS`; a processor budget for each request |
| a script's effects and questions | counts, `MAX_QUESTIONS`, `MAX_VALUE_BYTES`, a wall-clock budget, `MAX_DEATHS` |
| a codec's answer | `MAX_RESPONSE`, the exact size, a processor budget |
| a print worker's message | a ceiling on its header and on its payload; nothing is kept between messages |

These held already. The frame is the bound on what is read before the size of a media answer is compared.

## Consequences

No bound is near what an honest file makes. Each is a chosen number, not the standard's, and is written where it is held.
`--in-process` has none of the transform's: there is no wire there, and the person chose it.
