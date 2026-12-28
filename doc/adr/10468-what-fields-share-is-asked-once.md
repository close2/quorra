# 10468 — What fields share is asked once

Status: accepted. Session 3383. Findings 3382-C07 and 3387-C02. Clauses: ISO 32000-2 §7.3.10, §12.7.4.1, Tables 228
and 234. Extends ADRs 9898, 10435 and 10441.

## Context

Filling in was judged by walks whose length was a product the file chooses: each item chosen was looked for among all the values left,
each of any number of fields that name one `/V`, `/I`, `/RV` or `/Opt` read it whole again, and each field filled in asked every kid of an
array that any number of them may name. A file of a few megabytes made the comparison run for minutes.

## Decision

`revision/filling.rs` keeps, for each of the two states, what it found of everything that more than one field may name or take from
the field above it, by where that stands (`At`): what a value says and whether it may be one; the texts of a value's members and the
names of an option, by the array and the index where they have no number of their own; the answer for a set of `/I`, `/V` and `/Opt`;
the name a button's value or state is; whether a dictionary of appearances has a state; and the kids of an array by the field each
names as its `/Parent`, which is one (§12.7.4.1). A text is kept as its digest, so that what is kept of an object does not grow with it.
The values are counted and one is taken off for each item. What a field writes in its own dictionary is as long as the field and is read
each time.

A kid that names no parent is a widget of no field, and is asked by itself where the update wrote it.

## Not chosen

*The comparison's allowance* (ADR 9898). It bounds what has to be asked for each object anew, and refuses what is past it. These
questions have one answer each.

Tests: `what_a_change_costs::the_items_of_a_list_are_looked_for_once_each`, `::a_value_many_fields_share_is_read_once`,
`::a_long_name_many_fields_share_is_read_once` and `::a_kids_array_many_filled_buttons_share_is_read_once` count the entries
read for a file and for one twice as large.
