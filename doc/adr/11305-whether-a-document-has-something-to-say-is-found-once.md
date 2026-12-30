# 11305 — Whether a document will have something to say is found once

Status: accepted, 2026-12-29. Beneath ADR [11214](11214-the-line-gets-its-row-only-when-the-page-moves-anyway.md), points 4 and 5. Code: `crates/viewer-core/src/facts.rs`, `foreseen`.

## The question

Before page one, two ask whether the line above the page needs its row: the thread that draws page one early, and the window that takes the document in. Each time the catalog, the encryption and the form's
dictionary were looked at again.

## Decision

**The document keeps the answer.** It is found at the first question, and every later one is given the same. That it is the *same* matters as much as the cost: between the two questions page one is read, and reading it
can find a part of the file broken. The second answer would then be another, the window would ask for a page one row shorter, and the early drawing would be thrown away — the fault ADR 11214 mended. Damage
found that late is said by the line, over the top of the page, as for any document nobody foresaw (ADR 11214, point 2).

## What it buys

One answer, and few instructions. The first frame of `xfa_filled_imm1344e.pdf` executes 3 071.4 thousand after this and 3 072.4 before; ISO 32000-2's 87 203.5 after 87 204.2. The second question cost one thousand,
because the document already held the objects the first had read. The 41 thousand by which that file's first frame grew with ADR 11214 are the *first* question's: reading a form's dictionary that nothing else before
page one reads, 56 of the question's 59 thousand under callgrind. They stay, since only that dictionary says whether there is a field to fill in, and a row that comes after page one is what ADR 11214 forbids.

## Not chosen

*Handing the answer from the thread to the window*: each of the windows and the C interface would carry a value the document can keep. *Keeping only the form's dictionary*: it leaves two answers.
