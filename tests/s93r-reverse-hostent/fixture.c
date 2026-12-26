#define _GNU_SOURCE
#include <netdb.h>
#include <sys/socket.h>
#include <arpa/inet.h>
#include <unistd.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <errno.h>
#include <fcntl.h>
#include <sys/syscall.h>
struct F {uint16_t c;uint8_t t,f;uint32_t k;};
struct P {unsigned short count;const struct F *filter;};
/* A lookup that the hosts file answers opens no socket. Nothing else that could reach a network survives. */
static int sandbox(void){
#define KILL(nr) {0x15,0,1,nr},{0x06,0,0,0x80000000}
 const struct F f[]={{0x20,0,0,0},KILL(SYS_socket),KILL(SYS_connect),KILL(SYS_sendto),
  KILL(SYS_sendmsg),KILL(SYS_sendmmsg),KILL(SYS_bind),{0x06,0,0,0x7fff0000}};
 const struct P p={sizeof f/sizeof *f,f};
 return syscall(SYS_prctl,38,1,0,0,0)||syscall(SYS_seccomp,1,0,&p);
}

static const char *hosts;
static unsigned opens;
static void die(void) { _exit(97); }

/* velc reads the file without a stream, so its private open goes to the fixture. */
int __real___velc_open_plain(const char *, int, unsigned) __attribute__((weak));
int __wrap___velc_open_plain(const char *p, int flags, unsigned mode) {
    if (strcmp(p, "/etc/hosts") || flags != O_CLOEXEC || !__real___velc_open_plain) die();
    ++opens;
    return __real___velc_open_plain(hosts, flags, mode);
}
FILE *__real___fopen_rb_ca(const char *, FILE *, void *, size_t) __attribute__((weak));
FILE *__wrap___fopen_rb_ca(const char *p, FILE *f, void *b, size_t n) {
    if (strcmp(p, "/etc/hosts") || !__real___fopen_rb_ca) die();
    ++opens;
    return __real___fopen_rb_ca(hosts, f, b, n);
}
int __wrap___res_send(const unsigned char *query, int qlen, unsigned char *response, int cap) {
    (void)query; (void)qlen; (void)response; (void)cap;
    die();
    return -1;
}

static void need(int ok) { if (!ok) die(); }
static void check(int family, unsigned width, const unsigned char ip[16],
                  unsigned align, unsigned mode, const char *expected) {
    _Alignas(8) unsigned char storage[320]; memset(storage, 0xa5, sizeof storage);
    char *buf = (char *)storage + 8 + align;
    const size_t pad = (8u - align) % 8u;
    const size_t nr = strlen(expected);
    const size_t name = pad + 32 + width;
    const size_t caps[] = { name, name + 1, name + nr, name + nr + 1, name + nr + 2, name + nr + 2 };
    const size_t cap = caps[mode];
    char spare[4];
    char *initial[] = { spare, NULL };
    struct hostent h = { .h_name=spare, .h_addrtype=-3, .h_length=-5,
                        .h_addr_list=initial, .h_aliases=initial };
    struct hostent *res = &h;
    int status = 41;
    unsigned before = opens;
    errno = 93;
    /* The invalid-width arm must reject before touching the IP. */
    int r = gethostbyaddr_r(mode == 5 ? NULL : ip, mode == 5 ? width - 1 : width,
                            family, &h, buf, cap, &res, &status);
    need(errno == 93 && status == (mode == 5 ? NO_RECOVERY : 41));
    const int ok = mode == 3 || mode == 4;
    need(r == (ok ? 0 : mode == 5 ? EINVAL : ERANGE) && res == (ok ? &h : NULL));
    const int packed = mode != 0 && mode != 5;
    need(opens - before == (unsigned)packed);
    if (packed) {
        need((char *)h.h_addr_list == buf + pad && (char *)h.h_aliases == buf + pad + 16);
        need(h.h_addr_list[0] == buf + pad + 32 && h.h_addr_list[1] == NULL);
        need(h.h_aliases[0] == buf + name && h.h_aliases[1] == NULL);
        need(memcmp(h.h_addr_list[0], ip, width) == 0);
    } else need(h.h_addr_list == initial && h.h_aliases == initial);
    if (ok) {
        need(h.h_name == buf + name && strcmp(h.h_name, expected) == 0 &&
             h.h_addrtype == family && h.h_length == (int)width);
    } else need(h.h_name == spare && h.h_addrtype == -3 && h.h_length == -5);
    for (size_t i = 0; i < 8 + align + (packed ? pad : cap); ++i) need(storage[i] == 0xa5);
    if (packed && !ok) for (size_t i = name; i < cap; ++i) need((unsigned char)buf[i] == 0xa5);
    for (size_t i = 8 + align + cap; i < sizeof storage; ++i) need(storage[i] == 0xa5);
    printf("%d %u %u %d %d %d %s\n", family, align, mode, r, status, packed, ok ? h.h_name : "-");
}

int main(int argc, char **argv) {
    need(argc == 2);
    hosts = argv[1];
    need(!sandbox());
    unsigned char ip4[16] = { 192, 0, 2, 10 };
    unsigned char ip6[16] = { 0x20, 1, 0xd, 0xb8, 0,0,0,0,0,0,0,0,0,0,0,0x21 };
    for (unsigned a = 0; a < 8; ++a)
        for (unsigned m = 0; m < 6; ++m) {
            check(AF_INET, 4, ip4, a, m, "v4-owned");
            check(AF_INET6, 16, ip6, a, m, "v6-owned");
        }
    return 0;
}
