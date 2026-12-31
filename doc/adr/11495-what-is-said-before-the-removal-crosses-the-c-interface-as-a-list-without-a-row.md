# 11495 — What is said before the removal crosses the C interface as a list without a row

Status: accepted, 2026-12-31. Brings ADR 11451's dialogue to a window over the C interface, on ADR 11389's lists. Clauses: ISO 32000-2 §12.5.6.23. Code: `crates/viewer-ffi/src/window/lists.rs`,
`crates/viewer-ffi/src/window/annotating.rs`, `hosts/windows/Quorra.App/Lists.cs`, `tools/check-winui-window.ps1`.

## Decision

1. **One act more, `QUORRA_ACT_TAKE_OUT`, and no new call.** The window hands it back for *Take Out What Is Marked…*, wherever it was pressed. The caller asks `quorra_window_list` for it as for every other list, and gets a
   title, the words about it, the name of the button and no row. Answered, it goes on as every copy does: `QUORRA_ACT_SAVE_COPY`, the name proposed, the place, and the line above the page.
2. **The other black-out commands stay inside the library.** The tool, *Black Out Every Place…*, the colour and *Discard the Marks* need nothing a caller would draw, so a caller sees their result and hears of no act.
3. **In a dialogue that has no row the keyboard begins on the words.** They are a place Tab reaches, named by what they say, so Narrator reads them before the button and the arrows scroll them. Enter still goes on and Escape
   still gives up.
4. **The command is lit where a place is marked**, by the same rule as in the other windows. No window says any more that it cannot.
5. **The switch of the signatures' strip says both of its answers**: *The signature layer is on.* takes the place of *The signature layer is off.* A status line that kept the first sentence while the strip stood there said
   something untrue.
6. **CI's window run looks for the word in the new file.** It marks from the bar, by dragging and everywhere, closes with a mark, takes out, opens the new file with the keyboard, copies its words, searches it and reads its bytes.

## Not chosen

- **A call of its own for the removal.** It would carry the same three texts and the same answer as a list, and every caller would write a second dialogue for it.
- **The keyboard on the button.** Enter would do the same, but a screen reader would then say the button's name first, and the words are what this dialogue is for.
