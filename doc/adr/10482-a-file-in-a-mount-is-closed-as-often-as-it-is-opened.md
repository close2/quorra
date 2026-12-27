# 10482 — A file in a mount is closed as often as it is opened

Status: accepted. Session 3389. Review 3208 finding B11. Extends ADRs 4136, 6781 and 6829.

## Context

Windows keeps the file a copy or a replacement left in the projected folder until the face discards it, up to a second later. A program that
opens the file again and writes is not asked for: Windows only reports its close. The face knew nothing of that name any more and answered `Ok`.
The bytes were gone at the next look.

## Decision

1. **`Vfs::rest` keeps a write's token and lets go of its bytes.** What is written to the token afterwards replaces what the write filed. An embedded file
   and the information dictionary are filed again (ADR 4136). One page is replaced where the write put it, in the generation the write left. Several
   pages stay refused, because no verb replaces a run of them.
2. **The Windows face writes a second close through that token.** A refusal is a sentence, and where an earlier write is in the document the sentence says so.
3. **A close of a file the face knows nothing of is a sentence**, never `Ok`.
4. **A file that is deleted, made again or replaced strikes out what was noted of the one before it.** The next look would otherwise discard the
   new file for the old one.
5. **One close is answered at a time.** Two programs that close one new name file it once.

## The other two faces, asked the same

| | FUSE | C boundary and KIO |
|---|---|---|
| write, close, write again | a new open is a new write; a duplicate's close is ADR 4136's | each `put` is a write of its own |
| rename over | refused by name | refused by name |
| delete and make again | the names follow the listing (A1404) | the same |
| two programs, one name | the second close is refused: `EEXIST`, or `ESTALE` for a page | the same |

One thing did not hold. A truncation without a handle was applied to the first write in flight at the name, so a second program's open cut the
first program's bytes. It is applied to the last, which is the open it follows.

## Not mended

An empty file made in `attachments/` and never written is not a write (ADR 0864), and nothing says so.
