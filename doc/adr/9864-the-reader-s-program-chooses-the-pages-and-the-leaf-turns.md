# 9864 — This program chooses the pages that print, and a reversed job turns its leaves

Status: accepted. Amends ADR 9683. Session 3244. Review 3243 findings C04 and C07.

## Context

Two faults had one cause, that the order of a job was settled without everything it depends on.

- Qt's dialogue leaves odd pages, even pages and its "Pages" field to the print system, as options of the job. The print
  system counts the pages of the spool. This program had already reversed that spool, so a job of four pages, last page
  first, odd pages only, asked for places 1 and 3 of 4, 3, 2, 1: the even pages.
- A reversed job turned its pages whatever the sides were. Four pages on both sides came out as leaves of 4, 3 and 2, 1,
  which read 2, 1, 4, 3.

The press's route did not read the "Pages" field at all, and printed the whole document for it.

What CUPS does with a reversed spool could not be tried: the machine this was written on has neither `cupsfilter` nor a
CUPS filter. The decision therefore depends on nothing CUPS does.

## Decision

`viewer_host::printing::spooled` is the one function from the pages chosen and their arrangement to the spool. It takes
the set (all, odd, even), the pages this program draws on a side, the pages the print system will put on a side, whether
both sides are printed, and the order.

- **Odd and even are the page's number in the document**, and are chosen first.
- **What turns is the sheet of paper**: every page that will be on it, front before back, in reading order.
- **A sheet the end of the document leaves short is filled with blank pages where another follows it.** Only a reversed
  job has such a sheet. Three pages on both sides are 3, blank, 1, 2.

The Qt window takes `page-set` and `page-ranges` out of the printer's options and chooses those pages itself, so the
print system has none to choose. Qt's CUPS engine keeps the list it is handed back, which `print_system_options` tries
against the installed Qt; one that did not would end the job with a sentence, since the pages could then be chosen twice. Qt's dialogue exchanges odd and even where a range starts on an even page, to make up for the print
system's counting; the window undoes that on the same condition.

On the press's route a blank side is a page object with no `/Contents` and the size of the page before it. ISO 32000-2
Table 31 calls that page empty. On the `QPrinter` route it is a new page nothing is painted on.

**A file has the pages the dialogue shows chosen.** Qt's engine for a PDF file keeps no options, and its dialogue puts
odd, even and "Pages" out of reach once a file is the destination, with the choice still standing if it was made before
that: the file had every page. The window reads the choice off the dialogue's own controls, by the names Qt gives them,
and the job's last word says which pages the file has.

GTK's press route asks the same function. GTK's own route is left alone: GTK is given the pages in the document's order
and does the choosing and the turning itself.

## Consequences

A job of odd pages goes by the press's route in the Qt window, where before it was sent the other way. `NOT_EVEN_ODD`
stays for GTK, whose press route still refuses the choice.

A printer left to decide its own sides (`QPrinter::DuplexAuto`) is taken as one-sided, since it does not say.
