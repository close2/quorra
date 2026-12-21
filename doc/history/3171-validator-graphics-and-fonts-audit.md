# 3171 — The PDF/A validator's graphics and font rows audited

A read-only round on main at `9a33122af`. I worked in the worktree `pdf-viewer-audit3171`. It built
nothing and fixed nothing. It read `pdf-archive`'s graphics and font rows, the content survey and
the exemption behind them, and the converter remedies review 3166 had left unread, against ISO
19005-2, ISO 19005-4, their errata and ISO 32000-2. The review is
`doc/reviews/3171-validator-graphics-and-fonts-audit.md`, and its findings are in
`doc/reviews/3171-validator-graphics-and-fonts-audit/findings.json`: 29 findings, 2 high, 15 medium
and 12 low.

- **G01.** A content survey stopped at one of its bounds is reported by two rows only; every other
  content row says Met over a prefix, with no cut in the report.
- **T01.** Only the first code of a ToUnicode range in the Private Use Area is judged at 2a.
- **The survey's state.** Images carry no blending space (G02), a form's second invocation is not
  judged (G03), a stencil mask's initial grey is not counted (G04), mode 3 is per font (T09).
- **Silence on what is not there.** An `ICCBased` array with no stream (G13), a `FontFile2` that is no
  stream (T05), an undecodable page that exempts its resources (R01).
- **C01.** `DeviceCMYK` written under another `DefaultCMYK` moves a colour the statement calls the
  same.

Held: the part each row is scoped to, the coverage readings but one, and most remedies read. The
three font format judges in `pdf-font` and some converter modules were not read; the review lists
them. No owner question was needed.

**Gates.** The brief made this round read-only, with no `cargo` command of any kind, and the round
changed documentation only. No finding was run; each names the test that would fail. No gate ran
(0 of 0).
