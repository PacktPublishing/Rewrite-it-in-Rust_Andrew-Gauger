/* The timeline over RTT: one up channel, written by the firmware and
 * drained by the host over SWD. The control block's layout is
 * SEGGER's, so any RTT host finds it by the `_SEGGER_RTT` symbol or
 * by scanning RAM for its ID. Built only with `make TIMELINE=1`. */
#include "timeline.h"

#include "board.h"

#include <string.h>

#define UP_SIZE 1024u

struct rtt_buffer {
    const char       *name;
    char             *buf;
    uint32_t          size;
    volatile uint32_t wr;
    volatile uint32_t rd;
    uint32_t          flags;    /* 0: drop a line that does not fit */
};

struct rtt_cb {
    char              id[16];
    int32_t           max_up;
    int32_t           max_down;
    struct rtt_buffer up[1];
    struct rtt_buffer down[1];
};

static char up_buf[UP_SIZE];
static char down_buf[16];   /* unused; a host expects one */
struct rtt_cb _SEGGER_RTT;

static void rtt_init(void)
{
    if (_SEGGER_RTT.max_up) {
        return;
    }
    _SEGGER_RTT.max_up = 1;
    _SEGGER_RTT.max_down = 1;
    _SEGGER_RTT.up[0].name = "timeline";
    _SEGGER_RTT.up[0].buf = up_buf;
    _SEGGER_RTT.up[0].size = UP_SIZE;
    _SEGGER_RTT.down[0].name = "unused";
    _SEGGER_RTT.down[0].buf = down_buf;
    _SEGGER_RTT.down[0].size = sizeof down_buf;
    /* The ID last, so a host never finds a half-made block. */
    memcpy(_SEGGER_RTT.id, "SEGGER RTT", 11);
}

static void rtt_write(const char *s, uint32_t n)
{
    struct rtt_buffer *b = &_SEGGER_RTT.up[0];
    uint32_t wr = b->wr;
    uint32_t rd = b->rd;
    uint32_t space = rd > wr ? rd - wr - 1 : b->size - (wr - rd) - 1;

    if (n > space) {
        return;
    }
    for (uint32_t i = 0; i < n; i++) {
        b->buf[wr] = s[i];
        wr = wr + 1 == b->size ? 0 : wr + 1;
    }
    b->wr = wr;
}

static char *put_u32(char *p, uint32_t v)
{
    char tmp[10];
    int n = 0;

    do {
        tmp[n++] = (char)('0' + v % 10);
        v /= 10;
    } while (v);
    while (n) {
        *p++ = tmp[--n];
    }
    return p;
}

static void line(const char *key, const char *name, uint32_t value)
{
    char out[64];
    char *p = out;
    size_t k = strlen(key);

    rtt_init();
    *p++ = 't';
    *p++ = '=';
    p = put_u32(p, millis());
    *p++ = ' ';
    memcpy(p, key, k);
    p += k;
    *p++ = '=';
    if (name) {
        size_t m = strlen(name);
        if (m > sizeof out - (size_t)(p - out) - 2) {
            m = sizeof out - (size_t)(p - out) - 2;
        }
        memcpy(p, name, m);
        p += m;
    } else {
        p = put_u32(p, value);
    }
    *p++ = '\n';
    rtt_write(out, (uint32_t)(p - out));
}

void tl_state(const char *name)
{
    line("state", name, 0);
}

void tl_event(const char *name)
{
    line("event", name, 0);
}

void tl_loop(void)
{
    static uint32_t passes, since;

    passes++;
    if (millis() - since >= 1000) {
        since = millis();
        line("loops", 0, passes);
        passes = 0;
    }
}
