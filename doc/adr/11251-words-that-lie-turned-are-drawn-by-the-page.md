# 11251 — Words that lie turned are drawn by the page, and the control over them waits for the keyboard

Status: accepted, 2026-12-29. Session 3487. Narrows ADR [0245](0245-a-page-without-the-pictures-somebody-else-is-drawing.md)'s set of delegated widgets. Clauses: ISO 32000-2 §7.7.3.3 (`/Rotate`), §12.5.6.19 Table 192 (`/R`), §6.3.2.2. Code: `pdf_model::form::{Widget::words_turned, delegated_widgets}`, `viewer_host::in_use`, `viewer-gtk`'s `controls::place`, the Qt window's `placeControls`, the Windows window's `PageControls.Stand`, `quorra_field_widget_words_turned`. Tests: `words_that_lie_turned_stay_on_the_page`, `a_control_in_use_over_turned_words_lies_along_its_longer_side`, `a_control_over_turned_words_is_seen_while_it_has_the_keyboard`, the Qt window's `form_checks`.

## Context

GTK, Qt and WinUI put their own controls over a form's fields, and the page leaves those fields out. Such a control writes upright. On a page turned by a quarter its box is as narrow as one line is high, so a name in it showed two or three letters. A file whose page states `/Rotate` had this before; since a person can turn the view (ADR [11248](11248-a-turned-view-is-the-viewers-and-never-the-files.md)) every form has it.

## Decision

1. **A widget whose words do not stand upright stays the page's to draw.** The turn is the page's `/Rotate`, the reader's own turn in it, less Table 192's `/R`. A form laid out on its side with both at 90 stands upright and keeps its controls as they were.
2. **The control is still there, unseen.** It takes the press and the keyboard. While it has the keyboard it is seen: upright, as wide as the longer side of the field, inside the window and over its neighbours. When the keyboard leaves, the page shows the new value, turned as the rest of the page is.
3. **Only where there are words.** An empty field and a check box keep their control in sight. There is nothing in them to lie wrong, and the control is what shows that something can be put there.
4. The rule is stated once, in `pdf-model`, and each window is told the answer with the field. What the page leaves out and what a window shows cannot then differ.

## Not chosen

*Turning the control itself.* GTK can turn a child of a `GtkFixed`; the confined window's overlay, Qt's widgets and their lists cannot be turned, and a drop-down's list would open upright from a turned box.

*A control at the longer side's width all the time.* It would cover the page beside the field.

## What it costs

A field on a turned page is drawn anew with each letter typed, as the own-drawn window does for every field.
