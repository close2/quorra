# 11120 — The window drive says what it lacks, and answers what the window now asks

Session 3466. Status: **accepted**. Context: ADR 1605 (a step waits for the window's own line), ADR
4436 (a loopback address is asked about at every level but refuse), ADR 3201 (a media file is asked
about), ADR 3991 (`/FullScreen` is asked about), ADR 8517 (a tab span's content is discarded).

A run of `tools/drive-windows.sh` on this machine gave a quarter of its steps as *wrong*, and most of
them were the drive's. Six kinds of cause, six rules:

1. **A program the drive needs is named in its header and looked for before the first step.** The
   windows start helper programs built separately (`pdf-media-worker`, `quorra-transform-worker` and
   the rest of `HELPERS`); one that is missing is said at the start with what a person does without it.
   Every window says so itself when it reaches for one, so a missing helper is a sentence and not a
   silence.
2. **Accessibility is looked for where distributions put it.** `at-spi-bus-launcher` is in `/usr/lib` on
   Arch and `/usr/libexec` on Debian, and the probes need the `Atspi` introspection data
   (`gir1.2-atspi-2.0`). Without either, the steps that read the bus are *not offered*, with that
   reason; they are not *wrong*.
3. **A question a window has begun to ask is answered, and that it was asked is judged.** The loopback
   question, the media question and the full-screen question are each waited for and answered. The
   answer *no* is judged too, by what did not happen.
4. **A place on a toolkit's window is read, not remembered.** Its panels are laid out by the platform's
   fonts and theme, so the popup's icon and the link are found on the photograph by their colours, a
   list's last option from the list's own window, and a control from the accessibility bus.
5. **A letter the keyboard has not got is given a key before a window starts.** xdotool gives such a
   letter a key for the moment it types it, and a busy toolkit that reads the change late drops the
   letter. The Arabic searches' letters are put on empty keys with `xmodmap` as the display comes up.
6. **A step that needs a quick machine says so when the machine was slow.** The held picture of a zoom
   can be seen only where a frame lands inside one refresh. The step reads the window's own times: a
   stand-in before the refresh is *wrong*; one after it at every notch is *not offered*, with the
   quickest frame's time.

No step was loosened to pass: a step whose fixture had stopped being what the step describes was given
such a fixture again. The bar's page is written filtered as the step says; the slow page is made of
half-transparent marks, because its two hundred thousand opaque ones now draw in under 70 ms, before
there is a page in progress to show.
