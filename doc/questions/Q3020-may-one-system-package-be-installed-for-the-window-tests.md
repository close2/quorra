# Q3020 — Would you install one system package for the window tests?

Source: round 3571.
Status: **open** — answered when `A3020-may-one-system-package-be-installed-for-the-window-tests.md` exists beside this file.
The work goes on without it, with a copy of the package's file in a directory of ours.

## The situation

The tests that drive our windows ask them, as a screen reader would, what they show. For that Python needs one small description file, which Debian ships in the package
`gir1.2-atspi-2.0`. It is not installed on the server. We use a copy of our own, and a run that does not name the copy cannot ask the window anything. Two rounds took that for eight faults of
the program, which were none. The tests now say so instead of calling a step wrong.

## The question

**Would you run `sudo apt install gir1.2-atspi-2.0` on the server?** Recommended: yes. It adds the description file and no running service.
