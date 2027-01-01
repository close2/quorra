# Fetched revocation fixtures, served on the loopback

`../fetched_revocation/generate.sh` run with `CRL_URL=http://127.0.0.1:47391/root.crl` and
`OCSP_URL=http://127.0.0.1:47391/responder`: the same shapes as `../fetched_revocation/`, with the
signer's certificate naming a distribution point and a responder on this machine's loopback, so a
window test can serve them (`viewer-ffi`'s `window/revocation_tests.rs`, ADR 4216). The port is
fixed because the certificate is signed before any test runs. The host instant is
`host-time-unix.txt`; the CRL and the response are current for sixty days after it, and the window
test does not depend on that. The window judges the certificates by its own clock: they are
valid until 28 November 2036, and the test is to be given new ones before then.
