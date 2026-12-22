# 9651 — A body field takes its attribute before the page background is merged

Session 3195. Status: **accepted**, built in `crates/xfa-form/src/merge.rs`. Context: review 3194's O07; XFA 3.3 pages 202 and 271; amends ADR 9618's order.

ADR 9618 merges a page background after the foreground, so that its reference takes nothing from the body. The attribute
matches (step 3, page 202) ran after both. A background field whose `dataRef` names an attribute took it, and the body field
that page 202 matches to it stayed empty.

- The attribute matches run once, when the foreground is done and before the first page set is merged. Step 3 is part of
  merging the foreground: page 271 says that "it is only the layout process that assigns page background to the form".
- The value is then shared, as an element's is under ADR 9618. A form with no page set runs step 3 where it did.
