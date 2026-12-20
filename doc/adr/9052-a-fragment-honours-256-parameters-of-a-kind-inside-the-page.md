# 9052 — A fragment honours 256 parameters of a kind, inside the page

Session 3106. Status: **accepted, built** (`viewer-core`'s `open/fragments.rs`:
`PARAMETERS_PER_KIND`, `within_budget`, `in_default_user_space`). Context: review 2501-I07 and
I08; ISO 32000-2 Annex O (Table O.4); `CLAUDE.md` principles 1 and 3.

## The question

`Fragment::parse` is linear in its input, and what the viewer does with its output is not: each
`highlight` is a quadrilateral drawn on every frame for the document's life, each `search` word a
needle every search step scans for. A fragment comes from a command line, a C caller or a program
that starts the viewer on a URL. Annex O states no bound. Separately, a negative `zoom` was dropped
without a note, and a `viewrect` or `zoom` corner near `f32::MAX` overflowed to infinity.

## The decision

- **256 parameters of each kind, and 256 words in one `search`**, the rest named once in one note
  per kind. Far past what a person writes by hand; a frame's highlights stay a small fraction of a
  page's own drawing.
- **A negative zoom is said**, as an out-of-range positive one is, and the page keeps the
  magnification it has, which is what Table 149 makes a zoom of zero mean.
- **A fragment's corner is kept inside the page's display box.** A corner or an edge beyond the page
  names no part of the document to show, so the nearest one on the page stands for it, which is a
  choice: the annex measures from the page and says nothing of points off it. `viewrect`'s far
  corner goes through the same conversion as its near one, so the sum that overflowed is clamped.

## What it costs

A `viewrect` drawn partly off the page fits the part on the page rather than the whole rectangle.
