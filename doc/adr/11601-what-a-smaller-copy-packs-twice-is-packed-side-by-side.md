# 11601 — What a smaller copy packs twice is packed side by side, or once

Status: accepted and built. Session 3547.
Code: `crates/pdf-transform/src/smaller/picture.rs`, `smaller/shorten.rs`, `smaller/page.rs`.
Clauses: none; the bytes that are written are the same.

## The question

*Make Smaller…* let a person wait ten seconds for its first size of ISO 32000-2 and half a minute or more for the last of a heavy map. A profile of the program that works it out
says where that time goes. Nearly all of it is packing (`/FlateDecode` at the highest level), one stream after another on one processor:

| document | way | where the time goes |
|---|---|---|
| ISO 32000-2, 19 MB | *Lose nothing* | 7 of 8 s or more: every stream of the file packed anew, and the file written |
| | *Good for the screen* | half: the pictures, each packed twice, plain and with PNG's predictor, for the smaller to be kept; then the rest of the file as above |
| a map of 1.7 million instructions, 8 MB | *Good for the screen* | 10 of 18 s: the page's content packed as it was and as it is shortened, to compare the two; 5 s the page drawn before and after, to see that it looks the same |
| | and drawn as a picture | another 4 s for packing the same shortened content a second time, and the drawing |

## Decision

1. **The two packings of a picture, and the two of a content, run side by side.** Neither needs the other. It costs one more worker of `rayon`, and the memory of the second packed copy, which was held before too.
2. **A content that was just packed is not packed again to be weighed.** The step that draws a heavy page asks what the page takes. Where the step before it packed that one stream, its length is the answer. That it is the same content is checked byte by byte.

What is written is byte for byte what it was, and so is what is said of it (both documents, each way).

The least of five or six runs, old and new in turn, on a machine with every processor busy:

| | before | now |
|---|---|---|
| ISO 32000-2, *Good for the screen* | 25.3 s | 20.8 s |
| the map, *Good for the screen* | 17.4 s | 13.2 s |
| the map, drawn as well | 36.3 s | 26.7 s |

With every processor busy a single run can also come out slower than before.

## Not chosen

**All streams of the file packed side by side.** It is the larger gain, for every way. It needs a bound on how many decoded streams are held at once inside the worker's memory, so it is a design of its own.

**One worker for all three ways.** *Good* and *As small as can be read* shorten the same content to the same digits, each in a process of its own, 5 s for ISO 32000-2 and 12 for the map. One process would do it once, and would then hold both results, and *Stop* would have to end one of two.

**A lower level of packing for the size that is shown.** The size shown would not be the size written.
