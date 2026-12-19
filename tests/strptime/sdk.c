#ifndef _XOPEN_SOURCE
#define _XOPEN_SOURCE 700
#endif
#include <time.h>
#include <stddef.h>
#include <string.h>
int main(void) {
    typedef char *(*P)(const char *,const char *,struct tm *);
    P parser=strptime;
    const char *input="1991-08-25T19:02:03!";
    struct tm t; memset(&t,0,sizeof(t));
    char *end=parser(input,"%FT%T",&t);
    return !end||*end!='!'||t.tm_year!=91||t.tm_mon!=7||t.tm_mday!=25||
        t.tm_hour!=19||t.tm_min!=2||t.tm_sec!=3;
}
