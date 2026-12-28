# 10921 — A place to sign is left for somebody else, and asks them by itself

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3460. Clauses: ISO 32000-2 §12.7.5.5, Table 235, Table 237.

## Context

**Elsewhere.** A field tool among the form tools: draw, name, properties [X-opts]. Sending to signers is a paid service of each maker, with an
account (round 3461).

**How it goes wrong.** The empty box is a blank rectangle that says nothing. A click in one program signs, in another asks for a certificate one
lacks. LibreOffice calls the document invalid (seen, file 17).

**Better in a specialised tool.** The standard's own seed values can say which kind of certificate, which reasons and which time server are
wanted. Which program honours them was not found.

**Ours.** The field is known and does not answer (`crates/viewer-host/src/form.rs:119`).

## Decision

1. ***Place to sign*** beside *Sign …*: the box hangs on the pointer, *Who?* is typed into it, *Return* puts the next one. Names are proposed as
   *Signature 1*, never asked for.
2. **It shows in our window** *Anna Berg: sign here*, with a pen (10904). In the file stands the field, its tooltip and a thin line, so that a
   printed copy can be signed with ink.
3. **Whoever opens it** sees in the line: *2 places to sign. Yours?* and *Go there*. A click opens 10917's sheet with *Shown: in this field*
   chosen.
4. **Signed fields and empty ones are in the panel's story**, the empty ones last: *Still to sign: Ben Holm.*
5. ***More***: only certificates of a certain issuer, a time stamp required, the reasons to choose from (Table 237). A seed value that names an
   address is asked about, not followed.
6. **Seed values of others are kept** where the standard makes them binding, and said: *This field wants a time stamp from …*
7. **Fields come before the first signature.** Afterwards: *Signer One's signature stays whole, but this counts as a change.*

**Systems.** None. **Beneath.** A field and a widget (3459's 10834 makes fields), `/Lock`, `/SV`. **Size:** 1 round after 10834 and 10917.

**Scope.** The field is structure; the line in it is a mark. The same amendment as 10834's.

**Left to the owner.** Sending it round is mail, and stays with the person. A service of ours is not proposed.

## Not chosen

*Colours per signer*: with names they are not needed. *A chain that sends itself on.*
