/* All inputs synthetic; actual legacy-reference interoperability only. */
#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <stdint.h>
#include <sys/mman.h>
#include <unistd.h>

extern char *__crypt_md5(const char *, const char *, char *);

static unsigned ordinal;
static int trial(const char *key, const char *setting, int accepted, const char *known) {
    struct { unsigned char before[16]; char out[64]; unsigned char after[16]; } record;
    memset(&record, 0xa5, sizeof(record));
    errno = 91;
    char *p = __crypt_md5(key, setting, record.out);
    if (errno != 91 || (p == record.out) != accepted || (!accepted && strcmp(p, "*"))) return 1;
    if (known && strcmp(p, known)) return 2;
    unsigned n = accepted ? strlen(p)+1 : 0;
    if (n > 35) return 3;
    for (unsigned k=n; k<sizeof(record.out); ++k)
      if ((unsigned char)record.out[k] != 0xa5) return 4;
    for (unsigned k=0; k<sizeof(record.before); ++k)
      if (record.before[k]!=0xa5 || record.after[k]!=0xa5) return 5;
    printf("%u %d %u %d ", ordinal++, accepted, n, errno);
    for (unsigned k=0; k<sizeof(record.out); ++k) printf("%02x",(unsigned char)record.out[k]);
    putchar('\n');
    return 0;
}

int main(void) {
    static const char self[] = "Xy01@#\x01\x02\x80\x7f\xff\r\n\x81\t !";
    if(trial(self, "$1$abcd0123$", 1, "$1$abcd0123$9Qcg8DyviekV3tDGMZynJ1")) return 10;
    const char *settings[] = {"$1$", "$1$a", "$1$abcd0123", "$1$abcd0123more", "$1$$", "$1$abc$tail",
                              "$1$:\n\x80Z$", "", "$", "$1", "$5$a", "one"};
    char key[30100];
    for (unsigned n = 0; n <= 128; ++n) {
        memset(key, 'a', n);
        key[n]=0;
        for (unsigned i=0; i<sizeof(settings)/sizeof(*settings); ++i)
            if(trial(key,settings[i],i<7,0)) return 11;
    }
    memset(key, 'a', 30001);
    key[30001]=0;
    if (trial(key,"$1$abc$",0,0)) return 12;
    key[30000]=0;
    if (trial(key,"$1$abc$",1,0)) return 13;
    long page=sysconf(_SC_PAGESIZE);
    if(page<4096) return 14;
    char *p=mmap(0,(size_t)page*2,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(p==MAP_FAILED || mprotect(p+page,(size_t)page,PROT_NONE)) return 15;
    static const char *edge[]={"","$","$1","$1$","$1$abcdefgh","$1$abcdefgh$"};
    for(unsigned i=0;i<sizeof(edge)/sizeof(*edge);i++){
        size_t z=strlen(edge[i])+1;
        char *c=p+page-z;
        memcpy(c,edge[i],z);
        if(trial("Q",c,i>=3,0)||trial(c,"$1$Z",1,0)) return 16;
    }
    if(munmap(p,(size_t)page*2))return 17;
    return ferror(stdout)!=0;
}
