# 9632 — A value one name contradicts is read as the closest type

Status: accepted. Session 3192. Review 3172 finding V26. Clause: ISO 32000-2 §7.5.2, through ISO 19005-2 section 6.1.2.

The version survey ruled a candidate type out where one name the value states is not listed for its key. Where that ruled
out every candidate, the value was read as nothing and the survey still called itself complete: a link annotation with
`/H /X` hid its PDF 2.0 `/ca`, and a lowering wrote `%PDF-1.7` over it.

**The candidates with the fewest contradictions are read**, those of `/Type`, `/Subtype` and `/S` counted first because
they say what the object is. A candidate nothing contradicts still wins over any other, so a value that was read before
is read as it was. The cost is the module's own: a key read under the wrong type costs a refusal, and one missed costs a
wrong header. Marking the survey incomplete would have refused every such file without saying what is in it.

Test: `pdf-archive`'s `file_structure_rows::a_value_one_name_contradicts_is_read_as_the_closest_type`.
