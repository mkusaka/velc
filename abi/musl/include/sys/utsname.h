#ifndef VELC_SYS_UTSNAME_H
#define VELC_SYS_UTSNAME_H
#include <features.h>
struct utsname {
    char sysname[65], nodename[65], release[65], version[65], machine[65];
#ifdef _GNU_SOURCE
    char domainname[65];
#else
    char __domainname[65];
#endif
};
__VELC_BEGIN
int uname(struct utsname *);
__VELC_END
#endif
