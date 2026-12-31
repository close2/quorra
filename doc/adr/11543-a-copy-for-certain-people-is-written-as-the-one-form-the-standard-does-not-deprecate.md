# 11543 — A copy for certain people is written as the one form the standard does not deprecate

Status: accepted, point 4 of ADR 10974, the first of its two rounds. Session 3533. Clauses: ISO 32000-2 §7.6.5, §7.6.6.

## Context

A document that only certain people can open was read (ADRs 2801, 2802, 2810, 2821) and not written. §7.6.5.2 has three `/SubFilter`s, Table 20 several
ciphers, and most of both is deprecated.

## Decision

- **One form.** `/SubFilter /adbe.pkcs7.s5`, `/V` 5, one crypt filter `DefaultCryptFilter` with `/CFM /AESV3` for strings, streams and embedded files,
  and `/Recipients` in it. The output is PDF 2.0, as under a password (ADR 1161). `/Length` is 256: Table 25 has public-key handlers give bits, and
  Errata Collection 3's Issue #184 says so for `AESV3`.
- **One list for each set of permissions**, which Table 23 asks for. Two people who may do the same stand in one list, whatever order they were named
  in, and somebody named twice stands in it once. Somebody named twice who may do something else each time is refused, since a reader takes the first
  list and the second would say what does not hold.
- **Bit 2 is set where nothing is held back.** Table 24 has it permit a change of the encryption and everything else, so such a person may also take the
  protection off. With anything held back it is clear.
- **Bits 13 to 32 are 1**, by Issue #475, and one seed is in every list, since there is one key.
- **Sealing comes first, writing after.** `Recipients::seal` makes the lists and the key and is the only step that can refuse a person;
  `serialize_for_recipients` and `CopyEncryption::Recipients` write with what it made. The file's strings and streams are encrypted by the code that
  encrypts them under a password, so §7.6.2's exceptions are one set of predicates.

## Evidence

A copy of a document of this tree for people with RSA, P-256 and brainpoolP384r1 keys, in two lists: pyHanko opens it as each of them, with the
permissions of their own list, and not as somebody else; `openssl cms -decrypt` opens each list with the keys of the people in it and refuses the others,
and what it gives back ends in the four bytes of permissions. qpdf, poppler and mupdf have no such handler and say so.

## Not chosen

- `adbe.pkcs7.s3` and `s4`, and `AESV2` for older readers: deprecated, and ADR 10974 has no older encryption either.
- Lists for single embedded files or streams: §7.6.6 allows them and nobody asked.
