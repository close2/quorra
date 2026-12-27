# 10556 — A search goes on only where one was begun

Status: accepted. Session 3402. Finding 3400-C08. Extends ADR 10442. Clause: ISO 32000-2 Annex O.

Code: `crates/viewer-host/src/finding.rs` (`Steps`), `crates/viewer-gtk/src/confined.rs` (`searched`).

## Context

A search reads a page a step, and the confined GTK window asks for the next step when one is answered with pages left. A worker that sent
such an answer unasked, or always with one page left, kept the window asking for ever.

## Decision

**What is left must fall at every step, and may rise only where a search begins**: a person's, or the one Annex O's `search` starts as a
document opens. The first step says at most as many pages as this program reads of any document. Any other answer is dropped without a
word, because the last answer of a search the person has just ended is one.

## What it costs

A worker that was taken over can still spend one search's steps on nothing. It could as well be slow.
