# 11550 — A name in a certificate is shown so that two do not look like one

Status: accepted. Session 3535. Clause: ISO 32000-2 §7.6.5 has nothing on how a recipient is shown; this is a choice.

## Context

Whoever makes a certificate writes the name into it. One made out to look like a colleague's is the easiest way to be put on the list of somebody else's copy, and no check of the
certificate finds it: nobody vouches for most of them, and this program does not say that somebody does.

## Decision

- Letters that show nothing are left out of a name, as are those that turn the direction of writing and control characters. White space of every kind is one space. A name is cut at a hundred letters. This is done where a certificate is read,
  so the command line and every window have it.
- **Two people in the list with the same name are told apart**, by who made their certificates out, until when, and by the first eight digits of the sum over each. The comparison leaves out spaces and capitals. The number
  is there only then: beside every name it would be read by nobody.
- **A name with letters of more than one of the Latin, the Greek and the Cyrillic alphabet is said to be one**, beneath the list before the copy is made and as a warning on the command line. Letters of these three look alike.
- That nobody has checked whom a certificate belongs to is said over the list every time, and again with the copy.

## Not chosen

- To refuse a name with two alphabets. There are people and companies that have one.
- Unicode's whole table of letters that look alike. It is a large table to carry for what remains: one alphabet's own look-alikes, such as `rn` and `m`, which it finds in honest names all the time.

## Cost

A name written whole in the letters of another alphabet looks like one in this one and is not remarked upon. Who made the certificate out stands beside it.
