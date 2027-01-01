# Q3016 — How long does a signature with the usual key count?

Source: round 3546, ADR 4011 (A1172).
Status: **open** — answered when `A3016-how-long-does-a-signature-with-the-usual-key-count.md` exists beside this file.
The work goes on without it, built as recommended.

## The situation

Most signed PDFs are signed with an RSA key of 2048 bits. The European standard for signature methods (ETSI TS 119 312 V2.1.1, clause 8.4, Table 6) ends keys of 1900 to 2999 bits
on 31 December 2026. By A1172 a signature whose method has ended is not confirmed. So since 1 January 2027 this is what a person reads over such a signature that carries no time
stamp, whoever signed it and whenever:

> Unchanged since it was signed. The signature is made with a method that is not held to be safe any more.

One with a time stamp from before 2027 is still confirmed.

Two things in this are harsher than the standard:

- **Table 6 is not all it says.** The paragraph under it forbids *new* certificates for such keys from 2027, and lets one issued by 31 December 2026 be valid until 31 December 2028 at the
  latest. The program did not read that paragraph.
- **The words.** Nobody has broken such a key. What is missing is the proof that the signature was made while the method counted.

Against it stands that the same standard calls the year in the table the end of the method, and wants it gone quickly.

## The question

**May a signature with such a key be confirmed until the end of 2028, where its certificate was issued by the end of 2026 and ends by the end of 2028?**

1. **Yes, and the words change too** (recommended). Where a method has only run out, the line says what is missing, for example: "Nothing proves that it was signed before its method ran
   out." Methods that are broken (MD5, SHA-1, short keys) keep today's words.
2. **Only the words.** Such a signature stays unconfirmed from 2027 on.
3. **As it is now.**

A certificate that runs past 2028 is not confirmed in any of the three.
