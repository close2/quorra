# 11374 — A person at a terminal is asked for a password, and a script is not

Status: accepted, 2026-12-30. Builds ADR 11063 points 1 to 3. Clause: ISO 32000-2 §7.6.4.1. Code: `terminal-password`, `windows_sandbox::console`, `quorra-transform`, `quorra-retrieve`, `quorrafs`, `quorrafs-projected`.

## Decision

1. **One small crate asks, for all four programs.** It reads from the terminal key by key into the type that is wiped, shows nothing, not even dots, takes Backspace and Ctrl+U, and gives the terminal back as it was. Ctrl+C is a *no*
   that the program reads, so it never leaves a terminal that shows nothing.
2. **A person is there where standard input and standard error are both terminals.** Only then is anything asked: three times at most, and *This password does not open it* between.
3. **A script is never asked.** `quorra-transform` and `quorra-retrieve` end with 8, *a password is needed* (ADR 11065), with a sentence that names the two flags.
4. **`--password-fd` and `--password-file`** in every one of them, never both. The first line counts, without its ending. `--password` is answered with why there is none: an argument can be read by others on the machine.
5. **`protect in.pdf -o out.pdf`** asks for the new password twice, says how long it takes to guess, and says that nobody can open the copy without it. `--none` writes a copy without. `--owner` asks for the second one, and
   `--forbid print,copy,change,fill` says what the first does not allow. In a script the new ones come by `--encrypt-user-fd`, `--encrypt-owner-fd` or the same two ending in `-file`.
6. **The two programs that show a document as a folder** ask before the folder is there. Where nobody can be asked the folder comes up as before and each use of it is refused by name; their ends keep the numbers they had, for
   they have no verb whose result a script reads.
7. **Windows' console hides typing by its own call**, in the crate that holds the calls of that system. That crate's test needs a console; the lint of this machine reads the code and does not run it.

## Not chosen

*Opening the terminal by name when input is a pipe*, as `ssh` does: a script run by a person would stop to ask. *A variable of the environment*: child processes and crash reports get it.
