# Q3019 — May two reference pages take the edge of a group as the standard states it?

Source: round 3571, ADR 11797; ADR 11744 is the same rule for the other kinds of group.
Status: **open** — answered when `A3019-may-two-reference-pages-take-a-groups-edge-by-the-clause.md` exists beside this file.
The rest of the round goes on without it. This one change (commit a477907d1 of the round) stays out of main until the answer.

## The situation

A page may draw several things together as a group and cut the group off along an edge. Where the group itself ends at that same edge, in the middle of a pixel, the pixel is covered once.
The standard says so (ISO 32000-2 §8.5.4 with §10.7.4: what is left is what both cover). For one kind of group this program covered it twice: an edge that should cover 0.6 of a pixel
covered 0.36, so the edge came out paler than it should. The other kinds were mended earlier.

With the mend two pages of the reference set change, by at most 2 levels of 255, which nobody can see:

| first page of | pixels that change |
|---|---|
| `bug1755507.pdf` | 456, along the lower edge of a shadow |
| `issue18032.pdf` | 78 |

**What speaks against it:** compared with the same pages drawn eight times as large and made smaller, these few pixels are on average a little further off than before (0.96 of a level instead of
0.71, and 0.79 instead of 0.29). So the reason for the change is the rule and the paler edges in other documents, and not that these two pages become better.

## The question

**May the two reference lines be written again with the change?** Recommended: yes. Without it the same edge looks different depending on the kind of group it is in.
