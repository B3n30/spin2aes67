#include <stdint.h>
static void be32(uint8_t *d, uint32_t v) {
    d[0]=v>>24; d[1]=v>>16; d[2]=v>>8; d[3]=v;
}
// First sample is aligned to an integer PTP millisecond. PCM is left justified.
void packet(uint8_t out[300], const int32_t pcm[96], uint64_t ms,
            uint16_t seq, uint32_t ssrc, uint8_t pt) {
    out[0]=0x80; out[1]=pt; out[2]=seq>>8; out[3]=seq;
    be32(out+4,(uint32_t)(ms*48));
    be32(out+8,ssrc);
    for (unsigned i=0;i<96;i++) {
        uint32_t x=(uint32_t)pcm[i];
        out[12+i*3]=x>>24; out[13+i*3]=x>>16; out[14+i*3]=x>>8;
    }
}

#ifdef __linux__
#include <sched.h>
int request_tx_priority(void) {
    const struct sched_param p = { .sched_priority = 20 };
    return sched_setscheduler(0, SCHED_RR, &p);
}
#else
int request_tx_priority(void) { return -1; }
#endif
