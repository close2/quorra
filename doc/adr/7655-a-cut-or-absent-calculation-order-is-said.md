# 7655 — A cut or absent calculation order is said, and with no `/CO` no field calculates

Session 2931. Status: **accepted** and **built**. Answers review 2336's S05 and S06.
Context: ISO 32000-2 §12.6.3 (Table 199's `/C`), §12.7.3 (Table 224's `/CO`); ADRs 1579, 3469.
Code: `crates/pdf-model/src/view/scripts.rs` (`CalculationOrder`, `calculation_order`,
`MAX_CALCULATIONS`), `view/scripts/calculation.rs` (`recalculate_scripts`, `report_unordered`).
Tests: `crates/pdf-model/tests/calculation_order.rs` (the S05 and S06 sections).

## 1. A cut is said (S05)

The walk takes the first 4 096 references of `/CO`; the array is the document's and its length is
too. A longer array was cut in silence, so the fields past the cut showed stale values with no
word. Now the walk says, as its wall-clock stop does and through the same counted path (ADR 3469):
*the calculation order lists 4097 fields, and a walk takes its first 4096: the fields from entry
4097 on were not recalculated (ADR 7655)*.

## 2. No `/CO`: nothing calculates, and that is said (S06)

Table 224 makes `/CO` "(Required if any fields in the document have additional- actions
dictionaries containing a C entry …)", and Table 199's `/C` hands it the order: "The order in which
the document's fields are recalculated shall be defined by the CO entry". A form whose fields state
`/C` with no `/CO` array — absent, or not an array — has broken a requirement, and two responses
were open: calculate in an order of this program's, or not at all.

Not at all. `/CO` is both the order and the list of the fields that calculate: a field a present
`/CO` omits is not recalculated, and an absent `/CO` omits every field. Choosing an order — the
field tree's, say — would compute a chain whose fields read one another in an order no producer
wrote, and present the result as the form's. What was silent is now said once per distinct
sentence, naming the first four fields that state a `/C`: *Double, Total: the field states a
calculate action, and the interactive form dictionary states no /CO, which Table 224 requires of
such a form to order the calculations; with no order stated, no field was recalculated (ADR 7655)*.
A form none of whose fields states `/C` owes no sentence. The fields are found from the walk's own
field table, one lookup of each field's `/AA` per walk, only where `/CO` is missing.
