#define _GNU_SOURCE
#include <errno.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

static const char *formats[]={
 "%a|%A|%b|%B|%h|%p", "%c|%x|%X|%r|%F", "%Ec|%Ex|%EX|%Od|%Oy|%Om",
 "%C|%Y|%y|%G|%g|%U|%W|%V|%u|%w", "%-d/%_m/%0e|%H|%I|%M|%j|%k",
 "%z[%Z]|%s", "%Z", "%s", "extended%+6Y%09Y%+11F", "%t%n%%", "literal%Q",
 "東京:%Y", "", "%", "%E", "%999999999999999999999999Y"
};
static const size_t widths[]={0,1,2,3,5,7,10,17,40,79};
static size_t row;
static void check(int ok){if(!ok){fprintf(stderr,"calendar row %zu failed\n",row);exit(76);}}
static void one(char *limit,size_t cap,const char *fmt,const struct tm *t,locale_t loc){
    unsigned char canary[80];
    memset(canary,0x9b,sizeof canary);
    memcpy(limit-80,canary,80);
    errno=137;
    size_t n=strftime_l(limit-cap,cap,fmt,t,loc);
    int err=errno;
    check(n==0 || n<cap);
    check(!cap || memchr(limit-cap,0,cap));
    check(!memcmp(limit-80,canary,80-cap));
    ++row;
    check(printf("%zu %d ",n,err)>0);
    check(fwrite(limit-80,1,80,stdout)==80);
    check(putchar('\n')!=EOF);
    memcpy(canary,limit-80,80);
    memset(limit-80,0x9b,80);
    errno=137;
    size_t old=strftime(limit-cap,cap,fmt,t);
    int olderr=errno;
    check(n==old && err==olderr && !memcmp(canary,limit-80,80));
}
int main(void){
    const long page=sysconf(_SC_PAGESIZE);
    check(page>=4096);
    char *p=mmap(NULL,page*3,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    check(p!=MAP_FAILED && !mprotect(p+page,page,PROT_READ|PROT_WRITE));
    char *limit=p+2*page;
    const char *names[]={"C","POSIX","C.UTF-8"};
    const char *zones[]={"UTC0","JST-9","EST5EDT,M3.2.0/2,M11.1.0/2","<+0545>-5:45"};
    const time_t ticks[]={-2208988800LL,0,951782400,1710053999,1710054000,1730613599,1730613600,4102444800LL};
    for(unsigned l=0;l<3;l++){
        locale_t loc=newlocale(LC_ALL_MASK,names[l],(locale_t)0);
        locale_t thread=newlocale(LC_ALL_MASK,names[(l+1)%3],(locale_t)0);
        check(loc && thread);
        locale_t old=uselocale(thread);
        for(unsigned z=0;z<4;z++){
            check(!setenv("TZ",zones[z],1));
            tzset();
            for(unsigned k=0;k<sizeof ticks/sizeof *ticks;k++){
                struct tm real;
                check(localtime_r(&ticks[k],&real)!=NULL);
                for(unsigned j=0;j<sizeof formats/sizeof *formats;j++)for(unsigned w=0;w<sizeof widths/sizeof *widths;w++)
                    one(limit,widths[w],formats[j],&real,loc);
                struct tm foreign=real;
                foreign.tm_zone="EXTERNAL";
                for(unsigned w=0;w<sizeof widths/sizeof *widths;w++){
                    one(limit,widths[w],"a%Zb",&foreign,loc);
                    foreign.tm_zone=NULL;
                    one(limit,widths[w],"a%Zb",&foreign,loc);
                    foreign.tm_zone="EXTERNAL";
                }
                foreign.tm_isdst=-1;
                one(limit,79,"%z[%Z]",&foreign,loc);
            }
        }
        check(uselocale(old)==thread);
        freelocale(thread);freelocale(loc);
    }
    check(!munmap(p,page*3));
    check(row==17376);
    return 0;
}
