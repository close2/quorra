# 9672 — A received DEVMODE is exactly as long as it states

Session 3204. Status: **accepted**, built in `crates/print-windows/src/devmode.rs`. Context: review 3170's C19;
principle 3; ADRs 4541, 5077.

The confined worker sends the dialog's `DEVMODE` back to the unconfined broker as the job's ticket. `CreateDCW` and
`ResetDCW` take its address and no length, and a driver reads `dmSize` plus `dmDriverExtra` bytes. Only the fixed
structure's length was checked, so a compromised worker could have the driver read past the buffer in the person's own
process.

- `devmode::whole` is the one check, on plain bytes and tested on any system: at least the 220 bytes of `DEVMODEW`, and
  the two stated sizes summing to exactly the length given.
- The broker applies it where a call is read, so such a message ends the job before any print system is asked. The two
  places in `abi` that take a `DEVMODE` as bytes apply it too, through one function, and so does the dialog's answer.
- Equality, not "no more than": what the dialog returned was already cut to its stated length before it was sent, so
  another length is not something an honest worker sends.
