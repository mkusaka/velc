#define _GNU_SOURCE
#include <stdio.h>
#include <wchar.h>
#include <locale.h>
#include <unistd.h>
#include <errno.h>
#include <fcntl.h>
#include <string.h>
#include <stdint.h>
#include <stdlib.h>
#ifdef OWNER
#include <dlfcn.h>
#include <sys/stat.h>
static int owned(const void *p,const char *file){
 Dl_info d;struct stat a,b;
 return dladdr(p,&d)&&!stat(d.dli_fname,&a)&&!stat(file,&b)&&a.st_dev==b.st_dev&&a.st_ino==b.st_ino;
}
#endif
static void ck(int b,int n){if(!b){fprintf(stderr,"failure %d errno %d\n",n,errno);exit(n);}}
static FILE *reader(const char *s,size_t n){
 int p[2];ck(!pipe(p),20);ck(write(p[1],s,n)==(ssize_t)n,21);close(p[1]);
 FILE *f=fdopen(p[0],"r");ck(!!f,22);return f;
}
static FILE *writer(int *readend) {
 int p[2];ck(!pipe(p),23);*readend=p[0];
 FILE *f=fdopen(p[1],"w");ck(!!f,24);return f;
}
static void row(const char* w,FILE *f,wint_t c){
 fprintf(stderr,"%s:%08x:%d:%d:%d:%d\n",w,(unsigned)c,fwide(f,0),errno,!!feof(f),!!ferror(f));
}
static void bytes(int fd){
 char b[72];ssize_t n=read(fd,b,sizeof b);ck(n>=0,25);
 for(ssize_t i=0;i<n;i++){fprintf(stderr,"%02x",(unsigned char)b[i]);}fprintf(stderr,":%zd\n",n);close(fd);
}
int main(int argc,char **argv){
#ifdef OWNER
 ck(argc==2&&owned((const void*)fwide,argv[1])&&owned((const void*)fgetwc,argv[1])&&owned((const void*)fputwc,argv[1])&&owned((const void*)ungetwc,argv[1])&&owned((const void*)fputws,argv[1])&&owned((const void*)fgetws,argv[1])&&owned((const void*)getwc_unlocked,argv[1]),30);
#else
 (void)argv;
#endif
 ck(!!setlocale(LC_CTYPE,"C.UTF-8"),31);
 FILE*f=reader("q",1);ck(fwide(f,0)==0,32);char ch=1;
 ck(fread(&ch,0,0,f)==0&&fwide(f,0)==-1&&fwide(f,1)==-1,33);fclose(f);
 f=reader("q",1);ck(fgets(&ch,1,f)==&ch&&ch==0&&fwide(f,0)==-1,34);fclose(f);
 int r=0;
 f=writer(&r);ck(fwrite("",0,4,f)==0&&fwide(f,0)==-1,35);ck(!fclose(f),36);close(r);
 char *mem=NULL;size_t sz=6;f=open_memstream(&mem,&sz);ck(f&&fwide(f,0)==-1,37);fclose(f);free(mem);
 const char utf[]="\xc3\x80\xe2\x82\xac\xf0\x9f\x98\x80\0\n";
 f=reader(utf,sizeof utf-1);
 ck(fwide(f,27)==1&&fwide(f,-3)==1,38);
 ck(!!setlocale(LC_CTYPE,"C"),39); // stream stays UTF-8
 errno=0;row("freeze2",f,getwc(f));errno=0;row("freeze3",f,fgetwc(f));
 flockfile(f);errno=0;row("freeze4",f,getwc_unlocked(f));funlockfile(f);
 errno=0;row("null",f,fgetwc(f));errno=0;row("lf",f,fgetwc(f));errno=0;row("eof",f,fgetwc(f));
 errno=0;row("unget4",f,ungetwc(0x1f600,f));errno=0;row("unget3",f,ungetwc(0x20ac,f));
 errno=0;row("restored3",f,fgetwc(f));errno=0;row("restored4",f,fgetwc(f));fclose(f);
 f=reader("\xc3\x80!",3);ck(fwide(f,31)==1,40);
 ck(!!setlocale(LC_CTYPE,"C.UTF-8"),41); // stream stays single-byte
 errno=0;row("freeze-C1",f,fgetwc(f));errno=0;row("freeze-C2",f,fgetwc(f));fclose(f);
 f=reader("\xffY",2);errno=0;row("bad1",f,fgetwc(f));errno=0;row("bad1-rest",f,fgetwc(f));fclose(f);
 f=reader("\xe0\xa0x",3);errno=0;row("bad-cont",f,fgetwc(f));clearerr(f);errno=0;row("bad-cont-rest",f,fgetwc(f));fclose(f);
 f=reader("\xe0\xa0",2);errno=0;row("partial-eof",f,fgetwc(f));fclose(f);
 char ring[10];f=reader("x\xe0\xa0\x80!",5);ck(!setvbuf(f,ring,_IOFBF,sizeof ring),70);
 errno=0;row("boundary-first",f,fgetwc(f));errno=0;row("boundary-cross",f,fgetwc(f));errno=0;row("boundary-last",f,fgetwc(f));fclose(f);
 f=reader("z\xe2x",3);wchar_t badline[5]={L'X',L'Y',L'Z',0};
 errno=0;ck(!fgetws(badline,5,f)&&ferror(f)&&errno==EILSEQ&&badline[0]==L'z'&&badline[1]==0,71);
 clearerr(f);ck(fgetwc(f)==L'x',72);fclose(f);

 f=reader("",0);errno=0;row("WEOF",f,ungetwc(WEOF,f));fclose(f);
 f=reader("\xc3\x80\nz",4);wchar_t line[8]={L'X',L'Y',0};
 ck(fgetws(line,0,f)==line&&line[0]==L'X'&&fwide(f,0)==0,42);
 ck(!fgetws(line,1,f)&&line[0]==0&&fwide(f,0)==0,43);
 ck(fgetws_unlocked(line,8,f)==line&&line[0]==0xc0&&line[1]==L'\n'&&line[2]==0,44);
 ck(fgetws(line,8,f)==line&&line[0]==L'z'&&line[1]==0,45);
 ck(!fgetws(line,8,f)&&line[0]==0&&feof(f),46);fclose(f);
 f=writer(&r);errno=0;row("write2",f,putwc(0xc0,f));errno=0;row("write3",f,fputwc(0x20ac,f));
 flockfile(f);errno=0;row("write4",f,putwc_unlocked(0x1f600,f));funlockfile(f);
 errno=0;row("write-bad",f,fputwc(0xd800,f));clearerr(f);
 int ws=fputws_unlocked(L"é\n",f);ck(ws>=0,47);fprintf(stderr,"putws:%d\n",ws);
 int e=errno;errno=0;int z=fputws(L"X\xd800Y",f);fprintf(stderr,"bad-ws:%d:%d:%d\n",z,errno,!!ferror(f));errno=e;
 ck(!fclose(f),48);bytes(r);
 ck(!!setlocale(LC_CTYPE,"C"),49);f=writer(&r);ck(fwide(f,1)==1,50);
 ck(!!setlocale(LC_CTYPE,"C.UTF-8"),51);errno=0;row("frozen-write",f,fputwc(0xdfc3,f));
 ck(!fclose(f),52);bytes(r);
 f=tmpfile();ck(!!f,80);
 ck(fputwc(0xc0,f)==0xc0&&fputwc(0x20ac,f)==0x20ac,81);rewind(f);
 ck(fgetwc(f)==0xc0&&ftell(f)==2,82);
 fpos_t token;ck(!fgetpos(f,&token),83);
 ck(getwc(f)==0x20ac&&ftell(f)==5&&ungetwc(0x20ac,f)==0x20ac&&ftell(f)==2,84);
 ck(fgetwc(f)==0x20ac&&ftell(f)==5&&!fsetpos(f,&token)&&fgetwc(f)==0x20ac,85);
 fprintf(stderr,"wide-fpos:%ld:%d\n",ftell(f),fwide(f,0));fclose(f);
 f=tmpfile();ck(!!f,86);wchar_t block[1056];
 for(int i=0;i<1024;i++){block[i]=L'A';}
 block[1024]=0x20ac;
 for(int i=1025;i<1055;i++){block[i]=L'B';}
 block[1055]=0;
 int used=fputws(block,f);ck(used==33&&ftell(f)==1057,87);rewind(f);ck(fgetwc(f)==L'A',88);
 fprintf(stderr,"wide-batch:%d:%d\n",used,fwide(f,0));fclose(f);
 char name[]="/tmp/velc-wide-fixture.XXXXXX";int fd=mkstemp(name);ck(fd>=0,53);close(fd);
 f=fopen(name,"w+");ck(!!f,54);ck(fputwc(0xc0,f)==0xc0&&fwide(f,0)==1,55);
 rewind(f);ck(fwide(f,0)==1&&fgetwc(f)==0xc0,56);ck(freopen(name,"r",f)==f&&fwide(f,0)==0,57);
 ck(fgetc(f)==0xc3&&fwide(f,0)==-1,58);fclose(f);ck(!unlink(name),59);
 f=writer(&r);errno=67;row("get-wrong-mode",f,fgetwc(f));clearerr(f);
 errno=67;row("unget-wrong-mode",f,ungetwc(L'X',f));fclose(f);close(r);
 f=reader("",0);errno=67;row("put-wrong-mode",f,fputwc(L'X',f));clearerr(f);
 errno=67;z=fputws(L"XY",f);row("putws-wrong-mode",f,(wint_t)z);fclose(f);
 int busy[2];
 ck(!pipe(busy)&&fcntl(busy[0],F_SETFL,O_NONBLOCK)==0,73);
 f=fdopen(busy[0],"r");ck(!!f,74);errno=0;row("read-EAGAIN",f,fgetwc(f));
 ck(write(busy[1],"Q",1)==1,75);clearerr(f);errno=0;row("read-recover",f,fgetwc(f));
 close(busy[1]);fclose(f);
 f=writer(&r);ck(!setvbuf(f,NULL,_IONBF,0),76);
 int w=fileno(f);ck(w>=0&&fcntl(w,F_SETFL,O_NONBLOCK)==0,77);
 char fill[4096]={0};
 while(write(w,fill,sizeof fill)>0){}
 ck(errno==EAGAIN||errno==EWOULDBLOCK,78);
 errno=0;row("write-EAGAIN",f,fputwc(0x20ac,f));
 ck(read(r,fill,sizeof fill)==(ssize_t)sizeof fill,79);clearerr(f);errno=0;row("write-recover",f,fputwc(0x20ac,f));
 fclose(f);close(r);
 int p[2];ck(!pipe(p)&&write(p[1],"x\xe2\x82\xac",4)==4,60);close(p[1]);ck(dup2(p[0],0)==0,61);close(p[0]);
 errno=0;row("stdin",stdin,getwchar());errno=0;row("stdin-wide",stdin,getwchar_unlocked());
 ck(!pipe(p)&&dup2(p[1],1)==1,62);close(p[1]);errno=0;row("stdout",stdout,putwchar(L'Z'));
 errno=0;row("stdout-wide",stdout,putwchar_unlocked(0x20ac));ck(!fflush(stdout),63);ck(!close(1),64);bytes(p[0]);
#ifndef OWNER
 if(argc>1){
  /* More pushback than there is room for. */
  f=reader("z",1);
  for(int i=0;i<4;i++){errno=0;row("push",f,ungetwc(i<2?0x1f600:0x20ac,f));}
  for(int i=0;i<6;i++){errno=0;row("pushed",f,fgetwc(f));}
  fclose(f);
 }
#endif
 return 0;
}
