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
#include <sys/mman.h>
static long call3(long n,long a,long b,long c){
 register long d __asm__("r10")=0,e __asm__("r8")=0,f __asm__("r9")=0; long r;__asm__ volatile("syscall":"=a"(r):"a"(n),"D"(a),"S"(b),"d"(c),"r"(d),"r"(e),"r"(f):"rcx","r11","memory");return r;
}
struct F {uint16_t c;uint8_t t,f;uint32_t k;};
struct P {unsigned short count;const struct F *filter;};
static int sandbox(void){
 const struct F f[]={{0x20,0,0,0},{0x35,0,2,41},{0x35,1,0,56},{0x06,0,0,0x80000000},{0x06,0,0,0x7fff0000}};
 const struct P p={sizeof f/sizeof *f,f};
 return call3(157,38,1,0)||call3(317,1,0,(long)&p);
}

static const char *hosts;
static unsigned opens, asks;
static int previous, pinned, io_error;
static void die(void) { _exit(97); }

int __real_open(const char *, int, ...);
int __wrap_open(const char *p, int flags, ...) {
    if (strcmp(p, "/etc/hosts") || (flags & O_ACCMODE) != O_RDONLY) die();
    ++opens;
    if (io_error) { errno=EIO; return -1; }
    return __real_open(hosts, flags);
}
FILE *__real___fopen_rb_ca(const char *, FILE *, void *, size_t) __attribute__((weak));
FILE *__wrap___fopen_rb_ca(const char *p, FILE *f, void *b, size_t n) {
    if (strcmp(p, "/etc/hosts") || !__real___fopen_rb_ca) die();
    ++opens;
    return __real___fopen_rb_ca(hosts, f, b, n);
}
int __wrap___res_send(const unsigned char *query, int qlen, unsigned char *response, int cap) {
    (void)query; (void)qlen; (void)response; (void)cap;
    if (!pinned) die();
    ++asks;
    return 0; /* Owned synthetic no-answer, never send a packet. */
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
    /* The invalid-width arm must reject before touching the IP. */
    int r = gethostbyaddr_r(mode == 5 ? NULL : ip, mode == 5 ? width - 1 : width,
                            family, &h, buf, cap, &res, &status);
    const int packed = mode != 0 && mode != 5;
    const int failed_old = previous && packed;
    need(errno == 93 && status == (mode == 5 || failed_old ? NO_RECOVERY : 41));
    const int ok = !previous && (mode == 3 || mode == 4);
    need(r == (ok ? 0 : mode == 5 ? EINVAL : failed_old ? EBADMSG : ERANGE) && res == (ok ? &h : NULL));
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

static void preserved_controls(void) {
    struct sockaddr_in sa = { .sin_family = AF_INET };
    const unsigned char ip[4] = {192, 0, 2, 10};
    memcpy(&sa.sin_addr, ip, sizeof ip);
    char dst[32];
    memset(dst, 'x', sizeof dst);
    need(getnameinfo((const struct sockaddr *)&sa, sizeof sa, dst, sizeof dst,
                     NULL, 0, 0) == EAI_FAIL && dst[0] == 'x');
    need(getnameinfo((const struct sockaddr *)&sa, sizeof sa, dst, sizeof dst,
                     NULL, 0, NI_NAMEREQD) == EAI_NONAME && dst[0] == 'x');
    need(getnameinfo((const struct sockaddr *)&sa, sizeof sa, dst, sizeof dst,
                     NULL, 0, NI_NUMERICHOST) == 0 && strcmp(dst, "192.0.2.10") == 0);
    io_error = 1;
    memset(dst, 'x', sizeof dst);
    need(getnameinfo((const struct sockaddr *)&sa, sizeof sa, dst, sizeof dst,
                     NULL, 0, 0) == EAI_SYSTEM && dst[0] == 'x' && errno == EIO);
    char buf[96], spare[1];
    char *initial[] = { spare, NULL };
    struct hostent h = { .h_name=spare, .h_addrtype=-3, .h_length=-5,
                         .h_addr_list=initial, .h_aliases=initial };
    struct hostent *res = &h;
    int status = 41;
    errno = 93;
    need(gethostbyaddr_r(ip, sizeof ip, AF_INET, &h, buf, sizeof buf, &res, &status) == EIO);
    need(res == NULL && errno == EIO && status == NO_RECOVERY &&
         h.h_name == spare && h.h_addrtype == -3 && h.h_length == -5);
}
int main(int argc, char **argv) {
    need(argc == 3);
    hosts = argv[1];
    previous = strcmp(argv[2], "old") == 0;
    pinned = strcmp(argv[2], "ref") == 0;
    need(previous || pinned || strcmp(argv[2], "new") == 0);
    need(!sandbox());
    unsigned char ip4[16] = { 192, 0, 2, 10 };
    unsigned char ip6[16] = { 0x20, 1, 0xd, 0xb8, 0,0,0,0,0,0,0,0,0,0,0,0x21 };
    for (unsigned a = 0; a < 8; ++a)
        for (unsigned m = 0; m < 6; ++m) {
            check(AF_INET, 4, ip4, a, m, "192.0.2.10");
            check(AF_INET6, 16, ip6, a, m, "2001:db8::21");
        }
    if (!pinned) preserved_controls();
    return 0;
}
