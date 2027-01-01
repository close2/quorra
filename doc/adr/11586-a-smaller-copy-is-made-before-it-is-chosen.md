# 11586 — A smaller copy is made before it is chosen, and saved as it was made

Status: accepted and built. Session 3543. Carries out points 1 to 3 and 5 of ADR 11056, save the page to compare and *repeated shapes once*.
Clauses: ISO 32000-2 §7.5.6, §7.6.

## Decision

1. **The bytes are those a save would write**, as for every other copy (ADR 11330): what a person changed and has not saved is in the smaller copy, and the dialogue says so. The document stays as it is.
2. **One question after another**, each to a worker of its own: the shares, the way that is chosen, the other ways, and what drawing heavy pages gives. A size is shown when it is there. A choice changes what is asked next, and ends a question nobody wants any more.
   Two at once would each be slower, and the one looked at first would come last.
3. **A size is the length of a file that is there.** What is saved is that file; nothing is made again after the choice. Files are kept up to 1 GiB together; past it the largest go that are not chosen, and are made again if they are.
4. **Five minutes and the worker's own memory bound**, each with a sentence. On a busy machine ISO 32000-2 took 1 second for the shares and 10 to 24 for each way; a drawing of 1.7 million instructions took 5 without loss, 23 with, 51 drawn as a picture.
5. ***Stop* and closing** end the worker. After *Stop* nothing is asked until something is chosen.
6. ***At most … MB*** is asked once nobody has typed for 0.7 seconds. Where the way that loses nothing fits already, it is that file.
7. **The same password.** A document that needed one gives a copy that needs it, passed on a descriptor and not among the words.
8. A document that is not to be changed is asked about in the one place that asks (ADR 11373). A signed one says that the copy carries no signature.

## Consequences

*Good for the screen* and *As small as can be read* shorten the numbers of paths (`doc/questions/A2952`). *Repeated shapes once* of ADR 11056's point 2 is not built beneath, so no window promises it. Where no way reaches a size the dialogue says that the document can be
sent in parts; it opens no *Split…*, which no window has.

## Not chosen

- *An estimate first*: it is wrong for the very files one opens this for.
- *Making the file when it is saved*: one waits twice, and the second may come out otherwise than the size said.
