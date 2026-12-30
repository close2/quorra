# 4148 — Free text is drawn by a shared drag and typed into a dialogue in the toolkit windows

Session 2428. Status: **accepted**, amended by ADR 11313 (the words are typed where the box stands). Context: review 2392 finding Q08; ADR 0238 (`Edit::FreeText` from
a drag); ADR 2886 (`t` is §12.5.6.6's free text); `doc/todo/30`.

`t` in the Qt and GTK windows answered "this host cannot draw a §12.5.6.6 free text annotation
yet". `Edit::FreeText` and `Edit::SetFreeText` were sent only by `quorra`.

**Decision.** `viewer_host::Annotating`, held in `Showing`, is the press state both toolkit windows
share. `t` arms it. The next press is one corner and the release is the other, and the window sends
`Edit::FreeText` in `FREE_TEXT_INK`. That colour is the three windows' one choice, now stated in
`viewer_host` and used by `quorra` too. The window then asks `Query::FreeTextAt` in the middle of
the rectangle and puts up its editor on the annotation. If nothing was made, it says
`NO_FREE_TEXT`: a rectangle with no area makes none, and an *ask* level may be holding the edit.
A later press on a free text annotation this session added opens the editor again
(`Placed::Retype`). `FreeTextAt` answers for no other annotation, so other presses still go to the
page. The same state carries a file chosen for a page to the press that places it (ADR 4147).

**The editor is a dialogue, not a caret on the page.** `quorra` draws its own page and lays the
annotation's text out under a caret as it is typed. These windows show a frame the core drew, and
the core draws the annotation from its `/Contents`. An in-place editor would need the annotation's
laid-out lines and caret positions from the core, and no `Query` answers them. So the text is
typed into `QInputDialog::getMultiLineText` or a `GtkTextView`, and the accepted text goes out as
`Edit::SetFreeText`. The page redraws when the dialogue is accepted, not at each keystroke.

**Evidence.** Qt: `reaches_every_edit::a_free_text_annotation_is_drawn_typed_and_retyped` drags,
accepts a text, reads it back through `Query::FreeTextAt`, and presses the annotation again to get
the editor back with that text. GTK: `chrome_tests::a_free_text_annotation_is_drawn_and_typed_into`
does the same through the `GtkTextView` and its OK button on Xvfb.
