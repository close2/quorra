# 4045 — A print job's last word names the pages that did not print

**Superseded in part by ADR 9684**: a Qt job ends at the first page that does not print, so its last word is no longer that the
job was sent without it.

Session 2401. Status: **accepted**. Context: review 2392 finding Q03; trap 5 (a refusal is said out
loud); ADR 1203 (the Qt print path).

During a Qt print job each page's reports went only to `MainWindow::say`, which sets the status
line and nothing else. Each page's sentences replaced the last page's, and the loop ended with
"the print job was sent". A page the rasteriser refused was a blank cell on the sheet, and neither
the window's last word nor the terminal named it.

**Decision.** The host owns the job's sentences. `Host::print_page` says each of a page's reports
through `Host::say`, which writes both the status line and `note:`. It keeps one sentence for each
page that did not print. `Host::print_finish` ends a job in which a page was drawn with "the print
job was sent", or "the print job was sent, but " followed by those sentences, and says that last.
A job that drew no page, because it was cancelled or the painter could not begin, says nothing of
its own there. `MainWindow::say` goes through the new bridge function `say_for_the_window`, so the
window's own print sentences ("printing cancelled", "this paper has no printable extent") reach the
terminal too. `print_reports` is gone from the bridge.

**Evidence.** `a_page_that_did_not_print_is_named_in_the_jobs_last_word` prints a page 200 inches
on a side (`/UserUnit` 10) at actual size. Before the fix the status line still read "printing,
over 1 page(s)…" after the job ended. Now it reads "the print job was sent, but page 1 will not
print: target of 1440000000000 pixels exceeds the limit of 268435456".
