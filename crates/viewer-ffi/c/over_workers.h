/* The two sides of the C programs here: the documents read in the program itself, or by confined
 * workers where QUORRA_C_WORKERS names the folder those are in, which is never the program's own. */
#ifndef QUORRA_C_OVER_WORKERS_H
#define QUORRA_C_OVER_WORKERS_H

#include "quorra.h"

#include <stdio.h>
#include <stdlib.h>

/* These programs have no loop, so every call waits for the worker. */
#define PATIENCE_MS 60000u

static inline const char *the_workers(void)
{
    return getenv("QUORRA_C_WORKERS");
}

/* Says where the workers are, if they are to read. A folder without one is refused, and the last folder
 * that was taken stands. */
static inline int say_where_the_workers_are(void)
{
    if (the_workers() == NULL) {
        return 1;
    }
    if (quorra_workers_in("/nowhere/at/all") != QUORRA_NO_WORKER) {
        fprintf(stderr, "a folder without a worker is refused\n");
        return 0;
    }
    int32_t status = quorra_workers_in(the_workers());
    if (status != QUORRA_OK) {
        fprintf(stderr, "quorra_workers_in: %s\n", quorra_status_message(status));
        return 0;
    }
    return 1;
}

static inline quorra_viewer *a_viewer(uint32_t width, uint32_t height, float scale)
{
    if (the_workers() == NULL) {
        return quorra_viewer_new(width, height, scale);
    }
    quorra_viewer *viewer = NULL;
    int32_t status = quorra_viewer_new_confined(width, height, scale, false, PATIENCE_MS, &viewer);
    if (status != QUORRA_OK) {
        fprintf(stderr, "quorra_viewer_new_confined: %s\n", quorra_status_message(status));
        return NULL;
    }
    return viewer;
}

/* Settings that have a window's documents read on this run's side. */
static inline int32_t some_settings(quorra_settings **settings)
{
    int32_t status = quorra_settings_new(settings);
    if (status == QUORRA_OK && the_workers() != NULL) {
        status = quorra_settings_confined(*settings, true, false, PATIENCE_MS);
    }
    return status;
}

static inline int32_t a_window(const char *path, const char *fragment, quorra_window **window)
{
    quorra_settings *settings = NULL;
    int32_t status = some_settings(&settings);
    if (status == QUORRA_OK) {
        status = quorra_window_open_under(path, fragment, settings, window);
    }
    quorra_settings_free(settings);
    return status;
}

/* `status` of a question, kept for ANSWERED, and whether the question is to be asked again: the worker
 * has been heard on it then. */
static int32_t last_answered;

static inline int is_heard_now(quorra_viewer *viewer, int32_t status)
{
    last_answered = status;
    return status == QUORRA_NOT_YET
           && quorra_viewer_hear(viewer, PATIENCE_MS, NULL) == QUORRA_OK;
}

static inline int is_looked_at_now(quorra_window *window, int32_t status)
{
    last_answered = status;
    return status == QUORRA_NOT_YET && quorra_window_tick(window) == QUORRA_OK;
}

/* A question asked of a viewer or a window, and again where the answer had still to come: what one answer
 * says may raise the next question, and no question here goes further than four of them. */
#define ONCE_MORE(heard, one, question, otherwise) \
    (heard((one), (question)) ? (otherwise) : last_answered)
#define AS_ANSWERED(heard, one, question)                                         \
    ONCE_MORE(heard, one, question,                                               \
              ONCE_MORE(heard, one, question,                                     \
                        ONCE_MORE(heard, one, question, (question))))
#define ANSWERED(viewer, question) AS_ANSWERED(is_heard_now, viewer, question)
#define ANSWERED_BY(window, question) AS_ANSWERED(is_looked_at_now, window, question)

/* A count, which has no status to say that it was not heard yet: asked, heard, and asked again. */
#define COUNTED(viewer, count) \
    ((void)(count), (void)quorra_viewer_hear((viewer), PATIENCE_MS, NULL), (count))

/* The line that says what confines the reading, printed. */
static inline void say_the_confinement(int32_t status, const char *line)
{
    printf("confinement: %s\n", status == QUORRA_OK ? line : quorra_status_message(status));
}

#endif
