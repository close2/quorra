# 11126 — A window is easy to understand when ten sentences about it can be checked

Status: accepted. Session 3468. The owner's word in `doc/questions/A2948`: "Acrobat similarity is not the goal (i consider Acrobat very unintuitive)." Governs ADRs 10750 to
10761, 11127 and every window of the [plan](../products/plan.md).
Built by ADRs 11296, 11298, 11313; what each leaves open stands in it.

## Context

**Elsewhere.** The studies of rounds 3458 to 3464 recorded where thirteen programs keep their commands. That says what people meet, and what they complain about. It does
not say what is good: the largest of them has the longest thread of complaints ([`menus-compared.md`](../products/menus-compared.md)).

**Ours.** The plan called the viewer finished when "a person who knows Acrobat" finds things without help. That measures likeness. A person who never opened a PDF program
is not in it, and a fault everybody shares would pass.

## Decision

1. **A place, a name or a shape is chosen for one of these reasons, in this order**: what the person is trying to do; how few steps it takes; whether one can see where one is and what
   will happen; what the system's own programs do, since the person uses those all day; what most other PDF programs agree on. **That one program has it is no reason**, and an ADR
   that gives it is sent back.
2. **Ten sentences, each with its check.** The window is easy when all ten hold:

| | the sentence | how it is checked |
|---|---|---|
| 1 | One sees where one is. | In every picture the window drive takes, the document's name, the page number and how many, the size, the task and the tool in the hand can be read. |
| 2 | The everyday errands are short. | The table below, walked by the drive by mouse and by key; a step more than it says is red. |
| 3 | Each command has one name and one heading, in every window and in both forms of the tools. | A test over the one table (10750, 11127). |
| 4 | A name says what will happen, before it happens. | Verb and object; a tip of one sentence for each; no entry without a tip. A dialogue that writes a file shows size, pages or losses first. |
| 5 | One sees what happened. | After each command that changes something, the page differs or the message line says it (10759). The drive finds neither: red. |
| 6 | One can always go back. | Ctrl+Z after each change gives the picture from before; Esc leaves every tool and dialogue, one step at a time, and loses nothing. |
| 7 | What cannot be done now says why. | No dimmed entry without a reason in its tip. |
| 8 | Nothing moves or covers the page unasked. | The page's place in the picture is the same before and after a panel's message, a tool's bar or a late line. |
| 9 | Hands, keys and ears reach the same. | Each command by pointer, by key and by the search; each has a name and a role for a screen reader. |
| 10 | A stranger manages. | Before each release and at the look after stage 2: somebody who never saw it gets five errands of the table on paper, no help. We write down where they look first. An errand that fails is a fault with a number. |

3. **The errands and their longest way.** A step is one click, one chord, or one thing typed with Enter. The document is open, and nothing is marked unless it says so.

| errand | steps | errand | steps |
|---|---|---|---|
| go to page 40 | 2 | put a page the right way up, for good | 3 with saving |
| find a word | 2 | take out three pages | 3, the choosing counted once |
| see the whole width | 2 | put two files together | 4 with saving |
| highlight words already marked | 1 | make the file smaller | 3 with saving |
| write a note at a place | 3 | black out words already marked | 3 with saving |
| take back what I did | 1 | read a scan's text | 2 |
| put the tool down | 1 | sign with a file | 5 with the password |
| learn who signed, and whether to believe it | 0; it is said | find a command whose name I do not know | 2 |
| send this without its past (ADR 11330) | 4 with saving; by mouse 5 in GNOME's one menu | read the file as it was before a save (ADR 11332) | 4 |
| read what a signer signed (ADR 11339) | 1 | send this so that only one person can open it (ADR 11375) | 5 with saving; by mouse 6 in GNOME's one menu |
| open again what I had yesterday, the program started from its icon (ADR 11405) | 2 | | |

4. A figure here is changed by an amendment that says why, not by the round that missed it.

**Size.** None of its own: each window's round brings its errands into the drive; the trial is a day of a person.

**Scope.** None.

## Not chosen

*Asking people whether they like it*: they like what they know. *Measuring seconds*: they depend on the hand. *Following one system's guide to the letter*: each is good for its own system and
silent about a hundred commands.
