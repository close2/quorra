# 11372 — The strength of a password is a time to guess, and a floor

Status: accepted, 2026-12-30. Builds ADR 10974 point 1's *said in time to guess, not in colours*. Clause: ISO 32000-2 §7.6.4.3.4. Code: `pdf_transform::guessing`.

## Decision

1. **What is reckoned** is how many guesses somebody makes who knows how people choose passwords. The password is cut into pieces, each the cheapest thing it can be: one of a hundred favourites, a word or a name, a year or a
   date, a row of keys, something repeated, or a letter by itself. Capitals, and figures in place of letters, cost what they cost to try. Of all ways to cut it the one with the fewest guesses counts, and half of them
   are made before the right one.
2. **What is assumed** is a million guesses in a second. One guess is one run of Algorithm 2.B, which takes this program about two thousandths of a second on one processor core; so it is somebody with two thousand such cores, or
   with graphics cards that do as much. The number is an assumption and no measurement of anybody's machines, and stands in one constant.
3. **It is a floor.** A password that somebody finds for another reason, because it is written down or used elsewhere, takes no time, and no reckoning sees that. A random password may be told a shorter time than it has, since a
   piece of it can look like a word. Nobody is told a longer one than the reckoning gives.
4. **No list of words is carried.** A run of letters that could be a word counts as one of 200 000. That makes weak what a list would call weak, at the cost of being hard on letters that are no word. A list would be megabytes
   in a program that starts fast, and be right for its languages only.
5. **The sentence has a rough time** — at once, minutes, days, years, longer than anybody waits — and no figure that looks exact. The same sentence is in every window and at the terminal.
6. **A weak password is not refused.** It is the person's file.

## Not chosen

*Bars and colours*: they say *good* and not for what. *Rules such as one capital and one figure*: they make `Password1`. *Asking a service whether the password is known*: nothing leaves the machine.
