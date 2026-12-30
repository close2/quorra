# 11379 — A search of the comments leaves the others pale

Status: accepted, 2026-12-30. Builds point 3 of ADR 10832. Clauses: ISO 32000-2 §12.5.6.2. Code: `crates/viewer-host/src/comment_list/search.rs`, `crates/pdf-model/src/content/annotations.rs`,
`crates/viewer-core/src/command.rs`.

## Decision

1. **One line, no form.** What is typed is looked for in the words of a comment, in its answers, in the marked words and in the names; each word must be there, wherever it is. `by:`, `kind:`, `is:open` and
   `is:done` narrow it. As one types, up to six ways to go on are offered under the line, with the names and kinds this document has, so nobody has to know the four words.
2. **What is left out leaves the list, not the page.** The line says how many of how many are left. A comment newly read or changed is asked the same question.
3. **A switch, *Pale on the page*, draws what the search leaves out pale**, with the answers that belong to it. It is off until a person sets it, because a page that looks other than it did without being asked
   is taken for a page that changed.
4. **Pale is how the window looks and nothing else.** `Command::DrawPale` names the annotations; they are drawn with less of their ink. Nothing is written, undone, saved or printed of it, and the
   page is drawn as before when the search is emptied or the list is left.
5. **Only the pages near the one in view are told**, three on either side: the command goes out again as the page turns.

## Not chosen

- **Hiding on the page.** A mark that is gone is taken for deleted.
- **A row of menus for who, what and when.** Each is a question before the first answer is seen.
