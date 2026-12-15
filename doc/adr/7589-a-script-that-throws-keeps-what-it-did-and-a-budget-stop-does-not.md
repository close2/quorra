# 7589 — A script that throws keeps what it did; a budget stop does not

Session 2923. Status: **accepted** and **built**. Amends ADR 1603 section 3's "A run that does not
finish hands back no edit and leaves the realm's table as it was", and ADR 1591's `ScriptResult`
sentence, for a script's own throw only. Answers review 2336's S01.
Context: ISO 32000-2 §12.6.4.17; ECMA-262 11th edition (the language ISO 21757-1's erratum #185
names), `ScriptEvaluation`; Adobe's *JavaScript for Acrobat API Reference* at `ab3b42a7` (A193
answer 7), "Field properties" (`value`) and "event properties" (`rc`); RFC 0008 section 4.3.
Code: `crates/pdf-script/src/engine/mod.rs` (`Realm::run`), `src/outcome.rs` (`Outcome`),
`crates/pdf-model/src/view/scripts.rs` (`ScriptResult`).
Tests: `crates/pdf-script/tests/realm.rs` (`threw_after_rc_false_still_refuses`,
`a_write_before_a_refused_call_stands`, `a_stopped_run_hands_back_no_edit_and_leaves_the_realm_as_it_was`,
`a_write_to_page_num_is_a_page_turn_the_script_reads_back`), `fixtures.rs`, `timers.rs`,
`census_members.rs`.

## 1. Two endings that were one

`Realm::run` kept a run's edits and read its `event` back only where the script ran to its end. A
script that threw — its own `throw`, a `TypeError`, or a refused member left uncaught — was treated
as one a budget stopped: every write discarded, `event.rc` never read. So `event.rc = false;
this.mailDoc();` in a validate script committed the value it refused, and a calculation that wrote
a field before meeting `this.mailDoc()` left none of its writes, though a question it put had been
shown. ADR 1602's census counted 9 725 of 20 699 runs as throws, so the rule decided most runs.

## 2. What a throw keeps, and why

§12.6.4.17 says a processor "shall execute a script that is written in the ECMAScript programming
language" and hands what a script means to ISO/DIS 21757-1, whose language is ECMA-262. There, an
uncaught throw is an abrupt completion of `ScriptEvaluation`, and nothing in that algorithm undoes a
side effect the script already caused. The reference's `Field.value` is read/write and takes effect
when it is written, with no transaction around a script. So a throw ends the script and leaves
everything it did standing: its field writes are edits as a finished run's are, the realm's table
keeps them, and `event.rc`, `event.value` and `event.change` are read as the script left them. This
is also the degradation RFC 0008 section 4.3 promised: a form behaves as it does in a Reader whose
administrator turned the same calls off, where the writes before the refused call stand.

## 3. What a budget stop keeps: nothing, as before

A budget stop is this program's ending, not the script's: ADR 1603's argument — a calculation cut
half way has set some fields and not others — holds for it alone, and it still hands back no edit
and puts the realm's table back. A script that never ran (unparsed, declined, too deep) changes
nothing either. The report says how each run ended, a throw included.
