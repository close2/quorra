# Review 3215 — a form's fields, and what assistive technology is told

2026-12-22. A read-only audit of how a form's fields reach the screen and a screen reader: the
structure tree and its reading order, the platform tree built from it, the view state's field files,
and the controls each toolkit window places over the page. It audits `4270a794a` and was worked in
the worktree `pdf-viewer-audit3215`. Nothing was built or run. Each finding is evidence from reading
the code against the clause, and each names the failing test a fix round writes first.

Findings:
[`3215-a-form-s-fields-and-what-assistive-technology-is-told-audit/findings.json`](3215-a-form-s-fields-and-what-assistive-technology-is-told-audit/findings.json),
`3215-A01` to `A17`: **17 findings: 3 high, 10 medium, 4 low.**

## The question

Does a field's control or appearance show something other than its value? Is a widget of a field with
several left behind? Is what a screen reader is told what the page draws, in the structure's order and
in the right language? Do a hostile structure tree and a hostile form stay inside a budget? Does an
edit asked for by assistive technology take the path a pointer's takes?

## The ones to take first

- **A01.** Both GTK windows leave a drop-down or a list box showing its old option when the value
  changes any other way: the field's second widget, an undo, a reset, an import. The page draws nothing
  beneath, so what is seen and what is saved differ.
- **A02.** The Qt window shows the first option of an unanswered drop-down as if it had been chosen, and
  that option then cannot be chosen.
- **A03.** On a tagged page a hidden field is announced with its value and a click that does nothing.

## Where the findings gather

- **The controls of the toolkit windows** (A01, A02, A06, A13, A15). Each window writes a value back
  into its controls by its own code, and each leaves out a different case. All three decide whether to
  build a control again from its name and annotation alone (A06).
- **A gate or a list that knows only one of two routes** (A03, A05). A widget reaches the tree through
  a structure element or as one no element names. The flags are asked on the second route only, and a
  widget beside the first of an element's widgets is on neither.
- **The order and the pieces text is read in** (A04, A08, A09). The readback is in drawing order, and
  three readers take that for nesting order, logical order and left-to-right advance.
- **Products and squares** (A10, A11, A12). The depth, the node count and the kids are bounded and the
  reader is told of a cut; the work done for each node is not bounded.

## What holds

- An assistive technology's click goes the way a pointer's does in the winit, GTK, confined GTK and Qt
  windows: `viewer_host::clicked` decides the toggle, the same edit carries it, and a press and a
  release follow. It lands inside the annotation and not in the middle of a two-line element.
- The inheritable keys are read through one ancestor walk that ends on a cycle. A field's calculation,
  keystroke, validation and format scripts run in the order the clauses give, on the field's name.
- A saved value goes on the field and not on one of its widgets, and a reset moves an inherited value
  down to the fields it did not select.
- The role map, class map, attribute owners and table header search end on cycles, and a shared kid is
  entered once. A cut is said in the page's status.
- A read-only field stays reachable, is said to be read-only, and refuses the change.

## Alarms that did not stand

- A widget inside an `Artifact` element is announced: chosen, ADR 7406 and ADR 4352.
- /ActualText over a sequence that shows no glyph is spoken: the clause's own case.
- A `P` that names a widget is not given the control's role: ADR 0338, decision 3.
- The keystroke event of a choice was suspected of carrying an edit between two labels; it carries the
  whole label.
- A password control that is never written back is the rule of ADR 0247.

## What was read, and what was not

Read whole: `viewer-accessibility`'s `tree`, `bridge`, `role`, `reading` and `control_name`;
`pdf-model`'s `accessibility`, `structure` and its `owners`, `roles`, `attributes`, `tables` and
`inline`, `form`, and `view`'s `fields`, `field_tree`, `actions` and `scripts/{calculation,commit,
keystroke,edits,events}`; `viewer-core`'s `viewer/accessibility`; `viewer-gtk`'s `controls`;
`viewer-ffi`'s `form`; the Windows window's `Controls.cs`.

Read in part: `viewer-core`'s `accessibility` (its tests not), `select` and `viewer/geometry`;
`inheritance`, `tab_order`, `structure/logical`, `view/{markup,annotations,writing}`,
`view/scripts/{form,queries}`, `viewer-host`'s `form`, the accessibility code of each window, and the
control code of `window.cpp` and `viewer-qt`'s `host/forms`.

Not read: `view/field_name`, `view/scripts/state`, `variable_text_imported`, the rest of the XFA
activation and of the save, and the tests of `viewer-accessibility`. `forms_data` belongs to reviews
2343 and 2496. `variable_text`, `appearance`, `annotation` and `rich_text/layout` belong to review
3211, whose findings are not repeated here.

## The order to fix in

| group | findings | after |
|---|---|---|
| F3, the GTK controls | A01, and its part of A17 | |
| F4, the Qt controls | A02 | |
| F1, what the core publishes | A03, A04, A05, A10, A11, A12, A14, A16, and its part of A17 | |
| F6, the platform tree | A07, the `tree.rs` half of A12, A17 | |
| F7, the Windows controls and the C limits | A13, A15 | |
| F2, the lines an element is read in | A08, A09 | F1 |
| F5, when a control is built again | A06 | F3 |

The first five own different files and can run side by side. The files of each are in its
`fix_group`.
