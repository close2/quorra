# 9680 — A job on the press's route states its paper, its tray, and that nothing is scaled

Status: accepted. Review 3200 findings P14 and P11. Clauses: ISO 32000-2 §12.2 (Table 147's `/PickTrayByPDFSize`);
PWG 5100.7-2023 §6.3.1, §6.9.39, §6.9.50, §6.9.51; PWG 5100.13-2023 §6.2.5. Extends ADR 8958.

## Context

The offer says each page prints at its own size. The Print-Job stated copies and sides and nothing else. A3 pages went to
the printer's default paper, and `print-scaling` `auto`, which PWG 5100.13 calls "typically the default", shrank them to
it. The paper and the tray chosen in the dialogue were dropped without a word, against ADR 8958's rule that what the route
cannot carry goes through the dialogue and is said.

## Decision

1. Every job of this route states `print-scaling` `none`.
2. A job states one paper, as `media-col` with a `media-size`, and the tray as its `media-source`. The printer's
   `media-size-supported`, `media-col-supported`, `media-source-supported` and `print-scaling-supported` are read when the
   queue is asked what it takes. A list the printer does not give refuses nothing: what it then ignores is read from its
   answer to the job (ADR 9682).
3. Where there is a dialogue, the job goes through it, with the reason, when the printer does not list the paper or the
   tray, does not list `none`, a page is larger than the paper chosen, or the tray box is checked and the pages have
   several sizes. `none` centres and clips a page larger than its paper, so sending such a page would cut it.
4. Where there is none (`quorra`, `quorra-confined`), the job asks for its pages' own paper once they are all spooled. If
   they have several sizes, or one the printer does not list, it asks for none. What that may cost is known once the
   printer has answered, so the panel puts it to the person as a question before a page is drawn: printing sends the job,
   not printing sends nothing and leaves the list of queues. It is asked whatever the reader's level for the job's losses
   is, because nothing the document asserts is involved.
5. Papers a millimetre apart are one paper, which is ADR 2919's choice for the same question.
6. A tray's name comes from the queue's PPD and `media-source` spells it differently, `Tray1` and `tray-1`, so the two are
   compared by their letters and digits. A name with any other spelling is not guessed at: the job goes through the
   dialogue.
7. Qt's dialogue keeps the even or odd pages, the pages a sheet and the tray as options for the print system, and no
   public accessor answers them. The window reads them from the print engine under the key Qt's dialogue writes them
   with, 0xfe00, which is Qt's own and not documented. An engine that keeps none answers nothing.

8. A page that lies across its paper is turned a quarter counterclockwise in the spool, as Table 31's `/Rotate`, page by
   page. Paper is stated upright, and `print-scaling` `none` has the printer "center and clip" a page that does not lie on
   it, so a landscape page left as it is may lose its sides. RFC 8011 §5.2.10 does give the client a word,
   `orientation-requested`, whose `landscape` is the same quarter turn. That word is one for a whole job, so it cannot state
   a job whose pages lie both ways, and the same section expects a printer to support it for some document formats only,
   naming as the exception a format whose data states the orientation of its own pages, which it says a printer driver writes
   there. A PDF is such a format and this program is that driver. The page stands upright when the printer reads it, so
   there is nothing left for the printer to decide.

## Alternatives

- **`orientation-requested` beside the turned page.** A printer that follows it would turn the page a second time.

- **One paper a page**, by RFC 8011's `overrides` or by several jobs. The first is an extension few queues implement; the
  second loses the collation and the job's one number.
- **Scaling to the paper on this side.** The offer promises the page's own size.

## Consequences

A job that would have come out shrunk goes through the dialogue unless the right paper is chosen or the tray box is
checked. Other choices of a dialogue, the output bin, the media type, the quality and the cover sheets, are still not
carried and not said.

If Qt changed the key, the three choices would again be unread. `crates/viewer-qt/tests/print_system_options.rs` fails
first: it chooses the odd pages through the function Qt's dialogue calls, on a stand-in queue, and reads them back through
the window's own header. It needs a Qt with its CUPS plugin and says so where there is none.
