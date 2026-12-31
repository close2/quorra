# 11505 — What the window answers is held to how each file was made

Status: accepted, 2026-12-31. Makes [11464](11464-the-line-above-the-page-says-what-was-changed.md), point 3, and
[11105](11105-a-change-is-as-loud-as-what-it-does-to-a-reader.md) more exact.
Code: `crates/viewer-host/src/signed_changes/words.rs`, `crates/viewer-host/src/message_line/signed.rs`, `crates/pdf-difference/src/look.rs`.

## The question

Stage 2 of the plan is done when the window says the right thing over every signed file that was made for it. What is right follows from how a file was made
and not from what a window says. Held to that, seven sentences or flags were wrong or said less than was known.

## Decision

- **`the_answer_over_each_changed_file.rs` holds the first sentence, each flag and its place** for all of them, without a display. A new made file fails it until it
  has an answer.
- **A field that was filled in names only who signed before that.** Who signed afterwards signed it as it is.
- **The reason stays.** Where one person signed and something stands against who they are, the sentence on the change is followed by that reason (*ran out on*, *made the
  certificate themselves*), and by *Who signed cannot be confirmed* only where several signed.
- **A signature that was taken out is said with the name it had**, where only one can be meant.
- **What covers the page says what is beneath**: *Under it: “100”*, in the flag and in the card, with what stands there now. Where a picture or a line lies beneath, no
  words are claimed: neither *nothing* nor a guess.
- **A signature's box that shows something else than when that signature was made is a change** as loud as any other. That somebody signed in an empty box is
  none (ISO 32000-2 §12.7.5.5).
- **A field whose picture is the old one** is said to have been changed while its picture stayed. Which of the two a window shows depends on who draws the field, so the
  sentence does not say what one sees.

## Not chosen

*A picture of each window as the test.* It fails for a font and passes a wrong sentence.
