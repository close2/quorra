# 8767 — A rewrite's sentence stays one match: a list of cases

Session 3071. Status: **accepted**. Todo 74 section 16; ADR 8613 (a match split by a table's rows);
the lint campaign held for Q2313.

## The question

Todo 74 section 16 listed `pdf-archive-convert`'s `Rewrite::describe` among the long functions to
split. It is a `const fn` of one exhaustive `match` with an arm per `Rewrite` variant, each arm a
sentence for a person, and nothing else.

## The decision

It stays whole, and section 16 names it beside the codec functions under `protocol/` as a list of
cases. A split needs the arms divided, and a `match` divides only by the value it matches on: the
variants are one public enumeration with no grouping in its type, so a second function is reached
either through a catch-all arm, which lets a new variant compile before anybody has written its
sentence, or through an arm that cannot be reached, which the held campaign's `unreachable` lint is
about to forbid. ADR 8613's split worked because Table 42 groups its operators and the routing
function's arms are exhaustive; here there is no table to route by. Grouping the variants into
nested enumerations would give the split a table, at the cost of changing a public type every
reverse dependency names, for no change to what the function says. The function's `expect` reason
already states this, and it is now the decision rather than a deferral.

## Reopening

When `Rewrite` itself is divided — by the part of ISO 19005 a rewrite answers, say — the sentences
follow the division.
