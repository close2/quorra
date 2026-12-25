# 3319 — Text maps and the envelope: the mends, read as changes

2026-12-25, `pdf-viewer-audit3319`, `round-3319` at `975a02a2b` with two local commits of the draft on top. A read-only audit; no code
changed.

- **Subject.** Round 3311's mends on round 3300's draft (ADRs 10098 to 10101, 10103, 10104, 10150 to 10152), and its hunk for `show.rs`.
- **Result.** [Review 3319](../reviews/3319-text-maps-and-envelope-mends-audit.md), `3319-C01` to `C06`: 0 high, 2 medium, 4 low.
- **C01.** The new rule on dingbats' names misses an embedded ZapfDingbats font with a Latin base encoding and the clone `D050000L`. Four
  profiles now refuse such a document at Level U, which converted before.
- **C02.** A `/ToUnicode` written again loses its `/UseCMap` also where the base was not read, and the report does not say it.
- **C03 to C06.** A published base's U+FFFD taken for the file's word, a name `uniFFFD` that ends the search, a replacement text under a
  tag the clause does not name, and the rule for code 32 applied to one kind of font.
- **Review 3309.** All seven are mended in the shape they were filed; C01 and C03 there leave a second road open (C03 and C02 here).
- **Question.** None; Q2818 is unused.
- **Not covered.** What the review lists as not read; the join of round 3317.
- Four fix groups; three share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
