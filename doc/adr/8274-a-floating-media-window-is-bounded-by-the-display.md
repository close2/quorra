# 8274 — A floating media window is bounded by the display

Session 3008. Status: **accepted**, built in `crates/viewer-gtk/src/host/media_window.rs` (`floating_default`).
Context: ADRs 2250, 3587. Answers review 2393's H11. Tests: `viewer-gtk` `host::media_window::tests::*`.

## Decision

Table 295's `/D` is "the width and height of the window in pixels" and the document may write any integer. Where the
window is made, each side is held within the logical size of the monitor holding the document's window, or within
65 536 logical pixels (the rich-media path's bound) where none is known, at the fractional scale `surface_scale`
reads (ADR 2250) rather than the whole one. A window the bound made smaller is resizable whatever `/R` says, because
`/R` is about the size the document stated, and the sentence that names the size says it was bounded. The picture
drawn before GTK allocates the widget is drawn at the bounded size. `pdf_model`'s value stays the document's, so
`media/screen.rs` is unchanged: the display is known only here (principle 3's budget placed where it can be measured).
