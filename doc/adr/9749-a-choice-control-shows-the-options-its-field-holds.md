# 9749 — A choice control shows the options its field holds

Session 3224. Status: **accepted**. Answers reviews 3206 (W21, W22) and 3215 (A01, A02). Extends ADRs 0630 and 1604.
Clauses: ISO 32000-2 §12.7.4.2, §12.7.5.4. Code: `write_back`, `show_the_option` and `place` in `crates/viewer-gtk/src/controls.rs`,
`placeControls` in `crates/viewer-qt/cpp/window.cpp`.

## Context

The windows of this tree that place a toolkit's controls leave the widget's appearance off the page, so the control is
all a person sees of the value. ADR 0630 made a check box follow its field after it was built. The choice controls did
not:

- GTK set a drop-down's and a list's selection when it built them and never again. An undo, a reset, an import or the
  field's other widget left the old option on the screen, and a save wrote another.
- Qt set a drop-down's index only where the field held an option. Qt makes the first item added to an empty combo box
  the current one, so a field nobody had answered showed its first option, and choosing that option changed nothing and
  sent nothing. §12.7.5.4: "The default value of V is null , indicating that no item is currently selected."
- GTK has the same fault by another way. A `GtkDropDown` over a list with a row in it always has one selected:
  `GTK_INVALID_LIST_POSITION` changes nothing there (GTK 4.18.6), so asking for no selection, as this window did, left
  the first option shown.
- Two options with one label, or one with an empty label, sent nothing from Qt, which was listening to the box's text.

## Decision

1. **Every write-back sets the whole selection, the empty one included.** An editable combo box shows the option's row
   and the field's text, and its text where the value is no option (Table 233 bit 19); without the keyboard the text is
   the one Table 199's `/F` displays, as in every other text control (ADR 1604).
2. **GTK's drop-down has an empty row above the options while the field holds none of them,** and loses it with the first
   choice. The row is this window's and is never sent. GTK reports the row once more when the answer takes the empty one
   away, so the control remembers the option it shows and a repeat is not a second choice.
3. **A read-only choice goes back to what the field holds now,** not to what it held when the control was built.
4. **The echo of an empty password is written back.** Table 231 bit 14's bullets still never are: they say how many
   characters there are and not which. None at all is a value the control can show, so a password field that was reset
   empties its control.
5. **A change the answer does not hold yet is not written over.** The confined GTK window sends one batch at a time and
   holds what a person does meanwhile, so the answer that comes back is older than the control. That window names the
   fields whose change is out or held, and their controls are placed and not written until an answer holds the change.

## Consequences

The fifth point is wider than choice controls: a letter typed while the worker was busy used to be taken off its entry
until the next answer, and a second letter typed in between went onto the shorter text. A password field undone to an
earlier value, not to an empty one, still shows the later characters, because the window is not told which they are.
