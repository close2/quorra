# Q2654 — Should the transfer-function rows at 4f and 4e wait for the rendered comparison their `evidence` key asks for?

Source: round 3154; ADRs 1964, 9431; `doc/profiles/keep-everything.toml`, `no-data-loss.toml`,
`state-every-loss.toml`; `doc/pdf-a-mitigations.md` section 4.3; `doc/pdf-a-conversion-limits.md` section 4.8.
Status: **open** — answered when `A2654-should-the-transfer-function-rows-wait-for-the-rendered-comparison-their-evidence-key-asks.md`
exists beside this file.

## Recommendation

**Keep the key and build the comparison** (option 1 below). Removing a transfer function can change a page
outright (the witness `issue6931_reduced.pdf` becomes a negative), so showing what changed before it goes is
the protection the limits document asks for, and the converter already draws pages for other remedies.

## What the round found

Three shipped profiles answer `graphics/no-transfer-function-in-a-graphics-state` and
`graphics/second-transfer-function-is-default` at 4f and 4e with `preserve`, `keep = "attach"` and
`evidence = "always"`. ADR 9431 builds `keep = "attach"`: the function goes and its objects are kept as a file.
The `evidence` key asks for the limits document's section 4.8 comparison: draw the page with the function and
without it, and show whether anything changed, before the function goes. Nothing draws that comparison. So a row
naming the key is still reported as not carried out, and the shipped profiles still refuse those documents. An
operator profile without the key converts.

## The ask

What should the shipped profiles do about `evidence` at the two transfer-function rows at 4f and 4e?

1. **Keep `evidence = "always"` and build the comparison** (recommended): each page reaching a non-identity
   function is drawn both ways, and the report and history say whether anything changed. Until it is built,
   the three profiles keep refusing those documents.
2. **Drop the key from the three profiles**: the function goes with its objects kept as a file and named in the
   report and the history, with no rendered evidence. The profiles convert those documents now.
3. **Answer the rows `stop` at 4f and 4e as at the other four targets**: the profiles refuse a document whose page
   depends on a transfer function. Nothing more is built.
