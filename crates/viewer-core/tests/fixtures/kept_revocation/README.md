# An issuer's answer that is in force for years

`../fetched_revocation/generate.sh` run with `DAYS=3600 BITS=3072`: the same shapes, of which the document, its root and
the root's CRL are kept here. The signer's certificate names `http://crl.example.test/root.crl`. A window
judges by its own clock whether an answer it kept is in force (ADR 11523), so this list has to be: it is until
9 November 2036, and `tools/check-winui-window.ps1` and the window tests that use it are to be given a new one
before then. The certificates last a little longer. The keys have 3 072 bits because ETSI TS 119 312 Table 6
phases out a smaller RSA modulus than 3 000 bits with the year 2026, and a window says so of a signature.
