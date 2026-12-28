# 10664 — A first look is a reading of its own type

Status: accepted. Round 3427. The owner's `doc/questions/A2842`. Extends ADR 10297. Clause: ISO 32000-2 §7.4.9.

Code: `crates/pdf-model/src/content/first_look.rs`, `crates/pdf-model/src/image/jpx.rs` (`first_look`), `crates/pdf-sandbox/src/protocol.rs`
(`Request::JpxCoarser`), `crates/pdf-sandbox/examples/jpx_level_cost.rs`.

## Context

A large JPEG 2000 photograph takes most of a second to decode, and nothing of the page is on the screen meanwhile. The owner agreed to show
a coarser level of it first, on the screen only, with the exact picture in its place afterwards, and not to show a picture twice that decodes
in less than a tenth of a second. §7.4.9 NOTE 3 has such a level in the codestream.

## Decision

**One function asks for a first look, and what it answers has a type of its own.** `first_look::read` answers `FirstLook::Whole`, a page with
nothing coarse in it, or `FirstLook::Coarse`, whose interpretation is had only by a method that says what it is. The request travels in a
private field of a copy of the view state, which ends with the call. `interpret` and every reading under a host's own state decode whole: a
print, an export, a search, a redaction, the converter, the oracle and every test.

**The coarse picture is one level below what the budget would give.** The worker is asked for it by a request of its own, and refuses
where the codestream has no such level. A refusal, or a level that does not decode, leaves the picture to its whole decode.

**A tenth of a second is counted in instructions and predicted from the header.** 107 for each sample of each component and 1 204 for each byte,
fitted over 39 codestreams of the pdf.js corpus from a tenth of a megapixel up, counted with `perf stat -e instructions:u`. The sum is within
27 % of each of them. ADR 10297's 3 210 million instructions took 0.8 seconds, so a tenth of a second is 400 million. No clock is read, so
which picture a page shows first is a function of the bytes. The coarser level costs 27 to 54 % of the whole in these files: the page itself comes
that much later than it would without a first look.

**A picture whose samples are not amounts is decoded once.** A stencil's samples are a shape (§8.9.6.2), a colour key's are compared
(§8.9.6.4), and an `Indexed` space's are places in a table (§8.6.6.3).

**Nothing coarse is kept.** The document's store of decoded pictures takes no coarse one, and one it holds whole is drawn whole.

## The cases walked

| case | what stands there |
|---|---|
| a picture used twice | the coarse one at both places from one decode, then the exact one at both |
| a soft mask or an explicit mask | the mask whole, the picture coarse; a mask has a grid of its own |
| `/SMaskInData` | colour and opacity coarse together, from one level |
| `Separation`, `DeviceN` | coarse: the samples are amounts of an ink |
| within a pattern, a form or a transparency group | coarse, by the one path every image takes |
| an inline image | whole: `JPXDecode` is no inline filter (§8.9.7) |
| damage past the coarser level | the coarse one, then what is drawn of the damaged picture without a first look |
| damage every level needs | nothing coarse; refused once, as without a first look |
| the worker ends or is out of time over the coarser level | the whole decode, which answers for itself |
| memory while both are held | the coarse list, a quarter of the picture's samples, until the exact one is installed |

The decoder is lenient, and no codestream was found whose coarser level decodes and whose whole is refused. Such a page would lose the picture
when it is read, and say so then, because the page itself is read as it always was.
