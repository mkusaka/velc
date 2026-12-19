#define _GNU_SOURCE
#include <arpa/inet.h>
#include <assert.h>
#include <ctype.h>
#include <dirent.h>
#include <errno.h>
#include <inttypes.h>
#include <link.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

/* This translation unit is compiled once per header set without any other
   include directory.  Only the velc headers object links to the velc runtime. */
static int compare(const void *a, const void *b) {
    int i=*(const int *)a, j=*(const int *)b;
    return (i>j) - (i<j);
}
static int image(struct dl_phdr_info *info, size_t bytes, void *arg) {
    int *visits=arg;
    assert(bytes >= sizeof *info && info->dlpi_addr == 0 && info->dlpi_phnum);
    for (size_t i=0;i<info->dlpi_phnum;i++)
        if (info->dlpi_phdr[i].p_type==PT_LOAD) *visits=1;
    return 0;
}
int main(void) {
    int visited=0, values[]={7,2,-5,7,1};
    assert(dl_iterate_phdr(image,&visited)==0 && visited);
    qsort(values,5,sizeof *values,compare);
    assert(values[0]==-5 && values[1]==1 && values[4]==7);
    assert(toupper('a')=='A' && imaxdiv(-17,5).rem==-2);
    pthread_rwlock_t rw=PTHREAD_RWLOCK_INITIALIZER;
    assert(!pthread_rwlock_wrlock(&rw) && !pthread_rwlock_unlock(&rw));
    assert(!pthread_rwlock_destroy(&rw));
    struct stat s;
    assert(!stat(".",&s) && S_ISDIR(s.st_mode));
    DIR *d=opendir(".");
    assert(d && readdir(d) && !closedir(d));
    errno=0;
    assert(read(-1,values,sizeof values)==-1 && errno==EBADF);
    struct in6_addr address;
    char text[INET6_ADDRSTRLEN];
    assert(inet_pton(AF_INET6,"2001:db8::1",&address)==1);
    assert(inet_ntop(AF_INET6,&address,text,sizeof text)==text);
    assert(!strcmp(text,"2001:db8::1"));
    char *out=NULL;
    assert(asprintf(&out,"velc SDK: %s %" PRIdMAX, text,(intmax_t)values[0])>0);
    assert(out && !strcmp(out,"velc SDK: 2001:db8::1 -5"));
    assert(puts(out)>=0);
    free(out);
    return 0;
}
