Status: complete
Given: 2026-12-16, in conversation — transcribed by the round
Owes: allow corpus-walk slow entries to not hold a merge when load > 10, solo wall time < 30 s, and alternated examples/open_one user instruction counts (2 runs per arm) are within 0.5 % of main

> Q2460 agreed.

Reading: Yes — apply the proposed ADR 7061-style instruction-count release rule to corpus-walk `slow` entries (load > 10, solo run < 30 s, two alternated `examples/open_one` runs per arm within 0.5 % of `main`'s user instructions; no static allowlist).
