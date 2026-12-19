#define _GNU_SOURCE
#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <unistd.h>
#include <stddef.h>
#include <sys/mman.h>
extern char **environ;
#define CK(x) do {if (!(x)) {const char s[]="environment check failed\n"; (void)write(2,s,sizeof(s)-1);return __LINE__;}}while(0)
static char a[]="A=base";
static char duplicate[]="A=shadow";
static char b[]="B=unchanged";
static char invalid[]="WITHOUT_DELIMITER";
static char *fixture[]={a,b,duplicate,invalid,NULL};
static char borrowed[]="D=first";
static char mark[]="MARK=value";
static char *other[]={mark,NULL};
static char *test_initial[]={NULL};
static volatile int fail_malloc;
static volatile int fail_realloc;
void *__real_malloc(size_t);
void *__real_realloc(void*,size_t);
void *__wrap_malloc(size_t s){
    if(fail_malloc && --fail_malloc==0){errno=ENOMEM; return NULL;}
    return __real_malloc(s);
}
void *__wrap_realloc(void *p,size_t s){
    if(fail_realloc && --fail_realloc==0){errno=ENOMEM; return NULL;}
    return __real_realloc(p,s);
}
static int eq(const char *a1,const char *b1){return a1&&b1&&!strcmp(a1,b1);}
int main(int argc,char **argv){
    CK(argc>0 && argv[0]!=NULL);
    CK(eq(getenv("BOOT_TEST"),"fixture"));
    __asm__ volatile("" : : : "memory");
    environ=fixture;
    CK(eq(getenv("A"),"base"));
    errno=177;
    CK(setenv("A","ignored",0)==0 && !(errno!=177) && environ==fixture && environ[0]==a);
    CK(setenv("A","new",1)==0 && eq(environ[0],"A=new") && environ[1]==b && environ[2]==duplicate);
    CK(unsetenv("A")==0 && !getenv("A") && environ[0]==b && environ[1]==invalid && !environ[2]);
    CK(putenv(borrowed)==0 && eq(getenv("D"),"first") && environ[2]==borrowed && !environ[3]);
    borrowed[2]='F';
    CK(eq(getenv("D"),"First"));
    borrowed[0]='E';
    CK(!getenv("D") && eq(getenv("E"),"First"));
    char rm[]="E";
    CK(putenv(rm)==0 && !getenv("E") && eq(borrowed,"E=First"));
    CK(setenv("NEW","",1)==0 && eq(getenv("NEW"),""));
    errno=0;
    CK(setenv("B=A","bad",1)==-1 && errno==EINVAL);
    errno=0;
    CK(unsetenv("")==-1 && errno==EINVAL);
    errno=0;
    char wrong[]="=x";
    CK(putenv(wrong)==-1 && errno==EINVAL);
    CK(clearenv()==0 && !environ && !getenv("B"));
    CK(clearenv()==0 && !environ);
    CK(setenv("AFTER","clear",1)==0 && eq(getenv("AFTER"),"clear"));
    environ=other;
    CK(!getenv("AFTER") && eq(getenv("MARK"),"value"));
    CK(setenv("AFTER","replace",1)==0 && environ!=other && environ[0]==mark && eq(getenv("AFTER"),"replace"));
    CK(clearenv()==0 && !environ);
    environ=test_initial;
    (void)setenv("INIT","preserved",1);
    char **prior=environ;
    fail_malloc=1;
    errno=0;
    CK(setenv("INIT","failure",1)==-1 && errno==ENOMEM &&
       environ==prior && eq(getenv("INIT"),"preserved"));
    fail_realloc=1;
    errno=0;
    CK(setenv("EXTRA","failure",1)==-1 && errno==ENOMEM &&
       environ==prior && !getenv("EXTRA") && eq(getenv("INIT"),"preserved"));
    fail_realloc=1;
    errno=0;
    char transient[]="EXTRA=caller";
    CK(putenv(transient)==-1 && errno==ENOMEM &&
       environ==prior && !getenv("EXTRA") && eq(transient,"EXTRA=caller"));
    /* A value may alias an old owned entry. The source must remain live
       until copying into the candidate string has finished. */
    CK(setenv("INIT",getenv("INIT")+1,1)==0 && eq(getenv("INIT"),"reserved"));
    CK(clearenv()==0 && !environ);
    const size_t page=4096;
    char *g=mmap(NULL,page*2,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    CK(g!=MAP_FAILED && mprotect(g+page,page,PROT_NONE)==0);
    char *record=g+page-4;
    record[0]='H';record[1]='=';record[2]='q';record[3]=0;
    CK(putenv(record)==0 && eq(getenv("H"),"q"));
    CK(unsetenv("HORIZON")==0 && eq(getenv("H"),"q"));
    CK(unsetenv("H")==0 && getenv("H")==NULL);
    CK(munmap(g,page*2)==0);
    environ=other;
    fail_malloc=1;
    errno=0;
    CK(putenv(transient)==-1 && errno==ENOMEM &&
       environ==other && environ[0]==mark && !environ[1]);
    CK(clearenv()==0 && !environ);
    const char ok[]="environment static comparison passed\n";
    (void)write(1,ok,sizeof(ok)-1);
    return 0;
}
