# 9851 — The two profiles for the screen differ by a list

Status: accepted, 2026-12-23; the built part is `crates/pdf-archive-convert/tests/profiles.rs` (`DIFFERENCES`).
Context: the owner's words of 2026-12-22, ADRs 9847 to 9849.

## The question

`as-shown` and `at-least-a-scan` both write what the window showed. The owner's words are that the
difference between them is very little. It had grown by an answer at a time, and nobody saw the sum.

## Decision

Every difference is one row of `DIFFERENCES`, with its reason. The test compares the two files key by
key, in both directions: a difference not listed fails, and so does a listed one that is gone. An
answer is compared as text, so a key the reader gains later is compared too, and an absent key is
different from `stop` spelled out.

The reasons are five, and each is owed a mitigation that would end it: marks no page can carry, an
annotation's stand-in face, a face that is not the window's, a grey that becomes the press's black,
and one ink defined two ways. A sixth is flags no shape names. In every one `as-shown` stops because
the window's picture would change, and `at-least-a-scan` goes on because no archive is worse.
