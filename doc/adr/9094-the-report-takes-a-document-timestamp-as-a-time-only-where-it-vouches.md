# 9094 — The report takes a document timestamp as a time only where it vouches

Session 3112. Status: **accepted, built** (`pdf-signature`'s `verdict::applicability::document_timestamps`).
Context: ADR 9039's left item; review 2387 finding Y33; ETSI TS 119 172-4 REQ-4.5-01 d) ii) 2);
ETSI EN 319 102-1 clause 5.5.4; ISO 32000-2 §12.8.1 Table 255.

## The question

ADR 9039 made `timestamp::Link::vouches_for` the one test of whether a document timestamp is
evidence about an earlier signature: its range names every byte up to that signature's end, and
its imprint is the digest of those bytes. `best signature time` and `establish` ask it.
The applicability report's d) ii) 2) still listed every link whose `covers` named the signature,
so a token whose imprint is another document's was reported as the "time of the document
time-stamp" over this one, with its clause 9.2 imprint and its clause 9.5 keys asked beside it.

## The decision

- **`document_timestamps` filters on `Link::vouches_for`**, the same function, not a second copy
  of its two conditions. Table 255 has a document timestamp's `messageImprint` "a hash of the bytes
  of the document indicated by the ByteRange"; a token whose imprint is not is a time stamp over
  other bytes, and EN 319 102-1 clause 5.5.4 step 3) a) drops it from the tokens a best signature
  time is taken from. The report now lists the tokens `establish` threads an instant through.
- **The clause 9.5 tests keep their fixture.** `two_timestamps_holding` holds a token minted once
  outside the tree, whose imprint cannot be the digest of a range laid down here. Those tests ask
  about the token's keys, which its imprint does not enter, so their helper sets the link's
  integrity to what an honest imprint reads, and says so. The new test asks the same document
  both ways: as read, no document-timestamp time; with the imprint holding, one, established.
