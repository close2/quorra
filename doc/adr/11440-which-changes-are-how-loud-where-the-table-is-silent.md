# 11440 — Which changes are how loud, where the table is silent

Status: accepted, 2026-12-30. Clauses: ISO 32000-2 §12.8.2.2, Table 257. Completes the table of [11105](11105-a-change-is-as-loud-as-what-it-does-to-a-reader.md).
Code: `Report::changes`, `Shown::by_leave` in `crates/pdf-difference/src/report.rs`.

## Decision

| what | grade | why |
|---|---|---|
| a further signature, and nobody forbade one | quiet | it is what signing one after another is (ADR 11104, point 5) |
| a field filled in, and a signer allowed it | quiet | the table's *permitted* |
| a field filled in, and no signer said anything | told | nobody gave leave, and nobody forbade |
| anything a signer's own `/P` forbids: a signature after `/P` 1, a comment after `/P` 1 or 2 | loud | the change is against the author's word, whatever it looks like |
| a box that shows other words while the field's value stayed | loud | the reverse of *a value unlike its picture* |
| a page turned, cut or made another size | loud | another part of it is seen |
| pages in another order | loud | what is read is read otherwise |
| a signature taken out | loud | one who signed is not named any more |
| a comment that is there and has no place on any page | told | it is hidden from nobody who opens the list of comments |
| an action, by itself or on a click | loud | it does something, and the person sees nothing of it |
| a picture stored again with the same look | told | as a page written anew |

`/P` values outside 1 to 3 have no meaning in Table 257 and are taken as nothing said.

**Red** (ADR 11105, point 2) is not a fourth grade. A sum that does not fit is no baseline and comes as such, and a change the author forbids is a finding of the signature's own check, `ChangedAgainstTheRule`, which the
line above the page has already.
