# 11570 — Both sides of the seat are held to each other

Status: accepted. Session 3542. Builds on [ADR 11568](11568-the-seats-confined-side-waits-on-a-thread-of-its-own.md), [ADR 11569](11569-a-window-draws-the-last-answer-and-decides-on-the-current-one.md).

Code: `crates/viewer-seat/tests/both_sides.rs`.

## Context

A window that changes from one side of the seat to the other must not show it. What a page looks like is held to the standard elsewhere; this is about two ways to one viewer.

## Decision

One list of commands runs through both sides over eighteen small documents, chosen for what each has a window ask or draw. After every command the events, some forty-five answers and every pixel are the same; at
the start and the end the twenty-two answers of the panels are too. The test's comment names the documents and what each is for.

**What may differ is stated, and held in another way**:

- *When something is heard.* The test waits after each command.
- *`Event::NeedsRender`, and how many times `Event::Damage` is said.* A small page crosses as pixels and is asked of nobody, and one that is asked for damages the window when it is read and when it is drawn. Held is what they are for:
  where the picture changed both windows were told to draw, and the pictures are the same.
- *When the title of the page's section is first said.* It is read after page one on a thread, the window's or the worker's, and the worker says it beside the next command. The test waits for both.
- *A page for paper and the attached files*, which the confined side does not answer.

**Neither side uses a font of the machine.** The worker reaches none, and the seat lends it none yet. Until it does, a document that names a font it does not embed is drawn with another in the worker. A window cannot
take the confined side before that.

## Not chosen

- *A count of differences allowed.* Each difference has a name, or it is a fault.
- *The whole corpus.* The pages are the corpus walks' work; here a document earns its place by a question it makes a window ask.
