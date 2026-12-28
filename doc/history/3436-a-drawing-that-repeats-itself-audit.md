# 3436 — A drawing that repeats itself smaller, read by somebody else

2026-12-27, `pdf-viewer-audit3436`, `round-3436` at `f301aec93`. A read-only audit; no code changed.

- **Subject.** Round 3422 (`f301aec93`), with ADRs 10506 to 10510 as it corrects them.
- **Result.** [Review 3436](../reviews/3436-a-drawing-that-repeats-itself-audit.md), `3436-C01` to `C11`: 2 high, 3 medium, 6 low. The
  patch should not be gated before C01 and C02 are mended; its part in `pdf-model` can go as it is.
- **C01.** Two default colour spaces are told apart by following every reference with no budget, so a file of 1 KB never ends.
- **C02.** A page's profile is replaced in its own object, and ICC colours that name the object move with it, told as no loss.
- **C03, C04.** The bound on copies does not count tables, and an annotation on pages of two sets recolours the first one.
- **C05 to C07.** A page's scanner profile is replaced where the document's is kept, the loss is asked of the whole document, and the
  profile an operator names is not used.
- **C08 to C11.** Object references held as objects, two colour spaces with one colour, text hidden by the first tile, missing tests.
- **The tiling cells.** The rule that draws a form in every tile is right by §8.7.3.1; no case was found that draws too much.
- **The merge notes** against `40aea24ea` are right.
- **Question.** None; Q2929 is unused.
- **Not covered.** What the review lists as not read, ISO 19005's own text first.
- Five fix groups; G1, G2 and G3 share a test file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
