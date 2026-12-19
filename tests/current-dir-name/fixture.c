#define _GNU_SOURCE
#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

/* A new private cwd for each executable. No access to inherited PWD. */
static unsigned rows;
static void check(const char *pwd,const char *expected,int e) {
    assert((pwd?setenv("PWD",pwd,1):unsetenv("PWD")) == 0);
    errno=73;
    char *s=get_current_dir_name();
    int actual=errno;
    assert(s && !strcmp(s,expected) && actual==e);
    char *env=getenv("PWD");
    assert(s!=env);
    char first=s[0];s[0]=(first=='x'?'X':'x');
    if (pwd) assert(!strcmp(env,pwd));
    free(s);
    printf("logical-or-physical %u errno %d\n",++rows,actual);
}
int main(void) {
    assert(!mkdir("physical",0700) && !mkdir("other",0700));
    assert(!symlink("physical","logical") && !symlink("missing","dangling"));
    int parent=open(".",O_RDONLY|O_DIRECTORY);assert(parent>=0);
    assert(!chdir("physical"));char *physical=getcwd(NULL,0);assert(physical);
    check(NULL,physical,73);check("",physical,73);check(".", ".",73);
    check("../logical","../logical",73);check("../logical/.", "../logical/.",73);
    check("../other",physical,73);check("../dangling",physical,ENOENT);
    check("../missing",physical,ENOENT);check(physical,physical,73);
    assert(!fchdir(parent));assert(!mkdir("removed",0700) && !chdir("removed"));
    assert(!rmdir("../removed") && !unsetenv("PWD"));errno=0;
    char *s=get_current_dir_name();assert(!s && errno==ENOENT);
    puts("unlinked physical cwd ENOENT");
    assert(!fchdir(parent));close(parent);free(physical);
    return 0;
}
