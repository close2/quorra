# 11452 — The new file is opened and searched before it is called done

Status: accepted, 2026-12-30. Builds point 6 of ADR 10954 and amends its point 5. Clauses: ISO 32000-2 §12.5.6.23. Code: `crates/pdf-transform/src/redact/account.rs`,
`crates/viewer-host/src/message_line/taken_out.rs`.

## Decision

1. **The finished bytes are opened as a stranger would open them** and searched for the words that went: the text of every page with its notes and fields, the title and the other details, bookmarks, attached files,
   form values, scripts, names and what a screen reader is told. Letters are compared without case and accents. A word is looked for from four letters on, a shorter one where it begins with a capital, and a number from
   three digits on; anything less stands in every text.
2. **The line above the page says the result**: *3 places on 2 pages taken out, and their words are nowhere else in the new file*, with *Open the New File* and *What Was Taken Out*. The second is the list of notices with a
   line for each page: how many letters, parts of pictures, lines and notes went.
   This line stays until somebody puts it away, unlike others about something done, and the one that said *Nothing is removed yet* goes with it. That one comes back when the marks of the open document change.
3. **A word that still stands is in the line itself**, with its place, as *may be wrong*: *The new file still says "Miller" on page 2 and in 1 other place*. The new file is written all the same. A person marks what
   goes, and the same name on another page may be meant to stay; what they must not do is learn of it from somebody else.
4. **What was not looked into is said too**: an attached file nobody can read, a page that does not open, and always that words in pictures elsewhere were not read and that a gap is as wide as the word that was there.
5. **Where one place cannot be emptied for certain, nothing is written**, and there is no button for a file without it. The line names the first page and what is in the way in plain words, with *Show the Page*; *Why?* lists
   every such page. ADR 10954 wanted to offer the file without those pages' removal. A file called blacked out in which one marked name is whole is worse than none, and the way out is to take that one mark back, which
   is a step the person sees themselves do.

## What it costs

Every page of the new file is interpreted once more. That is in the worker, after the removal, while the window goes on.

## Not chosen

- **Saying *gone* from the removal's own count.** The count is of what it took from the source; the question is what the new file holds.
- **Reading the pictures for words.** The machine's text recognition would answer for some pictures and not for others, and *not found* would sound like *not there*.
