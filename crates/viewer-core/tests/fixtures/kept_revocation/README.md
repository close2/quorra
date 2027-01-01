# An issuer's answer that is in force for years

`../fetched_revocation/generate.sh` run with `DAYS=3600 BITS=3072`: the same shapes, of which the document, its root and
the root's CRL are kept here. The signer's certificate names `http://crl.example.test/root.crl`. A window
judges by its own clock, so what can end here has its day, and `tools/check-winui-window.ps1` and the window tests
that use it are to be given a new one before the first of them:

- **31 December 2034**: the method. ETSI TS 119 312 Tables 2 and 4 phase out RSA with PKCS #1 v1.5 padding then, unless a
  later edition moves the day, and a window says so of a signature (ADR 4011). The keys have 3 072 bits because
  Table 6 phases out a smaller RSA modulus than 3 000 bits with the year 2026.
- **9 November 2036**: the list (ADR 11523). The certificates last a little longer.
