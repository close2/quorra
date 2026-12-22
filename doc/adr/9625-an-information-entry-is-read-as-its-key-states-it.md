# 9625 — An information entry is read as its key states it

Status: accepted. Session 3191. Review 3168 findings R09, R17, R21. Clauses: ISO 32000-2 §7.3.5, §7.3.8.2, §7.9.2.2,
§14.3.3. Builds on ADRs 2358, 2681, 3238.

## Decision

**An `/Info` entry is read where it is met, and not looked up by its key's text.** A key that is not UTF-8 has no text;
looked up by a lossy one it was another name, its value null, and the entry left the document unsaid. It is now carried
by its bytes like any key Table 349 does not define.

**A value under a Table 349 key has the type the table gives the key.** `/Trapped` takes a name and the others a text
string, and a string its encoding does not define is not a text string. Such a value is the `unreadable` answer's, as
a date that is no date is: the operator discards it and the report names the key, or the conversion stops. Before, the
packet stated a replacement character the file does not hold.

**A rewritten metadata stream states no `/DL`**, which counted the bytes of the packet before it.

Tests: `an_information_key_that_is_not_utf_8_is_carried_by_its_bytes`,
`a_date_that_is_not_one_stops_the_run_unless_the_operator_said`,
`a_restated_packet_drops_the_length_of_the_one_before_it`.
