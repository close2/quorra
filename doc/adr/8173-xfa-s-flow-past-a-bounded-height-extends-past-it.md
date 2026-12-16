# 8173 — XFA's flow past a bounded height extends past it

Session 2996. Status: **accepted**. Context: the layout's flowed placement, which placed what a
fixed-height container flows past its extent and declined it by name as though page 280 required a
split. It reads XFA 3.3 pages 54, 280–281 and 290–292, and moves no ISO 32000-2 ledger row.

## What the pages state

Page 280 splits an object that "will not fit in the remaining height of the container" and places
its top fragment there; page 281 lets content split across pages only where "all ancestral subforms
must also specify top-to-bottom layout". Page 290's *Content Overflow* lists what may happen to an
object too tall for its region: the processor "may place the object into the current region even
though it does not fit, either clipping it or allowing it to extend past the limits of the region",
defer it, or split it into the next region. Page 54's *Clipping* says the same of a container — "the
excess content may either extend beyond the region of the container or be clipped" — and forbids
clipping a field's content in a non-interactive context. Page 291 forbids splitting a barcode, a
figure, an image or a widget at all.

## The construction

- **A container whose height is fixed has no next region of its own**, so what its flow does not
  fit is placed below its extent, unclipped. Where the container's own container splits across a
  page, pagination already cuts those members ("Splitting the container may split the contents",
  page 290), as it did before.
- **Extending, not clipping, everywhere**: it is the one of page 290's permitted outcomes page 54
  allows in every context, so a printed and a shown page agree. Shrinking to fit is not taken.
- Nothing is declined: every outcome page 290 permits for this case is a choice, and this is one.

## Costs

None in code: the decline and its function go. The overflow is visible on the page as the producer
drew it — `xfa_issue13584`'s circle, 8.2 mm in a 7.261 mm cell, stands 0.94 mm past its cell.
