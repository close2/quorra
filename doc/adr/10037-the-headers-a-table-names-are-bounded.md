# 10037 — The headers a table's cells name are bounded, and an ordinary table is read in one pass

Status: accepted. Session 3286. Review 3174 finding H12. Clauses: ISO 32000-2 §14.8.4.8.3, §14.8.5.7 (Table 384). Extends ADRs 8974 and 9761.

## Context

§14.8.4.8.3 gives a cell every header the search meets on its way to the edge of the table, and bounds neither. Two costs
followed.

- **The answer is a product.** In a column whose cells are all headers of the column, each cell has every one above it. The 8192
  elements a page's answer holds are enough for eight million names, each of which crosses to the host and into the platform's
  tree.
- **The search is a product where the answer is not.** Under one header at the top of a column, each data cell walked over all
  the others to reach it. The check of a PDF/UA-2 claim did that over the whole document.

## Decision

1. **A cell's nearest header is found once.** Until it meets a header, the search from a cell is the search from the neighbour it
   steps onto, where both begin at the same place across the direction. The cells are read in the order they were placed and
   each takes its neighbour's answer. What is walked after that is what is answered. This is what the standard orders, found by
   fewer steps. The test asks a column of 100 000 rows, which is five billion steps one by one.
2. **One answer names at most 131 072 headers** (`MAX_CELL_HEADERS`), sixteen for every element a page's answer can hold. Every
   header stepped over and every identifier of a `/Headers` entry counts. The cells after the bound name none. A list that is
   given is whole, because half a list would name the wrong headers as all of them.
3. **The page says so**: `StructureCut::cell_headers`, `QUORRA_STRUCTURE_CUT_CELL_HEADERS`, the ninth flag of the word ADR 9934
   made it. It also stands for a table with more cells than are kept, which was read short and not said.
4. **The PDF/UA-2 check asks which cells have a header**, not which headers, so the bound on names does not reach it. The
   bound on steps does, and ADR 10045 says what the check answers then.

## Consequences

The bits are read by a host and its confined worker of one build, and a build that does not know the ninth refuses it.
