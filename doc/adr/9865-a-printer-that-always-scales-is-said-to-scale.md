# 9865 — A printer that always scales is said to scale, and is asked for the pages' own paper

Status: accepted. Amends ADR 9680. Session 3244. Review 3243 finding C06.

## Context

A printer states in `print-scaling-supported` whether it can be told to leave a page's size alone. For one that cannot,
the question before a job with no dialogue said that no paper is asked for, that each page prints at its own size, and
that what does not fit is cut. After the yes the job asked for a paper all the same, by another function, and told the
printer not to scale. The sentence was wrong about the printer and about the job.

## Decision

`PressRoute::paper_of` decides the paper and the sentence, for the question and for the job. It asks a printer that
always scales for the pages' own paper, as it asks any other. What the two choices print, for an A5 page on a printer
set to A4 that has both:

| asked for | the page prints |
|---|---|
| the pages' own paper | on A5, at its size but for the margins the printer leaves |
| nothing | on A4, up to 1.41 times its size |

The person is still asked first, because the page may not have its exact size, and the sentence says that. Where the
pages are of several sizes, or the printer does not list theirs, no paper is asked for, and the sentence says that this
printer then makes a page larger or smaller. Such a job carries no `print-scaling`: a printer is not told what it has
said it cannot do, so its answer does not report an attribute ignored that nobody expected it to keep.

## Rejected

Asking such a printer for no paper. It makes the old sentence nearly true and prints the worse page.

A window with a dialogue is as before (ADR 9680): it sends the job for such a printer through the dialogue's own path.
