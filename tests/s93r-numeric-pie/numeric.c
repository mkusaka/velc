#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <netdb.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

#define REQUIRE(x) do { if (!(x)) { fprintf(stderr, "numeric hostent line %d\n", __LINE__); _Exit(94); } } while (0)
struct test_filter { uint16_t code; uint8_t jt, jf; uint32_t value; };
struct test_prog { unsigned short len; const struct test_filter *filter; };
#define REJECT(n) {0x15, 0, 1, n}, {0x06, 0, 0, 0x80000000}
static int deny_io(void)
{
    const struct test_filter f[] = {
        {0x20, 0, 0, 0},
        REJECT(SYS_open), REJECT(SYS_openat), REJECT(SYS_openat2),
        REJECT(SYS_socket), REJECT(SYS_socketpair), REJECT(SYS_connect),
        REJECT(SYS_sendto), REJECT(SYS_sendmsg), REJECT(SYS_sendmmsg),
        REJECT(SYS_recvfrom), REJECT(SYS_recvmsg), REJECT(SYS_recvmmsg),
        {0x06, 0, 0, 0x7fff0000}
    };
    const struct test_prog p = { sizeof f / sizeof f[0], f };
    return syscall(SYS_prctl, 38, 1, 0, 0, 0) == 0 && syscall(SYS_seccomp, 1, 0, &p) == 0;
}
static void owner(void *fun, const char *ref)
{
    struct stat a, b;
    Dl_info i;
    REQUIRE(dladdr(fun, &i) != 0 && i.dli_fname && i.dli_fbase);
    REQUIRE(stat(i.dli_fname, &a) == 0 && stat(ref, &b) == 0);
    REQUIRE(a.st_dev == b.st_dev && a.st_ino == b.st_ino);
}
struct example {
    const char *name;
    int family;
    unsigned width;
    int plain;
    unsigned char address[16];
};
static const struct example cases[] = {
    { "127.0.0.1", AF_INET, 4, 1, {127, 0, 0, 1} },
    { "0x7f.1", AF_INET, 4, 0, {127, 0, 0, 1} },
    { "::1", AF_INET6, 16, 0, {[15] = 1} },
    { "2001:db8::3", AF_INET6, 16, 0, {0x20, 1, 0x0d, 0xb8, [15] = 3} },
};
int main(int argc, char **argv)
{
    if (argc != 3 || !deny_io()) return 77;
    if (strcmp(argv[2], "guard") == 0) {
        (void)syscall(SYS_openat, AT_FDCWD, argv[1], O_RDONLY, 0);
        return 95; /* Reached only if the guard did not stop this call. */
    }
    const int pinned = strcmp(argv[2], "ref") == 0;
    REQUIRE(pinned || strcmp(argv[2], "candidate") == 0);
    owner((void *)gethostbyname_r, argv[1]);
    owner((void *)gethostbyname2_r, argv[1]);
    unsigned rows = 0;
    for (unsigned k = 0; k < sizeof cases / sizeof cases[0]; ++k) {
        const struct example *e = &cases[k];
        for (unsigned a = 0; a < 8; ++a) {
            for (unsigned d = 0; d < 3; ++d) {
                _Alignas(8) unsigned char actual[192], want[192];
                memset(actual, 0xa5, sizeof actual);
                memset(want, 0xa5, sizeof want);
                char *p = (char *)actual + 8 + a;
                size_t pad = (8 - a) % 8;
                size_t n = strlen(e->name) + 1;
                size_t need = pad + 32 + 2 * (8 + e->width) + 2 * n;
                size_t capacity = need - 1 + d;
                char spare[1];
                char *initial[] = { spare, NULL };
                struct hostent h = { spare, initial, -1, -1, initial }, *result = &h;
                int he = 78;
                errno = 54;
                int code = e->plain
                    ? gethostbyname_r(e->name, &h, p, capacity, &result, &he)
                    : gethostbyname2_r(e->name, e->family, &h, p, capacity, &result, &he);
                const int want_errno = k == 2 && pinned ? EINVAL : 54;
                if (errno != want_errno) fprintf(stderr, "case=%u align=%u delta=%u errno=%d expected=%d\n", k, a, d, errno, want_errno);
                REQUIRE(h.h_addrtype == e->family && h.h_length == (int)e->width && he == 78 && errno == want_errno);
                if (d == 0) {
                    REQUIRE(code == ERANGE && result == NULL && h.h_name == spare &&
                            h.h_aliases == initial && h.h_addr_list == initial);
                } else {
                    REQUIRE(code == 0 && result == &h);
                    size_t aliases = 8 + a + pad;
                    size_t list = aliases + 24, value = list + 16, name = value + e->width;
                    char *namep = (char *)actual + name, *addrp = (char *)actual + value;
                    REQUIRE(h.h_name == namep && (void *)h.h_aliases == actual + aliases &&
                            (void *)h.h_addr_list == actual + list);
                    char *a_slots[3] = { namep, NULL, NULL };
                    char *p_slots[2] = { addrp, NULL };
                    memcpy(want + aliases, a_slots, sizeof a_slots);
                    memcpy(want + list, p_slots, sizeof p_slots);
                    memcpy(want + value, e->address, e->width);
                    memcpy(want + name, e->name, n);
                }
                REQUIRE(memcmp(actual, want, sizeof actual) == 0);
                ++rows;
            }
        }
    }
    REQUIRE(rows == 96);
    puts("PASS numeric public forward hostent: 96 no-I/O owned PIE cases, exact capacity and redzones");
    return 0;
}
