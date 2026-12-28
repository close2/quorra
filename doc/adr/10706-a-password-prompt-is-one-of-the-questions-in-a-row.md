# 10706 — A password prompt is one of the questions in a row

Status: accepted. Session 3443. Finding 3442-C06. Builds on ADRs 1345, 10445 and 10654.

Code: `crates/viewer-ui/src/bin/quorra-confined/asking.rs` (`put_the_prompt`).

## Context

After three questions in a row a window asks whether the document may go on. `quorra-confined` left its password card out of the count. A
worker that met each cancelled prompt with the next locked file held every key of the window.

## Decision

The first prompt for a file is counted, as the GTK window counts it. The fourth question in a row, prompt or not, waits behind *May it go
on?*; after a no the file is declined as a cancelled prompt declines it. A second try at the same password is not counted: it answers the
person, and it ends after three (`viewer_host::password`). Where another question is on the card, a prompt that would have to ask first is
declined, since the card holds one question.

## What it costs

- A person who opens four locked files from one document without touching the page between them is asked once whether it may go on.
