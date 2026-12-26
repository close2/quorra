# 10299 — A print's spool is sent whole

Session 3343. Status: **accepted**; nothing is built. Finding 3303-P20, its print half. Clauses: ISO 32000-2 §7.5.5, Table 31's
`/Rotate`. Context: ADRs 9678, 9680, 9681, 8269, 3911.
Code read: `crates/viewer-host/src/print_route.rs` (`Sending::spooled`), `spool.rs` (`Spool::finish`).

## The question

On the press's route the pages are drawn one after another into a spool, and the spool is sent after the last. The first sheet
of a long job waits for the drawing of all of it. Could each page be submitted as it is drawn?

## The decision

**No.** Three things stand in its way, and each is enough.

1. **A printer that takes PDF cannot begin before the end.** ISO 32000-2 §7.5.5 says:

   > PDF processors should read a PDF file from its end.

   The cross-reference table and the trailer are there. Bytes sent earlier reach the printer earlier and nothing prints
   sooner, unless the printer guesses at objects it has no table for.
2. **The job's first bytes depend on its last page.** A Print-Job's attributes go in front of its document. The paper among
   them is the pages' own, known once they are all spooled, and each page's `/Rotate` follows from that paper (ADR 9680).
3. **A page that does not draw stops the job and nothing is sent** (ADR 8269), and a stop before the submission leaves no
   paper (ADR 9681). Half a job on paper would end both promises.

A document for each page inside one job (RFC 8011's Create-Job and Send-Document) removes the first obstacle only. It is an
optional pair of operations, and stapling and two sides would be the printer's to join across documents.

The memory such a spool holds is bounded already (ADR 9678). What a person sees meanwhile is the count of pages drawn, with a stop
beside it.

## What would open it again

A route that takes pages as they come: a raster format such as PWG Raster, whose pages follow each other with no table at the
end. The second and third obstacles would still need an answer.
