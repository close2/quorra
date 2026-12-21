# 3168 — What the PDF/A converter rewrites, appends and imports, audited

2026-12-21, `pdf-viewer-audit3168`, `round-3168` off `9a33122af` (round 3161). A read-only audit; no code changed.

- **Subject.** `pdf-archive-convert`'s rewriting of objects and content, its appended and imported pages, and its
  attachments. Decisions and statements were round 3166's; fonts are another round's.
- **Result.** [Review 3168](../reviews/3168-converter-rewrites-and-appended-pages-audit.md), `3168-R01` to `R22`:
  5 high, 9 medium, 8 low.
- **The main one.** Every preparation reads the source, and a later step inserts its finished value over an
  earlier step's. Appended pages leave the page tree when its root's `/Kids` is restated (R01), and relocated marks
  leave a page that is photographed (R02). Both outputs conform and both reports say the content was kept.
- **Hostile input.** An exponential walk of the parent tree (R03), the XFA decoded once per name with no total
  (R04), and a list of every group per configuration (R05).
- **Silent changes.** An imported PDF's hidden layers are drawn (R07), a JPEG 2000 image with opacity of another
  depth is written wrongly (R08), and an `/Info` key that is not UTF-8 is dropped (R09).
- **Not filed.** Hidden marks drawn by `preserve` and the dropped `/BM` were found here too and are 3166-A01 and
  A02. A removed annotation reached through `/IRT` is ADR 2219's decided boundary. The review lists the rest.
- **A check that ran.** The shipped sans-serif face's `/cmap` was read with a small script to settle R10: it maps
  neither a tab nor a form feed.
- **Not covered.** Fourteen modules or parts of modules, named in the review.
- Six fix groups; F1 before F2, which share `preserve.rs`. No question to the owner.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
