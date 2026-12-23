# 9800 — A navigation node leads where its own links say

Status: accepted. Session 3231. Review 3223 finding T08. Clauses: ISO 32000-2 §12.4.4.2, Table 165.

## Context

The nodes of a page were the `/Next` chain from `/PresSteps`, and going back was one place down that list. The reason given was
that a `/Prev` chain could only repeat it or disagree with it. That holds where the primary node is the first of the list, and no
sentence requires that. A primary node with a `/Prev` had nothing before it, and a node without one went back all the same. The
clause moves by the current node's own entry: "The node specified by Prev (if present) shall become the new current navigation
node."

## Decision

- Every node the links lead to from the primary one is read once, within the bound the chain had, and keeps its two links.
- Forward follows `/Next` and backward `/Prev`. Where the entry is absent errata issue #304 applies as before: the page turns, or
  the node stays where there is no page to turn to.
- A link that closes a ring in its direction is read as absent. The clause describes a list, which has two ends, and following the
  ring would leave no request that turns the page. That is a choice, and it is what the chain did.

## Consequences

A file that states `/Next` alone goes back by pages, not by nodes: the standard's words, and a change for such a file.
