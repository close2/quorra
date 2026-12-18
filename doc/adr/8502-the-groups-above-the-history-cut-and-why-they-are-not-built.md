# 8502 — The groups ranked above the history cut, and why they are not built

Session 3037. Status: **accepted**. Context: ADR 8469 (never invent what a file does not state),
ADR 8485 (`not-this-target` where another level is reachable), ADRs 7325, 8023, 8486, 8487;
ISO 32000-2 §9.7.4.2, §9.7.5.2, §9.10.2; ISO 19005-2 section 6.2.11.3.1, ISO 19005-4 section
6.2.10.3.1.

## Context

The shipped profiles' `not-built-yet` refusals, counted as documents × levels over the veraPDF
corpus and the real producers' files, rank four groups above ADR 8501's: the Type 1 program's format
(17 real files), font programs not embedded (22, many sentences), CFF programs' format, `sfnt`
programs' format; in the veraPDF corpus, the embedded CMap's write mode and part 4's collection pair.
Each was read against the file's own bytes for whether a remedy is stated there.

## What each file states

- **Type 1, `BlueScale` past section 5.6** (eight files, the largest cause). The value is the
  producer's and any other is this converter's choice; ADR 7325 refused it and ADR 8023 read the
  singletons. Nothing here changes that reading.
- **CFF, a Private DICT past the program's end** (three files). The Flate data fails its Adler
  check and the program stops one to five bytes short of the dictionary its Top DICT points at.
  The bytes are not in the file; restating them is invention.
- **Write mode** is ADR 8487's: two statements, each the standard's authority once.
- **Part 4's collection pair** (`6-2-10-3-1` witnesses `a` and `b`): the embedded CMap states
  Adobe-Japan1, the CIDFont Adobe-Identity, and the CID-keyed program Adobe-Korea1 in its ROS. ADR 8486
  restates a CIDFont to its program's collection when the CMap agrees with one of the two; here
  neither agrees. §9.7.4.2 has the program's collection copied into the CIDFont; §9.10.2's third
  method reads the CMap's `CIDSystemInfo` to turn a CID into text. Restating either dictionary
  changes what that method reads, and writing the CMap as `Identity-H`, which §9.7.5.2 admits for
  any collection, keeps every CID drawn but drops that reading too. Nothing ranks the three
  statements, so the refusal stays, and its sentence (`THREE_COLLECTIONS`) now says so.

## Decision

None of these is built. Each rule binds every level the converter writes, so no other level is
reachable and `not-this-target` does not apply; the kinds stay as they are. The font-program groups
are counted under the producer's values, and the next build among them is the one a file states.

## Consequences

- Reopened for the collection pair by a statement in the file that ranks the three, or by a reading
  of §9.10.2 under which the CMap's `CIDSystemInfo` decides no text the page yields.
