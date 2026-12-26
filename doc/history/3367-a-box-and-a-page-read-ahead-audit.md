# 3367 — A box turned in one step, a page read ahead, and their join

2026-12-26, `pdf-viewer-audit3367`, `round-3367` at `7a6062bc5`. A read-only audit; no code changed.

- **Subject.** Round 3347's and round 3335's commits, ADRs 10246, 10247 and 10318 to 10320, and their join with round 3355's.
- **Result.** [Review 3367](../reviews/3367-a-box-and-a-page-read-ahead-audit.md), `3367-C01` to `C09`: 1 high, 5 medium, 3 low.
- **C01, high.** In the confined quorra window a key pressed while the worker is busy is given to the card the answer puts up. An Enter
  typed into a form sends the form or opens a link before the person was asked. Older than the commits.
- **C02.** A letter from before a click makes every letter for the field just clicked refused; the base typed them.
- **C03.** `r` typed for a field just clicked opens the restrictions card.
- **C04.** The window offers Escape to stop a slow page, and holds it while a field has the keyboard.
- **C05.** A next page that ends the worker is read ahead again after each restart.
- **C06 and C07.** Changes a close does not name, and a `q` that closes the window after a worker's death at a click.
- **C08.** Fitted to the window, a next page of another size is read again from its start.
- **C09.** A page just left is read ahead and thrown away where it no longer answers.
- **Held.** The join; one act for a box on every path; never two reads ahead; no page shown read under another state.
- **Question.** None. Q2866 is unused.
- **Not covered.** What the review lists as not read.
- Two fix groups; they share no file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
