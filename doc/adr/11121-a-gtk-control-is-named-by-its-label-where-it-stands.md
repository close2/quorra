# 11121 — A GTK control is named by its accessible label, on the controls as they stand

Session 3466. Status: **accepted**; replaces ADR 4926's choice of GTK's *description*, and ADR 4762's
building of every control again when an assistive technology arrives. ISO 32000-2 §14.9.3.

> An alternative name may be specified for an interactive form field (see 12.7, "Forms") which, if
> present, shall be used in place of the actual field name when an interactive PDF processor identifies
> the field in a user-interface.

On the accessibility bus the GTK window's own form controls had no name: a text field was "text", a check
box "check box". There were two reasons.

- **The name was set as a description.** GTK reads a control's name from its label property or from a
  widget that labels it. A placed control has neither, and a description is no substitute.
- **It was set only when a control was built, if somebody was listening then.** A client arrives after
  the first frame, the page is not laid out again for it, and so the controls it found were the
  unnamed ones.

**`controls::named_aloud` sets the label on the controls as they stand**, when the page is first spoken
to a client and whenever controls are placed while one listens, once a control. An entry's inner
`GtkText` is what holds the keyboard, so it has the name too. Nothing is built again, which would take
the keyboard from whoever is typing. The confined GTK window does the same: it has had a bridge of its
own since it began publishing its tree, and its controls were never named at all.

The name stays bounded (ADR 4926). GTK labels a drop-down by the choice it shows, with a relation that
stands over the property, so a drop-down keeps its value as its name and has the field's as its
description; Qt does the same with a combo box on this platform, and `quorra-qt` is given the same
beside it. A window nobody listens to pays nothing.
