# 11549 — The steps of a list cross the C interface as the same act again

Status: accepted. Session 3535. Extends [11389](11389-a-dialogue-that-is-a-list-crosses-as-its-words-and-one-answer.md).

## Decision

The copy for certain people crosses with the calls that stand, and no new one:

- `QUORRA_ACT_COPY_FOR_PEOPLE` is the act of the menu, and the act that `quorra_window_list_answer` names where another step follows. The caller reads the list for that act and shows it, as it did the first time. It counts no
  steps and knows none.
- In a list with one answer whose `QUORRA_LIST_CHOOSE_TITLE` is not empty, the second button opens a chooser for files. The caller gives the ticks as they stand and then the paths, one on a line, by
  `quorra_window_list_give`, and shows the same list again.
- `QUORRA_LIST_CHOOSE_ENDINGS` is new among the parts of a list: the endings the chooser is for, so that no caller has a list of them.

The step that waits belongs to the document it is asked of. With another one in front the act begins anew, and so it does when a person asks for it again.

The Windows window says what stands over any such list as the help of the dialogue, which a screen reader says with its title: that nobody has checked the certificates must not be only
there to be seen.

## Not chosen

- The certificates as bytes across the interface: the library reads a file of the person's under its own bounds, and a caller that read it would need the same.
- A call for each step. The interface would have the conversation written into it, and a step more would break every caller.

## Cost

A path with a line break in it cannot be given. Windows allows none in a name, and elsewhere such a file is not found and named as such.
