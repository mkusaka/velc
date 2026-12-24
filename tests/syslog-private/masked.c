#define _GNU_SOURCE 1
#include <errno.h>
#include <stdarg.h>
#include <stdio.h>
#include <syslog.h>
#include "guard.h"

/* Never allow this program to reach a real daemon or a console. */
static void via_va(int pri,const char *fmt,...) {
    va_list ap;
    va_start(ap,fmt);
    vsyslog(pri,fmt,ap);
    va_end(ap);
}
int main(void) {
    if (!sandbox_transport()) return 89;
    if (setlogmask(0)!=0xff || setlogmask(LOG_MASK(LOG_WARNING))!=0xff) return 1;
    if (setlogmask(0)!=LOG_MASK(LOG_WARNING)) return 2;
    openlog("local-fixture", LOG_ODELAY, LOG_LOCAL2);
    for (int i=0; i<8; ++i) {
        if (i==LOG_WARNING) continue;
        errno=EAGAIN;
        syslog(LOG_LOCAL3|i, "unused %d",i);
        via_va(i, "unused %m");
        if (errno!=EAGAIN) return 3;
    }
    errno=EDOM;
    syslog(1024|LOG_WARNING, "unused invalid priority");
    if(errno!=EDOM || setlogmask(0xff)!=LOG_MASK(LOG_WARNING)) return 4;
    errno=0; closelog();
    if(errno!=EBADF || setlogmask(0)!=0xff) return 5;
    return puts("PASS masked syslog and invalid priority; no transport permitted")<0;
}
