# 11233 — The size's field on Windows is a box with a list beside it

Status: accepted, 2026-12-29. Extends point 5 of [11204](11204-the-ribbon-crosses-the-c-interface-and-stands-first-on-windows.md) from the page's field to the size's. Code:
`hosts/windows/Quorra.App/FieldWords.cs`, `Tools.cs`.

## The question

Words half typed in the page's field are a fact of the field, and outlast a menu and a change of form. The size's field takes typed words too. Is it held by the same rule, and can the control it is made of keep it?

## Decision

1. **One rule, one type.** `FieldWords` tells half typed words from what the window wrote, for both fields; `TypedField` is the box around it. `Quorra.Chrome.Tests` holds the order of events for both.
2. **The size is a text box with a button that opens the list**, and not an editable `ComboBox`. That control submits or drops its words by itself when it loses the keyboard, and its text and its
   chosen line change each other, so a rule about who wrote the words cannot be kept over it.
3. **What the person had stays**: the list opens with a press or with Alt and the down arrow, and marks the size that is shown.
4. **Escape gives up the words of its own field.** A press or a key on the page, and another document in front, give up both.

## What it costs

The two parts stand side by side and look a little less like one control than a `ComboBox` does. The list is filled as it opens.

## Not chosen

*Guarding the `ComboBox` with flags*: each would answer one order of its events, and the order is not promised.
