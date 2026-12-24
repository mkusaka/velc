#define _GNU_SOURCE
#include <unistd.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
extern char **___environ;
#ifndef SINGLE
extern char **__environ, **_environ;
static unsigned same(char ***a, char ***b) {
    char ***volatile x=a;
    return x==b;
}
#endif
int main(int argc,char **argv,char **envp) {
    (void)argc;(void)argv;
    /* Only the gate's generated values are inspected. A split COPY slot is
       recorded as a difference, never dereferenced if it may be stale. */
    unsigned initial=___environ==envp;
#ifndef SINGLE
    printf("cells %u %u %u\n",same(&___environ,&environ),same(&___environ,&__environ),same(&___environ,&_environ));
#endif
    if (!getenv("VELC_ENV_ALIAS") || strcmp(getenv("VELC_ENV_ALIAS"),"owned")) return 51;
    printf("initial %u\n", initial);
    if (setenv("VELC_ENV_EXTRA","two",1)) return 52;
    printf("extra %u live %u\n",!strcmp(getenv("VELC_ENV_EXTRA"),"two"),___environ!=NULL);
    if (unsetenv("VELC_ENV_EXTRA")) return 53;
    printf("removed %u\n",getenv("VELC_ENV_EXTRA")==NULL);
    return 0;
}
