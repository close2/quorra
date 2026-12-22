# 9650 — An escaped period belongs to the name

Session 3195. Status: **accepted**, built in `crates/xfa-form/src/template/som/terms.rs`. Context: review 3173's S12; XFA 3.3 pages 97 and 105.

Page 97 has a name that holds a period written `\.` in an expression, and page 105's own example is one. The expressions
were split at every period in four places, so `$record.a\.b` asked for a node `a\` holding a `b`.

- **One splitter**, `terms`, honours `\.` and `\-` and answers each term as it is named. `bind`'s and `setProperty`'s
  references, the layout's and the prototypes' expressions and the calculation's paths all use it.
- **A stray backslash**, before any other character or at the end, is an escape the pages do not define. It is refused by
  name and never taken for a letter.
