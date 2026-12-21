# Test-only TLS authority for the `ipps://` submission tests

Used only by `src/print_submission/tests/ipps.rs`, whose loopback endpoint serves
`test-only-leaf.der` with `test-only-leaf-key.der` and whose client trusts `test-only-root.der`
alone. Nothing here is trusted anywhere else; the key is published on purpose.

Made with OpenSSL, P-256, valid for a hundred years from 2026-12-21:

- the root: `openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 36500
  -subj "/CN=quorra test-only ipps root" -addext "basicConstraints=critical,CA:TRUE" -addext
  "keyUsage=critical,keyCertSign"`;
- the leaf, signed by the root: subject `/CN=127.0.0.1`, `basicConstraints=critical,CA:FALSE`,
  `keyUsage=critical,digitalSignature`, `extendedKeyUsage=serverAuth`,
  `subjectAltName=IP:127.0.0.1,DNS:localhost`;
- each certificate written as DER (`openssl x509 -outform DER`), the key as unencrypted PKCS #8 DER
  (`openssl pkcs8 -topk8 -nocrypt -outform DER`).
