# 11546 — People are named on the command line by the files of their certificates

Status: accepted. Session 3533. Clause: ISO 32000-2 §7.6.5.1.

## Decision

`quorra-transform protect in.pdf --for anna.cer --for ben.cer --forbid copy,change --for-me me.cer -o out.pdf`

- `--for <file>` once for each person: DER, PEM, or the `.p7b` an address book writes. A file may hold the authorities' certificates beside the person's; one
  with two people, or with a private key, is refused in words.
- **A `--forbid` is about the person before it**, as people say it: *for Ben, but no copying*. In front of any `--for`, or twice after one, it is a usage error
  rather than a guess. It has the four words it has for a password.
- `--for-me <file>` is one's own certificate, with everything allowed. Without it the run ends with a warning, status 3.
- `--for` with a password, `--owner` or `--none` is a usage error.

The report names each person as their certificate does, who made the certificate out and what is held back, and says that nobody checked whose it is; the JSON
has the same under `people`. A name is somebody else's text on this person's terminal, so control characters and marks that turn the direction of writing are left out
of it, and it is cut at a hundred letters.

The document's own restriction on being changed is asked where it was asked before, whatever the copy is locked by.

## Not chosen

- `--for name@example`, looked up in a directory: it would send whom one writes to over the network.
- Groups with a name of their own on the command line: the lists are made from what each person may do.
