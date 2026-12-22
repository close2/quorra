# 9589 — A nested group's device space is licensed by the blending space it is painted into

Status: accepted. Session 3182. Review 3171 finding G12. Clauses: ISO 19005-4 sections 6.2.4.3 and 6.2.9; ISO
32000-2 §11.3.4.

Section 6.2.9 holds a group's `CS` to the colour rules of section 6.2.4.3, whose second licence for DeviceRGB and
DeviceCMYK is the device-independent blending space then in force. The row read only the default space and the
output intent. The space in force where a group's `CS` is used is the one the group is composited into, so
**the group's record carries its enclosing blending space** and the row asks it. A group's own `CS` never licenses
itself.

**Witnesses**: `veraPDF test suite 6-2-4-3-t04-pass-d.pdf`, `6-2-4-3-t04-pass-f.pdf` and
`6-2-4-4-t01-pass-g.pdf`, part 4 files of that suite's passing half, failed on this row alone and conform.

Test: `a_group_is_licensed_by_the_space_it_is_painted_into`.
