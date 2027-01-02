# 11649 — A space that names no stream is the one the window draws

Status: accepted, 2027-01-01. Built in `crates/pdf-archive-convert/src/icc.rs`, `decision.rs` and `fenced.rs`, and
in `crates/pdf-archive/src/survey.rs`. Clauses: ISO 32000-2 §8.6.5.5 and §8.6.5.6; ISO 19005-2 and ISO 19005-4 section 6.2.4.2.
Tests: `tests/archive/spaces_without_a_stream.rs`.

## The problem

`[/ICCBased 9 0 R]` where object 9 is not in the file, or is no stream, or `[/ICCBased null]`. The space has no profile, no
`/N` and no `/Alternate`, and the conversion stopped at it with a sentence about a depth it had not reached.

## What the window draws

It reads no space there. What it paints is DeviceGray until the first `sc`, and after that the device family of as many
components as the operator was given: one, three or four. An image, an `Indexed` or a `Separation` over such a space it does not draw.
A `/DefaultRGB` of this kind it does not apply.

## What can be done, by what each keeps

1. **The `/Alternate`.** It stands in the stream's dictionary, and there is no stream. Nothing to read.
2. **The device family the operands name.** The marks stay what they are and where they are, in the colours the window gives them.
3. **A `Default` entry taken off.** The window applies none, so nothing changes.
4. **The page as a picture.** It looks the same, and its marks are pixels.
5. **Refusal.**

## Decision

The second, and the third for a `Default` entry. Both are written without asking, and the report states them: no loss is taken, since the page shows what it
showed.

It is done where the whole document agrees. Each use of the space is found (the survey records the operand counts of every
`sc`), and where all of them have one count, the space becomes that device family and the output intent covers it. Where the counts differ, where something the
window does not draw uses the space, or where a use is not reached, no one family is true of it. Then the row refuses with a sentence that says so,
and a profile that names `picture:page` for the row gets the page as a picture. `state-every-loss` and `at-least-a-scan` do.

For that the four ICC rows take a picture for a space written in the page's own objects, not only for one in its content.

A stream whose profile cannot be decoded goes the same way: the stream is there, its `/N` and `/Alternate` say the family, and the report names
each such space.

## Cost

A walk of the content, in a document that holds such a space and in no other. A space used with four operands and painted before
any `sc` was DeviceGray's black in the window and is DeviceCMYK's black now; both are black.

An image over such a space could be given a family by counting its samples. The window draws nothing there, so the archive would show what nobody saw,
and that is not done.
