# 9777 — An action object is followed by one sequence at every holder

Status: accepted and **built**.
Context: `crates/pdf-archive-convert/src/actions.rs` (`settle_tails`); finding 3219-C14.
Clauses: ISO 32000-2 §12.6.2 (Table 196's `/Next`, NOTE 1); ISO 19005-2 section 6.5.1.

## 1. What was wrong

Where a removed action leaves several survivors in an entry that holds one, the rest become the
first survivor's `/Next`. The survivor is an object, and another button may perform it. Button A's
action is a `Launch` followed by X and Y, and button B's is X: the archive had B perform Y as well,
and the report named only the `Launch`. The refusal that exists for this did not fire, because a
position that changed nothing recorded nothing. Two buttons sharing one such `Launch` were refused
instead, though both ask for the same sequence. A removed action naming one survivor twice left that
survivor followed by itself.

## 2. The decision

Each position says, once it is whole, what every action object it performs is followed by, whether
or not a removal changed it. The first position's answer is held, and a later one that differs stops
the conversion by the sentence it had, whichever came first. Equal answers are written once. A
survivor that would be followed by itself is refused the same way, since it has two tails at one
position.

## 3. What was weighed

Writing a copy of X for button A would answer both buttons. It makes an action object no producer
wrote, and the row it answers is one a person can also answer by leaving the action out. The
refusal says why it stops, and the copy can be argued when a file asks for it.
