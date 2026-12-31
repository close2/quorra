# 11446 — The Windows archive carries every program the window starts

Status: accepted, 2026-12-30. Amends section 2 of [2374](2374-the-windows-window-ships-as-a-self-contained-zip-and-the-snapshot-is-published-from-a-completed-run.md), which put one helper program into the archive.
Code: `.github/workflows/ci.yml`, the jobs `window` and `snapshot-window`.

## What was wrong

The archive `quorra-winui-x64-<commit>.zip` held the window, its library and `pdf-sandbox-worker.exe`. *Save a Clean Copy…*, a copy with a password or without one, and the conversion to PDF/A are made in `quorra-transform-worker` (ADRs 11330, 11375). It was not there, so each of them said that a part of the program was missing. Scripts, video and sound have their own programs, and lacked them too. No check saw it, because none went as far as the finished copy.

## Decision

- **Every program the window may start lies beside it**: the decoder's, the one for copies and archives, the script worker, the media worker and the one that plays sound. They are the ones the Windows leg of the snapshot built.
- **The README names each**, what it does, and the grant that gives it an AppContainer.
- **The check of the window saves a copy with a password and opens it.** The job builds that one worker itself, since the snapshot's are not there on a pull request.

## What it costs

A few minutes more in the `window` job, and a larger archive. Who starts another program from the window adds it to the list by hand; nothing counts them.
