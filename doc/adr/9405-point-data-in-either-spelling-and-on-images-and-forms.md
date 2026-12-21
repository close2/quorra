# 9405 — Point data is recognised in either spelling, and on an image or a form

Status: accepted. Answers review 2377's M06, and M07's two comments.

## Context

§12.10.5: "\[t]he value of a PtData entry is a point data dictionary or an array of point data
dictionaries", and Table 87 and Table 95 give an image and a form `/PtData` as Table 265 gives a
viewport. `Viewport::has_point_data` was set only for a viewport's dictionary spelling, never for an
image's or a form's region, and its comment said the data "is not read" while `point_data` read it.

## Decision

`has_point_data` is `point_data`'s list being non-empty, for a viewport and for a `MeasuredXObject`,
which reads its own `/PtData` when the interpreter reports where it was drawn. The comment states what
`point_data` reads and that nothing shown uses `/LAT /LON /ALT` yet.

## What is left

Showing the altitude §12.10.5's `LAT`/`LON`/`ALT` names is not built: it needs a place in the
measuring panel's position readout, and is the remainder of M06.
