#define _GNU_SOURCE 1
#include <pwd.h>
#include <grp.h>
#include <stdio.h>
#include <stdint.h>
#include <errno.h>
#include <locale.h>
#include <string.h>
#include <stdlib.h>

static struct passwd pw={"name","synthetic",UINT32_MAX,0,"\xc3\xa9","a:b","x\ny"};
static char *members[]={"\xc3\xa9","","literal:inside",NULL};
static struct group gr={"team",NULL,2147483649u,members};
static ssize_t write_fault(void *cookie,const char *p,size_t n){
    (void)p;
    if(!n)return 0;
    return *(int *)cookie ? (errno=ENOSPC,-1):(ssize_t)n;
}
static int one(int mode,int kind){
    int deny=1;
    char store[256];
    FILE *f=fopencookie(&deny,"w",(cookie_io_functions_t){.write=write_fault});
    if(!f||setvbuf(f,mode==_IONBF ? NULL:store,mode,sizeof store))return 1;
    errno=0;
    int r=kind ? putgrent(&gr,f):putpwent(&pw,f);
    if(mode==_IONBF){if(r!=-1||errno!=ENOSPC||!ferror(f))return 2;}
    else {if(r||ferror(f)||fflush(f)!=EOF||errno!=ENOSPC||!ferror(f))return 3;}
    printf("synthetic fault mode=%d group=%d status=%d err=%d\n",mode,kind,r,errno);
    deny=0;
    return fclose(f)!=0;
}
int main(void){
    if(!setlocale(LC_ALL,"C.UTF-8"))return 4;
    char *bytes=NULL;size_t n=0;
    FILE *f=open_memstream(&bytes,&n);
    if(!f||putpwent(&pw,f)||putgrent(&gr,f))return 5;
    struct group empty={"empty","",0,NULL};
    if(putgrent(&empty,f))return 6;
    pw.pw_shell=NULL;
    if(putpwent(&pw,f)||fclose(f))return 7;
    if(fwrite(bytes,1,n,stdout)!=n)return 8;
    free(bytes);
    for(int k=0;k<2;k++)if(one(_IONBF,k)||one(_IOFBF,k))return 9;
    return 0;
}
