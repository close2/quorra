# 11617 — A folder of files is said to be one, and its files' pages may stand outside the tags

Status: accepted. Session 3548. Finding 3248-M16. Clauses: ISO 32000-2 §12.3.5, §7.11.6, §14.8.2.2; ISO 19005-2 section 6.8; ISO 19005-4 section 6.9.

A PDF with a `/Collection` is a folder: what a person opens is the files, and its page is a cover. The rows for
attached files already ask what becomes of each. Nobody said that what left was the document itself.

| mitigation | what is lost |
|---|---|
| the files stay, where the target holds them | nothing |
| each file that is a PDF or a picture set as pages (`preserve:append`), converted by this converter | the folder |
| a file that cannot be drawn taken out and named | that file |
| the folder's own words of a file that left (its place, its fields) written in the report and the history | nothing more |
| stop | the archive |

**Built.** The report (`collection`) and the file's history say how many files the folder held, how many stay, became pages or
left, and for each that left, where it stood and what the folder's fields said. Where no file is left the
`/Collection` entry goes with the last one: a folder of nothing would open as an empty list and hide the pages.

**A tagged cover.** The pages of an attached file carry no tags this program could join to the document's tree, so in a tagged
document they could not be appended, and a folder with a tagged cover lost every file. They are now appended as artifacts,
outside the tree, as the marks of a removed annotation are. That is the loss `tagging-of-preserved-marks`, and no
new one: who listens to the document hears nothing of those pages. The level A targets still refuse it.

**Profiles.** Those that take `tagging-of-preserved-marks` keep the files' pages where they threw the files out before, and
`state-every-loss` lists them. `no-data-loss` and `keep-everything` do not take it and stop, as before.

Tests: `a_folder_of_files`.
