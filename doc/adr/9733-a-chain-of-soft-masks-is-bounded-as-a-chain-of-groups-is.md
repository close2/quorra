# 9733 — A chain of soft masks is bounded as a chain of groups is

Session 3221. Status: **accepted**, built in `crates/pdf-render/src/{mask_nesting,group_cost,strips}.rs` and
`crates/viewer-confined/src/protocol/display_list.rs`. Context: review 3208's B16; ADRs 0137, 0783, 9024; ISO 32000-2 §11.6.5.1.

A soft mask's group is a list of commands, and each may be drawn through a mask of its own. A backend evaluates a mask where a
command first names it, so a chain of masks is stack depth, and a mask that reaches itself never ends. `MAX_GROUP_DEPTH`
counted groups alone, and the display list's reader checked a mask named inside a mask against the whole table. The
interpreter's own `MAX_SOFT_MASK_DEPTH` holds on the confined side, so a worker that had been taken over could end the window.

## Decision

- **A mask names only the masks before it.** `DisplayList::add_soft_mask` answers an identifier once the mask's group is
  written, so every honest list has this order. The reader holds each mask's commands to it, as it holds a clip's parent.
- **A chain is as deep as `MAX_GROUP_DEPTH`, sixteen.** The interpreter nests four masks and a stencil adds one to each, so no
  page the interpreter writes comes near it. The depth is one pass over the table: one more than the deepest mask named.
- **`check_group_blit` asks it.** Every backend calls that before it draws, and before the strip planner, which is a second
  recursion over the same chain. A counter carried through `render-cpu`'s recursion would have left the planner, and each other
  backend, to a counter of its own.
- **The writer asks it too**, so a list past the bound crosses as pixels and is not refused by the window as a damaged message.
- **The strip planner walks a mask once.** It walked a mask's group again for every command naming it, which for masks that
  share masks grows as the power of their depth. A row is only ever set, so one walk marks what all of them did.

## Consequences

Each draw walks the commands of the masks once more, beside the two walks `group_blit_demand` and `mask_consumer_reach` already
take of them.
