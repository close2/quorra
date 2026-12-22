# 9648 — An unstated SOM index is taken from its own level

Session 3195. Status: **accepted**, built in `crates/pdf-model/src/xfa/calculate.rs`. Context: review 3173's S04 and S13; XFA 3.3 pages 97, 115–120.

Pages 115–120 infer the index a step does not state from the script's own container: each step takes the index of the node
at its level in that container's full name. The calculation took the index of the innermost container for every step.
From `Times[3].Cell[2]`, `Distance.Distances.Cell` read `Distances[2].Cell[2]`; Example 3.41 states `Distances[3].Cell[2]`.

- **The rule.** `Names::scope` answers, with the level that matched, the containers of the asking one's name from that level
  down; the step at each lends its own index. Below the container there is none to lend, and page 119 takes `[0]`.
- **A relative index** moves the index a step would have had (page 120). In a qualified expression no index is inferred,
  so one there is refused (`FormError::RelativeIndex`), where it moved a zero.
- **`.*`** (page 97) names every child, its name an operator and no name. It was read as a child called `*`, found none and
  computed on nothing. It is refused by name (`PathError::EveryChild`), as `..` and `.#` are.
- **Two wires carry `FormError`** and hold one tag more for each new variant, so their magics move: `PDFVCF31` and
  `PDFSCW05`.
