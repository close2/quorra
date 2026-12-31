# 11562 — Only the numbers of painted paths are shortened

Status: accepted and built. Session 3536. Says for ADR 11561 which numbers are touched, and why each other one stays.
Clauses: ISO 32000-2 §7.8.2, §8.3.4, §8.4.3.2, §8.4.3.6, §8.5.2.1, §8.5.4, §8.6.8, §8.7.3, §9.4.2, §9.6.4.

## Decision

**Shortened**: the operands of `m`, `l`, `c`, `v`, `y` and `re` of a path that is painted and does not clip, in the content of a page and in the forms its pages place.

**What stays letter for letter**, each for its reason:

| what | why |
|---|---|
| `cm`, `/Matrix` | one digit moves everything after it, the more the further it stands from the origin |
| line widths, `w` | a width is no point, so the bound says nothing of it; 0 is a rule of its own (§8.4.3.2); there are few |
| dashes, `d` | the error adds up from dash to dash along the line |
| colours | no place, and a colour is seen by its value |
| text: `Td`, `Tm`, `TJ` | the steps add up along the line, and what is copied depends on them |
| clips: a path with `W` or `W*` | a picture beneath it would gain or lose a row of dots; there are few |
| boxes of pages and forms | they clip |
| shadings and inline images | what they hold is no path |
| patterns and Type 3 glyphs | a cell is repeated and its steps add up; a glyph is used at sizes nobody has listed |
| appearances of notes and fields, soft masks' groups | what places them is a rectangle elsewhere in the file, which a later edit may change |

- **A form that one of these also names stays**, since the largest of its sizes is not known.
- **A path that begins in one part of `/Contents` and ends in the next stays**: it is whole in neither. Paths before and after it in the same parts are shortened.
- **After a matrix that is none** (not six numbers), or where a content cannot be read to its end, nothing is touched.
- **A new stream is written only where it is smaller**, both packed as well as the rewrite packs.
- **It is asked for each time** and is no part of *Lose nothing*. The producer's text of a number changes here by the leave of the person who asked, and nothing else of the page does. Asked for with a signed file, it is answered as the other rewrites are.

## Not chosen

- *Dropping points that lie on a line*: it saves more, but takes away what an editor of the drawing would grasp.
- *Making repeated shapes forms*: another matter, not lossy.
