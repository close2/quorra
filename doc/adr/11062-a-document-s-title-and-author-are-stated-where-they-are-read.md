# 11062 — A document's title and author are stated where they are read

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3462.
Clauses: ISO 32000-2 §14.3.2, §14.3.3, §7.5.6. Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** SumatraPDF: `metadata --title …` [su-cli]; cpdf sets a title and, only if told so, the other copy of it in the metadata as well [cpdf];
pdftk writes all details to a text file and reads them back [pdftk-man]. In Acrobat's batch steps the details are one of the commands [a-auto]. PDFsam's
paid program has gained an editor for them, says the card in the free one (*run*).

**How it goes wrong.** The details stand in a file twice (§14.3.2 and §14.3.3). A tool changes one, and two programs then show two titles.

**Better in a specialised tool.** pdftk, where one text file can be edited and read back.

**Ours.** The writer changes both and is in the library (`crates/pdf-transform/src/update.rs:179`, `information.rs`); the document as a folder has it, as a
file `meta/info.json` that one edits. No verb, except on `merge`, and no window can change a title.

## Decision

1. **Window**: in *File > Details…*, which shows them, each line is a field: click, type, Enter. Undo as for anything else, written with the next
   save. Where the two copies in a file differ, both are shown and one is chosen, once.
2. *Title from the first page*: the largest line of page 1 is offered pale in an empty title. Nothing is put in without Enter.
3. **Command line**: `quorra-transform details a.pdf` prints them, with `--report=json` as a program wants them; `--set 'Title=…' --clear Author`
   changes them; `--from details.json` takes the file the first form wrote.
4. With many files (ADR 11051), `--set 'Title=%f'` takes the file's name.
5. The language stands there too: it decides how a voice reads (3461's ADR 10972).
6. Taking out all that a file says of its maker is ADR 10956.

**Systems.** Windows and macOS show details in their file managers; ADR 11072 gives them.

**Beneath.** Exists. A signed document gets an update, and its signature covers what it covered.

**Scope.** What a person does to a document already open is no authoring, says `CLAUDE.md`.

**Size.** 1 round for the verb, 1 for the windows.

**Left to the owner.** Nothing.

**In charge.** ADR 10837 for the window, this one for the command.

## Not chosen

- *A dialogue with four pages*, as Acrobat has: title, author, subject, words and language are five lines.
