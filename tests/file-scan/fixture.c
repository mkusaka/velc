#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdarg.h>
#include <string.h>
#include <unistd.h>
#include <errno.h>
#include <inttypes.h>
#ifdef OWNER
#include <dlfcn.h>
#include <sys/stat.h>
static int owned(const void *p,const char *file){
 Dl_info d;struct stat a,b;
 return dladdr(p,&d)&&!stat(d.dli_fname,&a)&&!stat(file,&b)&&a.st_dev==b.st_dev&&a.st_ino==b.st_ino;
}
#endif
static void ck(int p,int n){if(!p){fprintf(stderr,"assert %d errno %d\n",n,errno);exit(n);}}
static int call(FILE*f,const char*fmt,...){va_list ap;va_start(ap,fmt);int r=vfscanf(f,fmt,ap);va_end(ap);return r;}
static int std_in(const char*fmt,...){va_list ap;va_start(ap,fmt);int r=vscanf(fmt,ap);va_end(ap);return r;}
static void row(const char*msg,int n,int count,FILE*f){int e=errno;int o=feof(f);long p=ftell(f);printf("%s: %d %d %d %d %ld\n",msg,n,count,e,o,p);}
static FILE *buffer(char *s){return fmemopen(s,strlen(s),"r");}
int main(int argc,char **argv){
#ifdef OWNER
 ck(argc==2&&owned((void*)fscanf,argv[1])&&owned((void*)vfscanf,argv[1])&&owned((void*)scanf,argv[1])&&owned((void*)vscanf,argv[1]),33);
#else
 (void)argv;
#endif
 char str[]=" hello-123 0x2f 071,][!";
 FILE*f=buffer(str);ck(!!f,34);
 char name[10]={0},tail[4]={0};int n=-1;unsigned int x=99,i=99;long l=99;
 errno=0;int nread=fscanf(f," %5[a-z]%ld%x%3i,%2[][]%n",name,&l,&x,&i,tail,&n);
 row("fields",nread,n,f);printf("%s %ld %u %u [%s] %c\n",name,l,x,i,tail,fgetc(f));fclose(f);
 char bad[]="0xx";
 f=buffer(bad);ck(!!f,35);n=-1;x=99;errno=0;nread=call(f,"%x%n",&x,&n);row("prefix",nread,n,f);printf("%u %c\n",x,fgetc(f));fclose(f);
 char signs[]="-x";
 f=buffer(signs);ck(!!f,54);int z=99;n=-1;errno=0;nread=call(f,"%d%n",&z,&n);row("sign",nread,n,f);printf("%d %c\n",z,fgetc(f));fclose(f);
 char digits[]="18446744073709551616 -1";
 f=buffer(digits);ck(!!f,36);unsigned long long big=0,neg=1;n=-1;errno=0;nread=fscanf(f,"%llu%llu%n",&big,&neg,&n);
 row("overflow",nread,n,f);printf("%llu %llu\n",big,neg);fclose(f);
 char incomplete[]="xy";
 f=buffer(incomplete);ck(!!f,37);memset(name,'!',sizeof name);errno=0;nread=fscanf(f,"%3c",name);
 row("partial-c",nread,n,f);printf("%c%c%c\n",name[0],name[1],name[2]);fclose(f);
 char empty[1]={0};f=fmemopen(empty,0,"r");ck(!!f,38);
 n=-1;errno=0;nread=fscanf(f,"%n%d",&n,&z);row("eof",nread,n,f);fclose(f);
 char raw[]={'q',0,'R'};f=fmemopen(raw,sizeof raw,"r");ck(!!f,39);
 memset(name,'!',sizeof name);errno=0;nread=fscanf(f,"%3c",name);row("embedded-NUL",nread,n,f);
 printf("%02x,%02x,%02x,%02x\n",(unsigned char)name[0],(unsigned char)name[1],(unsigned char)name[2],(unsigned char)name[3]);fclose(f);
 char arrow[]="     %1234!";
 f=buffer(arrow);ck(!!f,40);
 n=-1;errno=0;nread=call(f,"%%%*2d%d%n",&z,&n);row("suppression",nread,n,f);printf("%d:%c\n",z,fgetc(f));fclose(f);
 int p[2];ck(!pipe(p),41);ck(write(p[1]," 12q",4)==4,42);
 f=fdopen(p[0],"r");ck(!!f,43);errno=0;nread=fscanf(f,"%d",&z);printf("pipe: %d %d %c\n",nread,z,fgetc(f));fclose(f);close(p[1]);
 ck(!pipe(p),44);ck(write(p[1],"1 2 3 4 5 6 7 8XYZ",18)==18,45);
 ck(dup2(p[0],0)==0,46);close(p[0]);close(p[1]);
 int d[8]={0};
 ck(scanf("%d%d%d%d%d%d%d%1d",d,d+1,d+2,d+3,d+4,d+5,d+6,d+7)==8,47);
 nread=std_in("%3c",name);printf("stdin: %d %d %c%c%c\n",d[0],d[7],name[0],name[1],name[2]);ck(nread==1,48);
 /* Now that %Lf has a native 80-bit store, the mixed-field conversion
    succeeds. This row runs on both references, including the same PIE. */
 char extended[]="7 12!";
 f=buffer(extended);ck(!!f,55);long double received=23.0L;errno=0;
 ck(fscanf(f,"%d%Lf",&z,&received)==2&&z==7&&received==12.0L&&errno==0,56);
 ck(fgetc(f)=='!',57);fclose(f);
#ifndef OWNER
 if(argc>1){
  // A readable handle with an invalidated descriptor is not EOF, and the
  // formatted scanner must leave the destination intact and set ferror.
  ck(!pipe(p),58);f=fdopen(p[0],"r");ck(!!f,59);close(p[0]);close(p[1]);z=99;
  ck(fscanf(f,"%d",&z)==EOF&&z==99&&ferror(f)&&!feof(f)&&errno==EBADF,60);
  fclose(f);
 }
#endif
 return 0;
}
