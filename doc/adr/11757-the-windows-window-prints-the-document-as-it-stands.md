# 11757 — The Windows window prints the document as it stands, in a job of its own

Status: accepted. Uses the printing of `print-windows` (ADRs 1120, 1180) from the WinUI window. Clauses: ISO 32000-2 §7.6.4.2, §8.11.4.5, §12.2.

## Context

`quorra-print` sends a *file* to a Windows printer, from a worker that holds no right. The window holds a *document*: a file, and what a person did to it
since. Its `PRINT` record said that a print was let through, and nothing took it.

## Decision

### The job is given the document, not the file

`viewer_host::printing::as_it_stands` writes what a person did as a save would write it, in memory. Nothing is marked as saved and no file is touched.
Where it cannot be written, nothing is printed and the reason is said. Printing the page without the change would be a page nobody has seen.

The alternative was to draw the pages in the window and hand over pictures, as the GTK and Qt windows do through their toolkits. Text would reach
the printer as pixels, and the window would be busy for as long as the print lasts.

### What was asked in the window is not asked again

§7.6.4.2's bits 3 and 12 and the marks that the paper would leave out are asked at the one place of the policy, before the record is owed. The job has a
viewer of its own with the same levels; for these it is told the answer. Bit 12 held makes each page a picture at the lowest resolution.

### The dialogue is the window's

Printer, pages, copies, sides. It opens with what Table 147 asks for, and counts the pages that the words name. Windows' `PrintManager` has a
preview, and wants every page of it drawn as a XAML element by the program: it gives nothing for nothing. `PrintDlgEx` has no look of the window's own and cannot be read in its theme. So there is no preview; the document in front is one.

A machine without a printer is told so in the same dialogue, with the button off. A printer that refuses is a card with the job's own words.

### The job runs on a thread of its own

Opening it starts a worker and has a file read. The window stays usable, and a close while it runs asks first.

## Consequences

What a view holds and no file does, except layers (ADR 11758), is not carried: an annotation that an action has hidden is printed as the file has it.

The window's job on GitHub presses all of this in four looks. Its step took 39 minutes before, and is priced at ten more with a margin of a quarter: its
ceiling is 64 minutes, and the job's 90.
