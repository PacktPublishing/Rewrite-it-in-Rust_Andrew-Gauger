/* Readings waiting for a radio window. Oldest is dropped. */
#include "ringlog.h"

#define SLOTS 16u

static reading_t slots[SLOTS];
static unsigned  head;
static unsigned  count;

void ringlog_push(const reading_t *r)
{
    slots[(head + count) % SLOTS] = *r;
    if (count < SLOTS) {
        count++;
    } else {
        head = (head + 1) % SLOTS;
    }
}

bool ringlog_pop(reading_t *r)
{
    if (count == 0) {
        return false;
    }
    *r = slots[head];
    head = (head + 1) % SLOTS;
    count--;
    return true;
}
