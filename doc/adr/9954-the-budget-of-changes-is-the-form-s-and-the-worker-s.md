# 9954 — The budget of changes is the form's size and the worker's memory

Status: accepted. Sessions 3268, 3271 and 3269. Audit 3266 finding C03, audit 3270 finding C09. Amends ADR 9885.

## Context

ADR 9885 stops a run past 4096 changes and makes none of them. The number counted one change a field. The census's
largest form has 1 418 fields (ADR 1590), and a script that sets three properties of each asks for 4 254 different
changes. A layer switched in a loop counted each switch. And the run was not stopped where it met the bound: it went
on to its end, and could put a question to the person whose answer changed nothing.

## Decision

1. **32 768 changes.** That form's fields times the twenty or so members a script may set on one is about 28 000. The
   wire reads 65 536 items of one list, so a run inside the budget crosses.
2. **Eight mebibytes in them together**, a budget of its own with a sentence of its own. What a change costs is the
   text it holds, and the worker has 96 MiB of address space for the engine and three copies of that text. A run past
   it lost its worker, which names no cause.
3. **An annotation's property folds as a field's value does**: written again with nothing between that could have read
   it, the later write replaces the earlier. **A layer's switches fold to two at most, and the later stands last.** Table
   99's `/RBGroups` has a layer switched on switch the others of its collection off, so a switch is not that layer's
   alone. A switch on takes away every earlier switch of the layer, because it writes every state they wrote; a switch
   off takes away earlier switches off only. The new one goes after the switches of the other layers.
4. **The run ends with the slice in which it met a budget.** A native tells the loop that polls the script; a slice is
   some tens of microseconds. Nothing the script catches keeps it running, and in what is left of the slice no
   question is put and no change is recorded.

As before, a run past the budget changes nothing and the person is told so by name.

## Not chosen

An error thrown from each native that records a change. There are a score of them, and one that forgot would be
silent; the loop is one place.

Making the changes up to the bound and saying so: ADR 9885's reason stands, the form would be half written.

## Consequences

How long the host takes to make 32 768 changes is its own budget's to bound (ADR 9738), and it says how many were left.

The eight mebibytes were measured in the confined worker. It answers with 20 MiB of changes, whether their characters take
one byte of UTF-8 or four, and it is lost at 24 MiB. So the budget is met first, with more than twice the room to spare.
