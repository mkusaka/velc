#define _GNU_SOURCE
#include <unistd.h>
#include <stdint.h>
#include <errno.h>
#include <stdio.h>

#define CHECK(c) do { if (!(c)) return __LINE__; } while (0)
#define QUERY(id, type, get_real, get_effective) do {                          \
    struct { uint32_t pre; type r, e, s; uint32_t post; } a = {                \
        UINT32_C(0x15263748), (type)-1, (type)-1, (type)-1,                    \
        UINT32_C(0xa8b9c0d1) };                                              \
    errno=ERANGE;                                                            \
    CHECK(id(&a.r, &a.e, &a.s)==0 && errno==ERANGE);                            \
    CHECK(a.r==get_real() && a.e==get_effective());                              \
    type b=(type)-1, c=(type)-1, d=(type)-1;                                   \
    errno=EDOM;                                                              \
    CHECK(id(&b, &c, &d)==0 && errno==EDOM && b==a.r && c==a.e && d==a.s);      \
    CHECK(id(&b, &b, &b)==0 && b==a.s && errno==EDOM);                           \
    c=(type)-1; d=(type)-1;                                                   \
    errno=0;                                                                 \
    CHECK(id(NULL, &c, &d)==-1 && errno==EFAULT && c==(type)-1 && d==(type)-1);  \
    b=(type)-1;                                                              \
    CHECK(id(&b, &c, NULL)==-1 && errno==EFAULT && b==a.r && c==a.e);           \
    CHECK(a.pre==UINT32_C(0x15263748) && a.post==UINT32_C(0xa8b9c0d1));         \
} while (0)

int main(void)
{
    _Static_assert(sizeof(gid_t)==4 && sizeof(uid_t)==4, "Linux LP64 ID ABI");
    QUERY(getresuid, uid_t, getuid, geteuid);
    QUERY(getresgid, gid_t, getgid, getegid);
    puts("native credential snapshot size, alias, errno and canaries passed");
    return 0;
}
