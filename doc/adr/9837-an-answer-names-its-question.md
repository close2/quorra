# 9837 — An answer names its question, and a question goes with its file

Status: accepted. Session 3238. Review 3237 finding C01. Clauses: ISO 32000-2 §12.6.4.3, §12.6.2, §12.6.3, §12.7.6.4,
§12.11.6. Extends ADRs 9741 and 9742.

## Context

A question a document raises waits for a person, and longer now that a second waits behind the first (ADR 9741). It was kept
with the name of its tab. A tab's name is the host's and outlives the file in it: §12.6.4.3's jump without `/NewWindow` puts
another file there, a file changed on disk is read again, a tab closes. A yes given to one file's scripts was carried out on
whichever file stood in the tab when it arrived, and that file's own question was never put. The same held for an import, a
file to open in place, a restricted operation and full screen.

`CLAUDE.md` puts the four levels under *A document's restrictions are the reader's to set*. At *ask*, a yes is to the words on
the screen.

## Decision

**1. The core gives every question a number, and an answer says which it answers.** `Event::NeedsFile`, `Asking`,
`AskingToRunScripts` and `ScriptAsking` carry a `QuestionNumber`, never given twice by one viewer. `Command::InAnswerTo` holds
it beside the command that answers. A number whose question went with its file, or was answered already, is carried out
nowhere, and that is said where it would have released something. The numbers are given in one place, where a command ends,
so that a site that raises a question cannot forget to.

**2. A host that names no question cannot grant by leaving it out.** A bare `Answer`, `AnswerScripts`, `AnswerScript`,
`Supply`, `SupplyFor` or `Respond` to an import answers the document's oldest question of its kind, and only while no file that
has gone from under the name left a question of that kind unanswered. After that every bare answer of the kind is refused under
that name, and said; one that states its number is carried out. Spending the first bare yes on the file that went would not
do: a host may put its questions in any order, and a no to the new file followed by a yes meant for the old one would then run
the new one's scripts. A host that answers each question before its file goes meets nothing new.

**3. A question is withdrawn with its file, and said.** `viewer_host::asker::Files` follows `Event::Opened` and `Event::Closed`
in every window. A question that waits is taken out of the queue. One on the screen of a toolkit stays, since its words are
still true of what was asked, and a yes to it is refused where it would be carried out; a script's comes down, because the
script that waited for it is gone. The two windows that draw their own card take the card down.

**4. A link and a composed request outlive a close, and no replacement.** Table 200's `/WC` runs before the document closes and
its script may ask for either (ADR 7253). Neither needs the document. After another file stands in the tab, both are withdrawn.

**5. A server's answer that arrives for a file that has gone is imported nowhere** and is said; a document it answered with
still opens in a tab of its own. A fetched import carries the number of the request it was fetched for, so that two files
naming one URL are two requests.

**6. A confined worker started afresh numbers from the beginning**, so what its predecessor asked is withdrawn on this side when
the new one is started.

## What was not taken

- *A host-side check alone.* Five windows and any caller of the C interface would each have to remember it.
- *A generation in `DocumentId`.* It would reach every command and event, and the C interface, to tell apart what four events
  need told apart.
- *A number on `Answer` and `SupplyFor` themselves.* A bare one stays meaningful for a host with one file per name, and the C
  interface keeps its functions; the wrapper adds one variant and no field.
- *A numbered twin of each of the C interface's five answers.* One call before the answer says the same with one entry point.

## Consequences

`quorra_event_question` reads the number of a question off its event and `quorra_answering` says which one the next answer on a
`quorra_viewer` is to; without it an answer is bare, under rule 2. The C interface's window answers by number itself. The
confined wire carries the number on four events and one new command, and its greeting moves.
