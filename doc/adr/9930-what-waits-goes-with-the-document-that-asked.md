# 9930 — In quorra's own window, what waits goes with the document that asked

Status: accepted. Session 3259. Review 3257 findings C03, C04 and C05. Clauses: ISO 32000-2 §12.6.4.4, §12.7.5.4.

## Context

A question, a dropped file, a change of tab, a reload and a print can meet in any order. ADRs 4363, 9789 and 9837 say
what each does to the others, and the GTK, Qt and Windows windows share the code that does it. `quorra`'s own window
has its own copy, and three orders came out differently in it: a list asked for was forgotten when the keyboard was
put away; a file that arrived during a print opened over the page being printed; and an answer kept for the end of a
print outlived the file it was about.

## Decision

1. A list that was asked for is dropped when its document is let go or its file is replaced, and at no other moment.
2. **A file that arrives waits while a print stands**, as a job or as the preview alone. When the print ends, the
   answers given meanwhile are carried out first and the files open after them.
3. **A password typed during a print waits with the file it is for**, in every window, and is tried where the next file
   would open. It goes with that file if the file will not arrive.
4. An answer kept for the end of a print is withdrawn with the file it is about, by the rule that withdraws a
   question.

## Consequences

`what_waits.rs` holds the orders for `quorra`'s window, and `print_holds_the_tabs.rs` the password's for the shared one.
