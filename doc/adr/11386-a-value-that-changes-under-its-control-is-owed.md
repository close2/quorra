# 11386 — A value that changes under its control is owed

Status: accepted, 2026-12-30. Amends [9750](9750-a-control-is-made-again-when-what-it-was-made-from-changes.md) and [10263](10263-a-caller-is-told-which-change-waits.md) for the window behind the C interface. Code: `viewer_ffi::window::shown`,
`hosts/windows/Quorra.App/MainWindow.xaml.cs`.

## What was wrong

In the Windows window an undo pressed as a button changed the document and not what a person saw: the field went on showing the value from before it until the next thing done to a control. The page draws no field a
control stands over, so its picture was the same one and no repaint named another place; `QUORRA_OWED_CONTROLS` came only where a control was to be made again or a waiting change had been carried out. So nothing told
the caller. The app read the values again after what a person did *to a control or in the panel*, and after nothing else: not after a command of a menu, a tool or a key, not after a script's timer.

## Decision

The window remembers what each control was last told to show, beside what it was made from: the value, what is displayed of it, the options chosen, whether it is on. Where one of them is another at the end of a drain,
`QUORRA_OWED_CONTROLS` is owed and names no control to make again, which is what it already means: read the fields again and show their values. A redo, *Back to Here*, a change taken out, a kept list put back, a
calculation and a script are all covered, because the comparison asks what the fields hold and not what was done.

The app keeps the reading after a person's own change for the one case nothing is owed of: a value refused, where the field is as it was and the control is not. It leaves it out where the record has been acted on.

## The other windows

Qt and GTK write every control again after every update and never had the fault. The comparison is made where the record is, in the C interface, because only there has a caller to be told.

## What it costs

One comparison of the page's values at the end of each drain, over the list of fields that is asked for there already.
