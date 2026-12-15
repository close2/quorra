# 7495 — `dxcompiler.dll` is not shipped beside `quorra.exe`: on top of the burst it costs the turns it was to save

Session 2911. Status: **accepted: not shipped**, on the measurement below; nothing is wired. Context:
the owner's A2408 ("yes" to shipping `dxcompiler.dll` and `dxil.dll` beside `quorra.exe`, to be
re-evaluated once ADR 7462 option 1 was built and measured); ADRs 7461 (the compiler experiment),
7493 (option 1, built), 7494 (its measurement); `CLAUDE.md` principle 3 on C dependencies.

## What was measured

ADR 7494's runs again on the notebook, the same binary, with Microsoft's DirectX Shader Compiler
v1.10.2611 (`dxc_2026_11_26.zip` from the project's GitHub release, `bin/x64/dxcompiler.dll` and
`bin/x64/dxil.dll`) copied **beside the executable**, which is where a shipped copy would sit:
Windows searches the application's directory first, and wgpu 30's `Dx12Compiler::Auto` loads
`dxcompiler.dll` by name and uses FXC when it cannot. The compile phase fell by a factor of five
(the image kind 516 to 108 ms), so the library was the one used. Gaps 0, 0.8 and 3 s, the DXC burst
being about 0.4 s. Medians of three, frame wall time in ms:

| turn after page one | FXC, burst (ADR 7494) | DXC, no burst | DXC, burst |
|---|---|---|---|
| image, at once | 643 | 235 | 248 |
| image, after the burst (FXC 5 s, DXC 3 s) | **104** | 216 | 127 |
| line, at once | 1652 | 705 | 707 |
| line, after the burst | **240** | 661 | 486 |
| shading, at once | 1583 | 412 | 430 |
| shading, after the burst | **72** | 383 | 275 |
| soft mask, at once | 1667 | 485 | 506 |
| soft mask, after the burst | **139** | 451 | 329 |
| page one (text) | 84.5 | 93.4 | 92.9 |

## Why it is not shipped

**After the burst, DXC is slower than FXC on every kind**, by 23 ms for an image and by 200 to
250 ms for a line, a shading and a soft mask. ADR 7461 had already seen why: with DXC's output
WARP defers its own build of the pipeline to the first draw, so the compile the burst does ahead
is the smaller half, and the turn still pays the larger. With FXC the burst does nearly all of it.
DXC wins only for a turn made in the first three seconds after page one, and costs page one 8 to
9 ms (the warm set compiles in 54 ms against 41). A reader looks at page one longer than that
more often than not, and the owner's report is of turning to page two or three, not of racing to
it; so the shipped default stays FXC.

What shipping would also have cost, recorded so that a later reading does not repeat the
inventory: 24 MB per architecture; `dxcompiler.dll` under the LLVM release licence
(University of Illinois/NCSA) and the MIT licence, `dxil.dll` under the Microsoft Software
Licence Terms for the DirectX Shader Compiler, whose distributable-code clause attaches
conditions and whose data-collection clause is the program's own statement to make; an update
burden for a native library in the unconfined host, which compiles this program's own WGSL and
never a document's bytes.

## What reopens it

A hardware adapter's driver measured the same way, if its first draw does not defer the build as
WARP's does; or a warm-up that also draws once with each kind it compiles, which would move WARP's
deferred build into the burst as well (not built; it is a draw nobody asked for, and its own
question). The packaging path is CI's snapshot `Package` step (`.github/workflows/ci.yml`, the
`stage` directory), with the WinUI archive's staging beside it.
