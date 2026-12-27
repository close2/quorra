# 10445 — A confined window asks one thing at a time

Status: accepted. Sessions 3379 and 3405. Findings 3208-B09 and 3404-C04. Builds on ADRs 9741, 9837 and 10370.

Code: `crates/viewer-host/src/question_queue.rs` (`MOST_WAITING`, `InARow`), `crates/viewer-gtk/src/confined/asking.rs`.

## Context

The confined GTK window put up a dialogue for every question as it arrived. Two stood on top of each other, and a press aimed at the first
could answer the second, which a document can time. The other windows keep one card and a queue (ADR 9741).

## Decision

- **Every dialogue a document raises in the confined GTK window goes through one function and one queue for the window**, whichever tab
  asked: this program's questions, a script's `app.alert` and `app.response`, and the password prompt. The next is put up when the one
  before it is answered or withdrawn, as a new dialogue, so no press for one reaches another. The script's matters most, because the
  worker takes its question back when it likes: over another dialogue, its going would hand a press to the one beneath.
- **At most 16 wait.** One more is answered no and the reader is told. A flood of questions is not read by anybody.
- A script's second question while its first is up or waits is dismissed and said, because the script's worker waits for one. A second
  password asked for while the prompt is up or waits is said, and the worker holding the file is told that none comes; the prompt stays about
  its own file. `quorra-confined` does the same with its card.
- **A script's question that waits still runs out** when its time does, and leaves the queue unseen. A tab that closes takes its waiting
  dialogues along, and a worker that ends takes its script's and its prompt.

- **After three dialogues in a row without an act of the person's between them, the window asks whether the document may go on**
  (`InARow`). A dialogue takes the whole window, the other tabs too, so a script that answers each answer with another alert would hold
  them all. At a no, the document's scripts put up no box until its tab closes, and its other questions are declined until the person
  acts in the window again; both are said. The asking dialogue is not lost: it is the next one after a yes. A second try at a password is
  not counted, because the person's own typing asked for it.

**Why this and not a dialogue for one tab only.** A dialogue that left the other tabs free would need a second place for questions, and a
press meant for one could again answer another. Closing the tab at the third alert would lose what was typed into its form. This way
nothing the person typed is touched, whatever they answer.

`quorra-confined` keeps no queue: it answers a question that finds another on the window no, and says so (`ALREADY_ASKED`).

## What it costs

- A question of a tab in the back waits behind one in the front, and is shown over whichever tab is in front then.
- A form that honestly asks more than three things in a row puts one more question before the fourth.
- A file opened by a link in a tab that was told no stays as quiet as the one before it: the worker says which file is open, so its word
  is not one to begin afresh on.
- `quorra-confined` and the windows that run a script in their own process have no such limit. The first holds one document and no other
  tab; in the others a script's budget ends the chain.
- The chooser for a fresh copy is outside the queue. Only a person's own save opens it.
