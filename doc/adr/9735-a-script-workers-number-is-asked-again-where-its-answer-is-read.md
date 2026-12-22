# 9735 — A script worker's number is asked again where its answer is read

Session 3221. Status: **accepted**, built in `crates/pdf-script/src/{numbers,wire}.rs`, `engine/{bridge,window}.rs`. Context: review
3208's B04; RFC 0008 section 6.2; ADRs 1736, 1762, 3686, 6925; ISO 32000-2 §7.3.3.

The realm refuses a script a `lineWidth` below zero, a `textSize` past 32767, a colour with a component that is no number and a
zoom outside the reference's bounds. The realm runs in the confined worker, and the host stored whatever eight bytes its answer
held. A NaN stored on a field makes every later save fail, because §7.3.3 has no syntax for one and the writer refuses the whole
update; the person's own edits in that document are then lost with it.

- **One predicate a member, asked twice.** `pdf_script::numbers` holds each range. The realm asks it to tell the script; the
  reader of an outcome asks it to hold the worker.
- **A number outside its range is a malformed answer**, `WireError::Invalid` naming the member, as a tag no encoding uses is. An
  honest worker cannot send one, so the whole outcome is refused and not only the one edit.
- **A destination's view numbers are finite.** The worker echoes a view the document stated, and `pdf_model::destination` keeps
  no number that is not finite, so the check refuses nothing honest.

The save is not taught to leave such a property out. The reader is the only way one arrives, and a save that drops a value in
order to succeed would hide a defect of ours the same way.
