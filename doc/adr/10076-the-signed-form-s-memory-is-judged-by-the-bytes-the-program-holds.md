# 10076 — The signed form's memory is judged by the bytes the program holds

Status: accepted. Session 3294. Builds the owner's `doc/questions/A2689`. Code:
`doc/checks/launch-path.toml`, the row of `xfa_filled_imm1344e.pdf`.

## Decision

`peak_anon_mib` is `none` on that row: measured, printed and not judged. `peak_heap_mib` judges the row's
memory, by the band it had. The other five rows keep their bands to the digit.

## Why

The figure is a difference, what the process had allocated at page one less what it had when its device
was up. Eighteen children of one tree read 1.82 to 3.93 MiB, and followed the device's part alone, with
a correlation of -0.98. So a gate failed on this row with nothing changed. The bytes the program itself
holds read 12.75 to 12.83 MiB in eight children.

## What is given up

A rise under about 2 MiB in what the driver or the C library holds for this page. The row could not
tell such a rise from noise before.
