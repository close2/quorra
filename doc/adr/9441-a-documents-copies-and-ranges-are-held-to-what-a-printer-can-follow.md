# 9441 — A document's copies and page ranges are held to what a printer can follow

> **Amended by ADR 10615**: a backwards pair is left out where the entry is read, for every host.

Status: accepted. Session 3155. Answers review 2372's R06. Clauses: ISO 32000-2 §12.2, Table 147's
`/NumCopies` and `/PrintPageRange`.

## Context

Table 147 states `/NumCopies` as an integer, "[t]he number of copies that shall be printed when the
print dialog is opened for this PDF file", with no limit. `/PrintPageRange` is pairs of pages, and
"[t]he first page of the PDF file shall be denoted by 1". `pdf_model` reads both as the file states
them. The GTK host passed zero or a negative count to GTK, both hosts passed any count up to
`i32::MAX`, and GTK received ranges naming pages the document does not have. The Qt host clamped
ranges itself, so the two hosts opened the same document on different dialogues.

## Decision

`viewer_host::PrintDefaults`, the one place both hosts read Table 147 from, validates both entries:

- a count below one is no count, so the dialogue opens on its own default;
- a count of one or more is carried as the document states it. Table 147 names no limit, and a bound
  here would be a silent repair in the one place both hosts and the winit panel read: the panel,
  which has no copies field, prints a count RFC 8011's `copies` can carry and *says* one it cannot
  on its card ("the document's /NumCopies 70000 is more than a job can carry", ADR 8998's panel,
  `PanelJob::of`), and a clamp before it would turn that said refusal into 999 copies sent
  unsaid. A toolkit dialogue shows the count in its copies field before anything is sent, so
  the person at the dialogue is the one who answers a large count. What a target cannot carry is
  said where that target is, not quietly changed upstream of it;
- a pair whose last page comes before its first is left out;
- `PrintDefaults::within(pages)` drops pairs that begin past the last page and ends the rest at it.

The GTK host applies `within` before it builds its settings. The Qt host's own clamp gives the
same ranges.

## Cost

A document stating two billion copies opens the GTK dialogue on two billion; the person sees it
and changes it, or prints it. A count past `i32::MAX` is not a value `GtkPrintSettings` holds, so
that dialogue opens on GTK's own default, as it did before this decision — the dialogue's field
shows what will be printed, but not that the document asked for more. A count below one names no
copy to print and opens on the dialogue's default, as an absent entry does.

## Rejected

Holding the count to 999 in `PrintDefaults::of`. It was this decision's first form. It changed the
document's value with nothing said, and it made the winit panel's said refusal unreachable: that
panel would have sent a 999-copy job for a document asking for 70 000.
