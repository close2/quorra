# 10271 — A file reads one way in every order, within its allowance

Status: accepted. Session 3339. Answers what review 3284's C01 left. Clauses: ISO 32000-2 §7.3.10, §7.5.7. Completes ADR 10090; rests on
`doc/questions/A1870`. Tests: `crates/pdf-syntax/tests/one_reading.rs`.

## The problem, for any file

`Document::get` answers for an object. The document cannot change, so the answer should be a function of the bytes and never of what the
same document was asked before. Two things were found that made it one: an object stream that needs one of its own members to be read, and
the allowance for refused decodes.

## What was found

- **The first is closed, by ADR 10090.** The tests there asked for one or two objects before a third. Now every way three object streams
  can take their parameters from one another or from outside, 64 files, is read in each of the 720 orders of its six members. With the
  marking of a stream that needs itself taken out, the first file fails. Beside it, 20 000 files made at random were read, with lengths, filters,
  counts, parameters and `/Extends` pointing anywhere, entries that name the wrong stream or offset, and tables to rebuild. Each was read
  in forty orders and none read two ways.
- **The second is a decision of the owner's.** Past four bounds of thrown-away output a document refuses every stream it has not decoded yet
  (`A1711`, `A1870`). An object stream is one of those streams. Asked for first, its members have values; asked for after the spend, they are null.

## Decision

**The allowance stays as it was answered, and an answer it withholds is never silent.** Such an object is what it is alone, or it is null in a
document whose `refuses_to_decode` is true and whose channel holds the cut. A test holds that, for every number of refused streams before it. The
comparison of two signed states asks the same question and says it cannot compare (ADRs 9959, 10091), so nothing is read as unchanged for it.

## Why no construction gives both

Nobody knows whether a stream will be refused before it has run. A document that has read nothing must decode the stream it is asked for, so one
answer means that every stream that decodes alone is always decoded. That is the opposite of refusing the rest. What is left:

- **Object streams outside the allowance, each under a bound taken from its own length.** One answer for objects; the hard bound on wasted work
  becomes one that grows with the file, and a page's content streams would still depend on the order.
- **Every object stream decoded in the file's order before the first answer.** One answer and a hard bound; and a document of many object streams
  opens as slowly as it is long, which principle 2 forbids.
- **What is built.** Only a file that has thrown away 4 GiB meets it.
