# 9587 — An `ActualText` in a property list written into its resources is read

Status: accepted. Session 3182. Review 3171 finding T04. Clauses: ISO 32000-2 §14.6.2; ISO 19005-4 section
6.2.10.8.

The row that an `ActualText` holds no private-use character read objects of their own and the dictionaries written
into content streams. A property list written directly into a resource dictionary's `/Properties`, and named by
`BDC`, is neither. The survey keeps the entry of one as it does an inline list's, where the operator that names it
runs; one that is an object stays with the walk over objects, so neither is reported twice.

Test: `a_directly_written_property_list_states_no_private_use`.
