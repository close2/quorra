# Q3018 — May a signature be called valid when a certificate behind it was sealed with a broken method?

Source: round 3568, finding 3568-21, ADR 11766; `A1172` and `A3016` on the methods themselves.
Status: **open** — answered when `A3018-a-certificate-sealed-with-a-broken-method.md` exists beside this file.
The work goes on without it: the sentence of option 1 is built, and the word *valid* stays until the answer.

## The situation

A signature in a PDF is made with a person's key. Who that person is, a certificate says, and that certificate is itself signed by an authority, often with one more authority above it.
By `A1172` a signature made with a broken method (MD5, SHA-1, a short key) is not called valid. Nothing was decided for the certificates: one of them may be signed with SHA-1 or MD5 while
the signature over the document itself is made with a good method.

Until now such a signature was called valid and nobody was told. What can go wrong: whoever can forge a certificate under a broken method can put another person's name on a signature.
For MD5 such forged certificates have been shown in use. For SHA-1 it is possible and costly.

The certificate of the authority a person trusts directly is not meant: its own signature proves nothing and is not asked.

## The question

**What should a person read over such a signature?**

1. **Valid, and *Notices* names the certificate and its method.** Old signatures stay as they were; a forged one has the word too.
2. **Not confirmed** (recommended), with the certificate and the method named as the reason. It is what `A1172` says of the signature itself. Many signatures of about 2009 to 2015 lose the
   word, unless a time stamp shows that they were made while the method still counted.
3. **Not confirmed for MD5 alone.** SHA-1 is named in *Notices*, as in option 1.
