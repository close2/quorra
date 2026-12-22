# 9741 — One question is on the screen, and its answer names it

Session 3222. Status: **accepted**, built in `crates/viewer-host/src/{question_queue,presentation_pump}.rs`,
`crates/viewer-ui/src/bin/quorra/presentation.rs` and `crates/viewer-ffi/src/window.rs`. Context: an audit of the windows;
ADRs 2309, 2329 and 8416; ISO 32000-2 §12.6.2.

`CLAUDE.md`'s *ask* level puts a question to the person and carries out what they answer. Three windows keep one place for
it: `viewer-qt`, `viewer-ffi`'s `quorra_window` and `quorra`. A second question raised while the first stood took that place,
and the first was dropped unsaid. One press is enough, because Table 196's `/Next` is a sequence: a link whose URI action is
followed by a submission raises both. The person read the link's words, or was shown both, and their yes sent the form.

ADR 2309 already had a queue, but only for a window that presents full screen. ADR 8416 already refuses a second *held edit*
in the core, whose answer carries one bit.

## Decision

- **Every dialogue a document raises goes through one queue**, `viewer_host::question_queue::QuestionQueue`. A window takes
  the next one when the place it would stand in is free. A presentation and a dialogue already up are the two reasons to
  wait, and either is said on the status line.
- **Which kinds share a place is the window's to say.** `NativeWindow` gains `script_question_waiting` beside
  `question_waiting`. GTK gives each question a window of its own, whose answer carries what it was about, so only its one
  script window waits. Qt and the C interface have a place per kind. `quorra` draws one card for all three kinds.
- **A place is free when the dialogue has come down, not when its question has gone.** A script's question can be withdrawn
  while its dialogue is up. GTK and the C interface close the dialogue in the same step; Qt's runs an event loop of its own
  and closes later, so Qt counts it as standing until C++ reports it closed. The answer to a script, its withdrawal and the
  answer to a question each put up what waits next.
- **Qt asks again where the host is in use.** Its three dialogues are posted to the event loop and used to do nothing when the
  post arrived while a handler held the host. A dropped post now would hold back every later question, so the post is
  repeated 50 ms later.
- **The queue is generic over the subject**, because `quorra` is no `NativeWindow` and names its subjects itself.
- **In the C interface an answer names its question.** The next question is owed before the answer to the last one returns, so
  a click delivered twice would answer words nobody read. `quorra_owed_question` gives a record's number and
  `quorra_window_answer_question` takes it; any other number is `QUORRA_NO_ANSWER`. `quorra_window_answer` is removed rather
  than given another parameter: a caller built against the old one fails to load, where a changed signature would be called
  with the wrong arguments. `QUORRA_ABI_VERSION` counts the structs passed by value, and none of them changed.
- **A print ended with its key forgets the question about its losses**, as a print ended by its dialogue does. The yes would
  otherwise owe a `PRINT` for a job that is over.

## What it costs

A question that waits is seen later than it was raised. The queue has no bound of its own; what a document can raise in one
command is bounded by the action walk (§12.6.2) and by the script budgets.

The questions a *reader's* key starts — the trusted lists, a policy's copy, revocation, the whole copy after a refused save —
still decline with a sentence where another question waits, and the key offers them again. Nobody answers one of them by
mistake, and a refresh begun minutes after its key would be a surprise.
