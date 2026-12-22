# 9673 — A job that fails part way is taken back, and page ranges are held to the pages

Session 3204. Status: **accepted**, built in `crates/print-windows/src/abi/` and `job/steps.rs`. Context: review 3200's
P06 and P08; principles 1 and 3; ISO 32000-2 §12.2 Table 147.

- An XPS job is on the queue once its target is made. Where a page or the writer's `Close` then fails,
  `IPrintDocumentPackageTarget::Cancel` is called, and where that fails too the error says the job may still be in the
  queue. A failed `EndDoc` is followed by `AbortDoc`, as a failed sheet already was. A source test holds the calls; what
  a spooler does with a cancelled target is not observed here.
- The pages a job prints are taken from its ranges sorted by first page, each adding only the pages past the last one
  added, so the list never holds more than the document's pages. `/PrintPageRange` has no most: 100 000 pairs over 10 000
  pages asked for a thousand million entries.
