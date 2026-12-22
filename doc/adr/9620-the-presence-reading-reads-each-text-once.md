# 9620 — The presence reading reads each text once

Session 3190. Status: **accepted**, built in `crates/pdf-model/src/xfa/generated/scripted.rs`. Context: review 3173's
S11; ADRs 8854, 8894 and 8935.

Whether a form's scripts would change what page one shows is read from their text. The reading repeated: a script for
every instance of its container, and a script object's text for every function called in it.

- A container is asked once. A script object is stripped of its comments once and its declarations listed in one pass.
- The functions reached make a graph, each read once whichever scripts reach it. What sets a presence is then carried
  back along the calls. This replaces a recursion as deep as the longest chain of calls.
- Comment openings are looked for in one pass. Text holding many `//` and no `/*` was searched to its end for the
  second at each of the first.
- **A bound**: 2^27 bytes of text read, four packets. Bodies nested in each other can still repeat text. A script whose
  calls lead past the bound is one whose effect is not known: the producer's page is shown, and the reason says that it
  is the bound and not a presence that held the generated one back.
