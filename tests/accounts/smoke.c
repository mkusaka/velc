#define _GNU_SOURCE
#include <errno.h>
#include <grp.h>
#include <pwd.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
_Static_assert(sizeof(struct passwd)==48 && sizeof(struct group)==32,"native ABI");
extern FILE *__real_fopen(const char *,const char *);
FILE *__wrap_fopen(const char *p,const char *m) {
 if (!strcmp(p,"/etc/passwd")) return __real_fopen("synthetic-passwd",m);
 if (!strcmp(p,"/etc/group")) return __real_fopen("synthetic-group",m);
 _exit(219);
}
FILE *__wrap___nscd_query(int32_t req,const char *key,int32_t *out,size_t size,int *swap) {
 (void)req;(void)key;memset(out,0,size);*swap=0;
 return __real_fopen("synthetic-empty","r");
}
extern void *__real_realloc(void *,size_t);
static int fault, attempted;
void *__wrap_realloc(void *p,size_t n) {
 if (fault) {++attempted;errno=ENOMEM;return 0;}
 return __real_realloc(p,n);
}
#define C(x,n) do{if(!(x))return n;}while(0)
int main(void) {
 struct passwd *p=getpwnam("velc-alpha");
 C(p && p->pw_uid==30001 && p->pw_gid==4321 && !strcmp(p->pw_dir,"/none/alpha"),101);
 p=getpwuid(0xffffffffu); C(p && !strcmp(p->pw_name,"velc-max"),102);
 p=getpwuid(1); C(p && !strcmp(p->pw_name,"velc-wrap"),103);
 errno=0;C(!getpwnam("not present") && errno==0,104);
 struct group *g=getgrnam("velc-users");
 C(g && g->gr_gid==4321 && !strcmp(g->gr_mem[0],"velc-alpha") &&
   !strcmp(g->gr_mem[1],",velc-beta") && !g->gr_mem[2],105);
 g=getgrgid(4322);C(g && !strcmp(g->gr_name,"velc-other"),106);
 g=getgrgid(4323);C(g && !g->gr_mem[0],107);
 gid_t list[4]={0};int n=2;
 C(getgrouplist("velc-alpha",4321,list,&n)==-1 && n==3 && list[0]==4321 && list[1]==4321,108);
 n=4;C(getgrouplist("velc-alpha",4321,list,&n)==3 && n==3 && list[2]==4322,109);
 n=0;C(getgrouplist("velc-beta",9,0,&n)==-1 && n==1,110);
 C(getgroups(0,0)>=0 && getgroups(-1,0)==-1 && errno==EINVAL,111);
 char login[24]="unchanged";
 C(unsetenv("LOGNAME")==0 && getlogin_r(login,sizeof(login))==ENXIO,112);
 C(setenv("LOGNAME","velc-login",1)==0 && getlogin_r(login,3)==ERANGE && !strcmp(login,"unchanged"),113);
 C(getlogin_r(login,sizeof(login))==0 && !strcmp(login,"velc-login"),114);
 struct passwd pw,*pr=&pw;
 struct group gr,*grr=&gr;
 _Alignas(16) char storage[2048];
 char *unaligned=storage+1;
 memset(storage,0x63,sizeof(storage));
 C(getpwnam_r("velc-alpha",&pw,unaligned,1,&pr)==ERANGE && !pr && errno==ERANGE && storage[1]==0x63,115);
 C(getpwuid_r(30001,&pw,unaligned,2047,&pr)==0 && pr==&pw && pw.pw_name==unaligned && !strcmp(pw.pw_dir,"/none/alpha"),116);
 C(getpwnam_r("absent",&pw,unaligned,2047,&pr)==0 && !pr,117);
 C(getgrnam_r("velc-users",&gr,unaligned,1,&grr)==ERANGE && !grr && errno==ERANGE,118);
 C(getgrgid_r(4321,&gr,unaligned,2047,&grr)==0 && grr==&gr && (uintptr_t)gr.gr_mem%16==0 &&
  !strcmp(gr.gr_mem[1],",velc-beta") && !gr.gr_mem[2],119);
 C(getgrnam_r("velc-empty",&gr,unaligned,2047,&grr)==0 && grr==&gr && !gr.gr_mem[0],120);
 C(getpwnam_r(pw.pw_name,&pw,unaligned,2047,&pr)==0 && pr==&pw && !strcmp(pw.pw_name,"velc-alpha"),121);
 p=getpwnam("velc-alpha");
 C(p && getpwnam(p->pw_name) && !strcmp(p->pw_name,"velc-alpha"),122);
 fault=1;
 pr=&pw;
 C(getpwnam_r("velc-alpha",&pw,unaligned,2047,&pr)==ENOMEM && !pr && errno==ENOMEM && attempted>0,123);
 fault=0;
 C(getpwnam_r("velc-alpha",&pw,unaligned,2047,&pr)==0 && pr==&pw,124);
 return 50;
}
