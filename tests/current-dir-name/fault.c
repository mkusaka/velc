#define _GNU_SOURCE
#include <assert.h>
#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
static int armed,hits;
char *__real_strdup(const char *);
char *__wrap_strdup(const char *s) {
    if(armed) {assert(!strcmp(s,"."));++hits;errno=ENOMEM;return NULL;}
    return __real_strdup(s);
}
int main(void) {
    assert(!setenv("PWD",".",1));armed=1;errno=0;
    char *p=get_current_dir_name();int e=errno;armed=0;
    assert(!p && e==ENOMEM && hits==1);
    p=get_current_dir_name();assert(p && !strcmp(p,"."));free(p);return 0;
}
