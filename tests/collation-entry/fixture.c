#define _GNU_SOURCE
#include <errno.h>
#include <locale.h>
#include <sched.h>
#include <spawn.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <sys/sysinfo.h>
#include <wchar.h>
typedef void (*entry)(void);
#define PAIR(a,b) {(entry)(a),(entry)(b)}
static entry volatile pairs[][2] = {
 PAIR(memcpy,memmove),PAIR(getenv,secure_getenv),PAIR(get_nprocs,get_nprocs_conf),
 PAIR(posix_spawnattr_getschedparam,posix_spawnattr_getschedpolicy),
 PAIR(posix_spawnattr_getschedparam,posix_spawnattr_setschedparam),
 PAIR(posix_spawnattr_getschedpolicy,posix_spawnattr_setschedparam),
 PAIR(strcmp,strcoll),PAIR(wcscmp,wcscoll)
};
static const wchar_t edge[]={0,1,-1,2,-2,32,127,128,255,0x10ffff,0x7fffffff,(-2147483647-1)};
int main(void){
 for(unsigned i=0;i<sizeof pairs/sizeof *pairs;i++) if(pairs[i][0]==pairs[i][1])return 2;
 if(setenv("VELC_SYNTHETIC_CASE","owned",1)||!getenv("VELC_SYNTHETIC_CASE")||getenv("VELC_SYNTHETIC_CASE")!=secure_getenv("VELC_SYNTHETIC_CASE"))return 3;
 if(get_nprocs()<1||get_nprocs_conf()<1)return 4;
 posix_spawnattr_t a; struct sched_param param;memset(&param,0,sizeof param);param.sched_priority=18;int policy=72;
 if(posix_spawnattr_init(&a)||posix_spawnattr_getschedparam(&a,&param)!=ENOSYS||param.sched_priority!=18||
    posix_spawnattr_getschedpolicy(&a,&policy)!=ENOSYS||policy!=72||
    posix_spawnattr_setschedparam(&a,&param)!=ENOSYS||posix_spawnattr_destroy(&a))return 5;
 uint64_t n=0;
 for(unsigned k=0;k<3;k++){
   const char *name=(const char*[]){"C","POSIX","C.UTF-8"}[k];locale_t l=newlocale(LC_ALL_MASK,name,0);
   if(!l || !setlocale(LC_ALL,name))return 6;
   for(unsigned i=0;i<sizeof edge/sizeof *edge;i++)for(unsigned j=0;j<sizeof edge/sizeof *edge;j++)for(unsigned p=0;p<12;p++){
     wchar_t x[14],y[14];for(unsigned z=0;z<p;z++)x[z]=y[z]=edge[1+(z%(sizeof edge/sizeof *edge-1))];
     x[p]=edge[i];y[p]=edge[j];x[p+1]=y[p+1]=0;
     int r=(edge[i]>edge[j])-(edge[i]<edge[j]);
     if(wcscmp(x,y)!=r || wcscoll(x,y)!=r || wcscoll_l(x,y,l)!=r)return 7;
     for(size_t limit=0;limit<p+3;limit++){if(wcsncmp(x,y,limit)!=(p<limit?r:0))return 8;n++;}
   }
   freelocale(l);
 }
 printf("eight distinct ABI pairs, unique wchar first difference: %llu bounded comparisons\n",(unsigned long long)n);return 0;
}
