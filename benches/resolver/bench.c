/* Paired timing driver for numeric and hosts-file lookups. */
#define _POSIX_C_SOURCE 200809L
#include <netdb.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

static const struct {
    const char *name, *host;
    int family, flags;
} cases[] = {
    {"ipv4", "192.0.2.1", AF_INET, AI_NUMERICHOST},
    {"ipv4-canon", "192.0.2.1", AF_INET, AI_NUMERICHOST | AI_CANONNAME},
    {"ipv6-canon", "2001:db8::1", AF_INET6, AI_NUMERICHOST | AI_CANONNAME},
    {"hosts-canon", "localhost", AF_INET, AI_CANONNAME},
    {"dual-loopback", NULL, AF_UNSPEC, 0},
};

static void *sleeper(void *unused)
{
    (void)unused;
    for (;;) pause();
}

int main(int argc, char **argv)
{
    size_t c = 0, count = sizeof cases / sizeof *cases;
    if (argc == 1) {
        for (; c < count; c++) puts(cases[c].name);
        return 0;
    }
    if (argc != 5) return 2;
    while (c < count && strcmp(cases[c].name, argv[1])) c++;
    if (c == count) return 2;
    const struct addrinfo hints = {
        .ai_family = cases[c].family,
        .ai_socktype = SOCK_STREAM,
        .ai_flags = cases[c].flags | AI_NUMERICSERV,
    };
    long n = atol(argv[3]);
    int samples = atoi(argv[4]);
    if (n <= 0 || samples <= 0) return 2;
    pthread_t thread;
    if (atoi(argv[2]) == 2 && pthread_create(&thread, NULL, sleeper, NULL)) return 2;
    while (samples--) {
        struct timespec a, b;
        if (clock_gettime(CLOCK_MONOTONIC, &a)) return 2;
        for (long i = 0; i < n; i++) {
            struct addrinfo *out;
            if (getaddrinfo(cases[c].host, "80", &hints, &out) || !out) return 3;
            if (hints.ai_family == AF_UNSPEC ? !out->ai_next : out->ai_family != hints.ai_family) return 3;
            freeaddrinfo(out);
        }
        if (clock_gettime(CLOCK_MONOTONIC, &b)) return 2;
        printf("%.3f\n", ((b.tv_sec - a.tv_sec) * 1e9 + (b.tv_nsec - a.tv_nsec)) / n);
    }
    return 0;
}
