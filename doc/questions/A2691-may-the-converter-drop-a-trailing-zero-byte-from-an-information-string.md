Status: complete
Given: 2026-12-23, in conversation — transcribed by the round
Owes: strip trailing zero bytes (and only trailing zero bytes) from PDFDocEncoding `/Info` (Table 349) strings, carry the remaining defined text into the XMP packet, and record the rewrite in the conversion report (and `xmpMM:History`), leaving interior zero bytes and any other undefined bytes under `unreadable` (acting round)

> Q2691: yes.

Reading: adopts Q2691's recommendation, quoted and attributed: *"May zero bytes at the end of such a string, and only there, be dropped, the rest carried into the packet, and the report say so? Recommended: yes."* A zero byte elsewhere, or any other byte `PDFDocEncoding` leaves undefined, remains handled by `unreadable`.
