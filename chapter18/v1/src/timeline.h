/* The bench's timeline, for Chapter 16's power model. Not part of V1:
 * `make TIMELINE=1` builds it in, and without it every call below
 * compiles to nothing. Lines go out over RTT, read by probe-rs over
 * SWD, so USART2 carries only the radio's own bytes.
 *
 *   t=<ms> state=<name>    the MCU's state from now on
 *   t=<ms> event=<name>    a charge, counted once
 *   t=<ms> loops=<n>       superloop passes in the last second
 */
#ifndef TIMELINE_H
#define TIMELINE_H

#include <stdint.h>

#ifdef TIMELINE
void tl_state(const char *name);
void tl_event(const char *name);
void tl_loop(void);
#else
#define tl_state(name) ((void)0)
#define tl_event(name) ((void)0)
#define tl_loop()      ((void)0)
#endif

#endif
