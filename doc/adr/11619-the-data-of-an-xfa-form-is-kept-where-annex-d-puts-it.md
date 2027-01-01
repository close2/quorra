# 11619 — The data of an XFA form is kept where Annex D puts it, and on a page where nobody lays the form out

Status: accepted. Session 3548. Finding 3248-M17. Clauses: ISO 19005-2 section 6.4.2 and Annex D; ISO 19005-4 section 6.4.2; ISO 32000-2 §7.7.2 (Table 29), §7.7.4, Annex K.

Both parts forbid `/XFA`. It holds the template a form is laid out from and the data people wrote into it. Part 2's
Annex D says the second may stay: the `datasets` element in a name tree under `XFAResources` in the catalog's `Names`. It
also says that a reader shall draw nothing from there. Part 4 has no such annex.

| mitigation | what is lost |
|---|---|
| the form's pages laid out from its template, as `doc/scope-ratifications.md` allows | nothing a reader would show. **Not built**: this program lays out a first page and no window shows one (`doc/todo/78`) |
| the whole resource attached (`keep-xfa`, 4f and 4e) | the form as a form |
| the data where Annex D puts it | the same, and nobody sees the data |
| the data on a page of its own, as its producer wrote it | the form's look, its rules and its labels |
| the form taken out with its data | all of it |
| stop | the archive |

**At part 2 the data is always filed as Annex D says** when a form goes, static or dynamic. It costs nothing and the standard
names the place, so no profile is asked.

**`dynamic = "preserve"`** takes out a form whose document says `/NeedsRendering true`, and sets its data on an appended page, as
its producer wrote it and with no word of this program's. The report and the file's history say what the page is, and that the
document's other pages are the ones written for readers that do not lay the form out. Where
the data cannot be read or no page can hold it, the document stops as before. It is never turned into pictures
instead: those would be pictures of the page that says to open the file elsewhere.

**Profiles.** `at-least-a-scan` and `state-every-loss` take it: each names what it loses and goes on. `as-shown` stops, since the form itself
was never shown; `no-data-loss` and `keep-everything` stop, since the template is information and goes; so do the two stricter ones.

Tests: `the_data_of_an_xfa_form`.
