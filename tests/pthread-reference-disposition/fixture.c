#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <limits.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

static int exercise(pthread_mutex_t *m, int val, int sentinel) {
    int expected = val < 0 ? EINVAL : val == 0 ? 0 : EAGAIN;
    unsigned char before[sizeof *m];
    memcpy(before, m, sizeof before);
    errno = sentinel;
    int out = sentinel;
    if (pthread_getconcurrency() != 0 || errno != sentinel) return 1;
    if (pthread_setconcurrency(val) != expected || errno != sentinel) return 2;
    if (pthread_getconcurrency() != 0 || errno != sentinel) return 3;
    if (pthread_mutex_getprioceiling(m, &out) != EINVAL || out != sentinel || errno != sentinel) return 4;
    if (pthread_mutex_setprioceiling(m, val, &out) != EINVAL || out != sentinel || errno != sentinel) return 5;
    if (memcmp(before, m, sizeof before) != 0) return 6;
    return 0;
}

int main(void) {
    const int edges[] = {INT_MIN, INT_MIN+1, -2, -1, 0, 1, 2, INT_MAX-1, INT_MAX};
    pthread_mutex_t mutex;
    if (pthread_mutex_init(&mutex, NULL)) return 20;
    for (size_t i=0; i < sizeof edges / sizeof edges[0]; ++i)
        if (exercise(&mutex, edges[i], (int)i)) return 21;
    uint32_t gen = UINT32_C(0xab135c78);
    for (unsigned i=0; i<65536; ++i) {
        gen=UINT32_C(1664525)*gen+UINT32_C(1013904223);
        int v=(int)(gen >> 1);
        if (gen & 1u) v=-v;
        const int s=(int)(i >> 1);
        if (exercise(&mutex, v, (i&1u)?s:-s)) return 22;
    }
    if (pthread_mutex_lock(&mutex)) return 23;
    if (exercise(&mutex, 1, EBUSY)) return 24;
    if (pthread_mutex_unlock(&mutex) || pthread_mutex_destroy(&mutex)) return 25;
    puts("65546 pinned pthread disposition rows; errno, output and mutex unchanged");
    return 0;
}
