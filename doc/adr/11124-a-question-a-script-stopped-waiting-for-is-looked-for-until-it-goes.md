# ADR 11124: a question a script stopped waiting for is looked for until it goes

**Status**: accepted.

## The question

A document's script asks something and nobody answers. After its wait the runner answers the script
as a closed dialogue does and marks the question withdrawn. The window then takes the dialogue down
(ADR 1643). It learns of the withdrawal by a tick of no time, sent once, a tenth of a second after
the wait.

The runner marks the withdrawal on a thread of its own. On a busy machine that thread can be later
than a tenth of a second. The window's one look then finds the question standing, and nothing looks
again: the dialogue stays up over a script that has long gone on, and what a person presses in it
reaches nobody.

## The decision

After a look that found the question standing the window looks again half a second later, for as long
as the question stands (`viewer_host::script_asks::LOOK_AGAIN`). The winit window sets its wake
again, the GTK windows their timeout and the Qt window its timer. The C interface already looks
again after another whole wait and is left as it is.

## What it costs

Nothing before the wait has run out, so a person who answers in time pays nothing. After it, one
tick of no time each half second until the runner's thread has run.

## What was not done

A longer first wait was not taken: it would move the moment and not the fault. The runner waking the
window itself would need a way from its thread into four event loops, for a case that a second look
settles.
