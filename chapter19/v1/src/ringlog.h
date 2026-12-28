/* Readings waiting for a radio window. Oldest is dropped. */
#ifndef RINGLOG_H
#define RINGLOG_H

#include <stdbool.h>
#include "reading.h"

void ringlog_push(const reading_t *r);
bool ringlog_pop(reading_t *r);

#endif
