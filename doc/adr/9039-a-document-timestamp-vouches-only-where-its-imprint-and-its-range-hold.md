# 9039 — A document timestamp vouches only where its imprint and its range hold

Session 3105. Status: **accepted, built** (`pdf-signature`'s `timestamp::Link::vouches_for`,
`Link::established_for`, `names_every_byte_before`, `establish`; `viewer-core`'s
`notes::established_over`). Context: review 2387 finding Y33; ADRs 1071, 3291; ISO 32000-2
§12.8.5.3; ETSI EN 319 102-1 clause 5.5.4.

## The question

`established_over` took the time of any link whose time was `Established` and whose `covers` named
the signature. `covers` compared range ends only, and nothing read `link.integrity`: a token whose
imprint is not the digest of its range, or whose range left the earlier signature's value in its
hole, set that signature's best signature time. `establish` threaded a later token's instant to an
earlier token the same way.

## The decision

- **`covers` means every byte up to the earlier signature's end.** The timestamp's pairs, from
  offset zero, must leave no gap before that end, so the earlier value is among the stamped bytes.
- **A link vouches for a signature where it covers it and its integrity is `Unchanged`.** A token
  states an instant about the bytes whose digest it holds; EN 319 102-1 clause 5.5.4 step 3) a)
  removes a time-stamp whose message imprint fails its check from the tokens a best signature time
  is taken from. `established_for` is that instant, and `established_over` takes the first.
- **`establish` asks each earlier token at the instant of the nearest later link that vouches for
  it**, and at the caller's instant where none does, which is what `AskedAt::ALaterTimestamp`'s
  documentation already said.

## Left

`verdict::applicability::document_timestamps` still lists every covering link's time for TS 119
172-4's report, its imprint unread; its test fixture holds one minted token in both places, so
narrowing it changes what that test is about. It is the next item for whoever touches that report.
