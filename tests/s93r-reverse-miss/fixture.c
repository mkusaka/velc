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
/* There are no sockets, so no name server can be asked. A process that still
   tries to send is killed. */
static int sandbox(void){
#define KILL(nr) {0x15,0,1,nr},{0x06,0,0,0x80000000}
 const struct F f[]={{0x20,0,0,0},{0x15,0,1,SYS_socket},{0x06,0,0,0x00050000|EACCES},KILL(SYS_connect),KILL(SYS_sendto),
  KILL(SYS_sendmsg),KILL(SYS_sendmmsg),KILL(SYS_bind),{0x06,0,0,0x7fff0000}};
 const struct P p={sizeof f/sizeof *f,f};
 return syscall(SYS_prctl,38,1,0,0,0)||syscall(SYS_seccomp,1,0,&p);
}

static const char *hosts;
static unsigned opens, asks;
static int pinned, io_error;
static void die(void) { _exit(97); }

/* velc reads the files without a stream, so its private open goes to the fixture. */
int __real___velc_open_plain(const char *, int, unsigned) __attribute__((weak));
int __wrap___velc_open_plain(const char *p, int flags, unsigned mode) {
    if (!strcmp(p, "/etc/resolv.conf")) { errno=ENOENT; return -1; }
    if (strcmp(p, "/etc/hosts") || flags != O_CLOEXEC || !__real___velc_open_plain) die();
    ++opens;
    if (io_error) { errno=EIO; return -1; }
    return __real___velc_open_plain(hosts, flags, mode);
}
FILE *__real___fopen_rb_ca(const char *, FILE *, void *, size_t) __attribute__((weak));
FILE *__wrap___fopen_rb_ca(const char *p, FILE *f, void *b, size_t n) {
    if (strcmp(p, "/etc/hosts") || !__real___fopen_rb_ca) die();
    ++opens;
    if (io_error) { errno=EIO; return NULL; }
    return __real___fopen_rb_ca(hosts, f, b, n);
}
int __wrap___res_send(const unsigned char *query, int qlen, unsigned char *response, int cap) {
    (void)query; (void)qlen; (void)response; (void)cap;
    if (!pinned) die();
    ++asks;
    errno = EACCES; /* What the refused socket leaves behind in the candidate. */
    return -1;
}

#define need(ok) do { if (!(ok)) { fprintf(stderr,"fixture line %d errno %d\n",__LINE__,errno); die(); } } while(0)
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
    unsigned before = opens, before_asks = asks;
    errno = 93;
    const int packed = mode != 0 && mode != 5;
    /* The invalid-width arm must reject before touching the IP. */
    int r = gethostbyaddr_r(mode == 5 ? NULL : ip, mode == 5 ? width - 1 : width,
                            family, &h, buf, cap, &res, &status);
    need(errno == (packed ? EACCES : 93) && status == (mode == 5 ? NO_RECOVERY : 41));
    const int ok = mode == 3 || mode == 4;
    need(r == (ok ? 0 : mode == 5 ? EINVAL : ERANGE) && res == (ok ? &h : NULL));
    need(opens - before == (unsigned)packed);
    need(asks - before_asks == (unsigned)(pinned && packed));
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

/* Without an answer the address itself is the name, unless a name is
   required. An unreadable hosts file is no different from an empty one. */
static void controls(void) {
    struct sockaddr_in sa = { .sin_family = AF_INET };
    const unsigned char ip[4] = {192, 0, 2, 10};
    memcpy(&sa.sin_addr, ip, sizeof ip);
    const struct sockaddr *peer = (const struct sockaddr *)&sa;
    for (io_error = 0; io_error < 2; ++io_error) {
        char dst[32];
        need(getnameinfo(peer, sizeof sa, dst, sizeof dst, NULL, 0, 0) == 0 &&
             strcmp(dst, "192.0.2.10") == 0);
        memset(dst, 'x', sizeof dst);
        need(getnameinfo(peer, sizeof sa, dst, sizeof dst, NULL, 0, NI_NAMEREQD) == EAI_NONAME &&
             dst[0] == 'x');
        need(getnameinfo(peer, sizeof sa, dst, sizeof dst, NULL, 0, NI_NUMERICHOST) == 0 &&
             strcmp(dst, "192.0.2.10") == 0);
        _Alignas(8) char buf[96];
        struct hostent h, *res = NULL;
        int status = 41;
        need(gethostbyaddr_r(ip, sizeof ip, AF_INET, &h, buf, sizeof buf, &res, &status) == 0);
        need(res == &h && status == 41 && strcmp(h.h_name, "192.0.2.10") == 0);
    }
}
int main(int argc, char **argv) {
    need(argc == 3);
    hosts = argv[1];
    pinned = strcmp(argv[2], "ref") == 0;
    need(pinned || strcmp(argv[2], "new") == 0);
    need(!sandbox());
    unsigned char ip4[16] = { 192, 0, 2, 10 };
    unsigned char ip6[16] = { 0x20, 1, 0xd, 0xb8, 0,0,0,0,0,0,0,0,0,0,0,0x21 };
    for (unsigned a = 0; a < 8; ++a)
        for (unsigned m = 0; m < 6; ++m) {
            check(AF_INET, 4, ip4, a, m, "192.0.2.10");
            check(AF_INET6, 16, ip6, a, m, "2001:db8::21");
        }
    controls();
    return 0;
}
