# 11489 — The next comment is a step in the list of comments

Status: accepted, 2026-12-31. Builds *Next Comment* of ADR 10832, with *Previous Comment* beside it, in the four windows that hold the list.
Code: `CommentList::step` and `take_step`, `menu::Does::StepComment`.

## Decision

1. ***Next Comment* and *Previous Comment* stand in the menu *Comment***, after *Reply* and *Done*, and the first among the tools of the task, as `doc/products/ribbon.md`
   has it. They have no key: every letter alone is taken, and the list has its arrows.
2. **They put the list of comments up and step in it.** The page goes to the comment and rings it once, and its row, with *Reply* and *Done*, is the one that is open. The list knows the
   order over pages and answers, what a search leaves out, and what an edit moved; a second walk beside it would have to agree with it for ever.
3. **It begins where the person is**: at the comment gone to last while they are still at it, and else at the page in view. It does not begin again at the other end, and says so
   there, as a person who goes through forty comments has to know when they were all of them.
4. **A step waits for what is not read.** The list is read page by page behind the page, the nearest first (ADR 11378), so a step ends once every page up to the one it ends on is read.
5. **The keyboard stays where it was** in the GTK, the Qt and the own-drawn window. In the Windows one the list takes it, as whenever it is put up: the C interface says that the panel
   is to be shown and not why.

## Not chosen

*Going without the list*: the page alone does not show what a comment says, and its box would have to be opened and closed at each step.
