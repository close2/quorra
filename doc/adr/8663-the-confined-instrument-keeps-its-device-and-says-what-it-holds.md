# 8663 — The confined instrument keeps its device across its waits, and says what that holds

Session 3058. Status: **accepted** (the statement; dropping the device, `doc/questions/A2558`, is built by ADR 8888 in session 3086). Finding 2473-W10. Context: ADR 2675 (the hold is the device's life); ADR 4256; ADR 4270.

Re-read: the confined child installs the hook, brings the device up before its clock and keeps it to the end, through two 200 ms
sleeps (the worker's preparation, taken in at its next frame), the second worker's spawn and confinement, and `rest_until_read`'s
2 ms polls. The in-process child has none of them. That is about half a second per confined child by the code's own constants; it was
not measured with `PDF_VIEWER_GPU_LOCK_LOG`, and the number is not stated as one.

Not changed: dropping the device across a wait needs a second bring-up and, for the next timed draw to carry only what it measures, an
untimed warm-up draw, so every figure after a wait would depend on that warm-up working. That is a change in what the instrument
measures, argued from the owner's rule that the device is held briefly, and is asked (Q2558). The module comment now says the hold, its
waits and why they are inside it, in place of "from bring-up to drop" alone.
