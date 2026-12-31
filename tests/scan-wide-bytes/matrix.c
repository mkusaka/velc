#include <errno.h>
#include <locale.h>
#include <pthread.h>
#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wchar.h>

_Static_assert(sizeof(wchar_t)==4&&sizeof(mbstate_t)==8,"SysV Linux wide ABI");
#define CELLS 20
static int vs(const char *input,const char *f,...) {
 va_list a; va_start(a,f); int r=vsscanf(input,f,a); va_end(a); return r;
}
static int vf(FILE *input,const char *f,...) {
 va_list a; va_start(a,f); int r=vfscanf(input,f,a); va_end(a); return r;
}
static int vi(const char *f,...) {
 va_list a;va_start(a,f);int r=vscanf(f,a);va_end(a);return r;
}
struct Item { const unsigned char *buffer; size_t n; };
#define ITEM(s) { (const unsigned char *)(s),sizeof(s)-1 }
static const struct Item inputs[]={
 ITEM(""),ITEM(" "),ITEM("Ascii tail"),ITEM("abcdef"),ITEM("  abc"),ITEM("\t\tZ"),
 ITEM("\xc2\xa9" "Z"),ITEM("\xc3\xa9" "a"),ITEM("\xc3 "),ITEM("\xc3" "Z"),
 ITEM("\xc3"),ITEM("\xe2\x82\xac X"),ITEM("\xe2\x82"),ITEM("\xe2\x82" "AX"),
 ITEM("\xf0\x9f\x98\x80" "abc"),ITEM("\xf0\x9f\x98"),ITEM("\xf0\x9f\x98 -"),
 ITEM("\xed\xa0\x80" "!"),ITEM("\xf4\x8f\xbf\xbf" "x"),ITEM("\xf4\x90\x80\x80" "x"),
 ITEM("\x80Y"),ITEM("\xffY"),ITEM("ab\x80" "r"),ITEM("a\x00" "b \xc3\xa9"),ITEM("\x00aX"),
 ITEM("\xc3\x00" "xyz"),ITEM("\xe2\x82\x00 "),ITEM("]--z"),ITEM("Z0!?"),
 ITEM("A0123"),ITEM("A\xe2\x82" " X"),ITEM("A\xc3\xa9" " ok"),ITEM("\x20\xc3\xa9\t"),
};
static const char *patterns[]={
 "%lc%n","%1lc%n","%2lc%n","%3lc%n","%4lc%n","%5lc%n"," %3lc%n","%C%n",
 "%ls%n","%1ls%n","%2ls%n","%3ls%n","%4ls%n","%5ls%n","%S%n",
 "%l[abA]%n","%2l[abA]%n","%l[^Z ]%n","%l[0-9]%n","%l[]-]%n","%l[-a]%n",
 "%3l[\xc3\xa9]%n","%l[^a-z]%n","%l[\xc3]%n","%l[^\xa9]%n","%l[^\x82]%n",
 "%*1lc%n","%*3lc%n","%*4ls%n","%*l[\xc3\xa9]%n",
 "%c%2lc%n","%c%3ls%n","%c%3l[^ ]%n","%*c%lc%n",
};
static int cli(int alternate) {
 int p[2];wchar_t chars[8];int n=-1;
 if(pipe(p)||write(p[1],"\xc3\xa9" "X",3)!=3||close(p[1])||dup2(p[0],0)!=0||close(p[0]))return 13;
 if(!setlocale(LC_ALL,"C.UTF-8"))return 14;
 errno=37;
 int r=alternate?vi("%2lc%n",chars,&n):scanf("%2lc%n",chars,&n);
 int err=errno;
 int next=getchar();
 printf("stdin %d %d %d %d %d\n",r,n,(int)chars[0],err,next);
 return (r!=1||n!=2||chars[0]!=0xe9||err!=37||next!='X');
}

static char data[9001];
static wchar_t out[3001];
static void *stack_worker(void *p) {
 (void)p;
 for(size_t i=0;i<3000;i++) {data[3*i]=(char)0xe2;data[3*i+1]=(char)0x82;data[3*i+2]=(char)0xac;}
 int n=-1;
 errno=37;
 if(sscanf(data,"%ls%n",out,&n)!=1||errno!=37||n!=9000||out[3000]!=0)return (void *)1;
 for(size_t i=0;i<3000;i++)if(out[i]!=0x20ac)return (void *)2;
 FILE *f=fmemopen(data,9000,"r");
 if(!f)return (void *)3;
 n=-1;errno=37;out[3000]=0x34343434;
 int r=fscanf(f,"%9000lc%n",out,&n);
 if(r!=1||errno!=37||n!=9000||out[3000]!=0x34343434||fgetc(f)!=EOF||fclose(f))return (void *)4;
 for(size_t i=0;i<3000;i++)if(out[i]!=0x20ac)return (void *)5;
 return 0;
}
static int stack(void) {
 if(!setlocale(LC_ALL,"C.UTF-8"))return 6;
 char *pages=mmap(0,24576,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(pages==MAP_FAILED||mprotect(pages+4096,16384,PROT_READ|PROT_WRITE))return 7;
 pthread_attr_t a;pthread_t t;void *res;
 if(pthread_attr_init(&a)||pthread_attr_setstack(&a,pages+4096,16384)||
    pthread_create(&t,&a,stack_worker,0)||pthread_join(t,&res)||res)return 8;
 return 0;
}
int main(int argc,char **argv) {
 if(argc>1) {
  if(!strcmp(argv[1],"scan"))return cli(0);
  if(!strcmp(argv[1],"vscan"))return cli(1);
  if(!strcmp(argv[1],"stack"))return stack();
  return 92;
 }
 char input[]="12";
 int a=-1,b=-1,c=-1;
 if(vs(input,"")!=0||vs(input,"1 2")!=0||vs(input,"13")!=0||vs(input,"123")!=EOF)return 93;
 if(vs(input,"%1d%1d%d",&a,&b,&c)!=2||a!=1||b!=2||c!=-1)return 94;
 FILE *stream=fmemopen(input,2,"r");
 a=b=-1;
 if(!stream||vf(stream,"")!=0||vf(stream,"%1d%1d%d",&a,&b,&c)!=2||a!=1||b!=2||c!=-1||
    vf(stream,"1")!=EOF||fclose(stream))return 95;
 char *pages=mmap(0,24576,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(pages==MAP_FAILED||mprotect(pages+4096,4096,PROT_NONE)||mprotect(pages+12288,4096,PROT_NONE)
     ||mprotect(pages+20480,4096,PROT_NONE))return 91;
 wchar_t *dst=(wchar_t *)(pages+4096)-CELLS;
 char *inend=pages+12288,*fend=pages+20480;
 inend[-1]=fend[-1]=0;
 if(vs(inend-1,fend-1)!=0||vs(inend-1,"x")!=EOF||vs("x",fend-1)!=0)return 96;
 char digits[8]={0};
 if(vs("12345678","%c%c%c%c%c%c%c%c",digits,digits+1,digits+2,digits+3,
       digits+4,digits+5,digits+6,digits+7)!=8||memcmp(digits,"12345678",8))return 97;
 for(int loc=0;loc<2;loc++){
  if(!setlocale(LC_ALL,loc?"C.UTF-8":"C"))return 2;
  for(size_t i=0;i<sizeof inputs/sizeof inputs[0];i++)for(size_t j=0;j<sizeof patterns/sizeof patterns[0];j++)
  for(int mode=0;mode<6;mode++){
   const struct Item item=inputs[i];
   char *in=inend-item.n-1;memcpy(in,item.buffer,item.n);in[item.n]=0;
   size_t len=strlen(patterns[j]);char *f=fend-len-1;memcpy(f,patterns[j],len+1);
   for(int k=-1;k<CELLS;k++)dst[k]=0x20202020;
   char first=(char)0x55;
   int count=-29,ret=-99,next=-99,end=-99,bad=-99,logical=-99;
   FILE *stream=NULL;int pipes[2];
   if(mode==2||mode==3){stream=fmemopen(in,item.n,"r");if(!stream)return 3;}
   if(mode>=4){
     if(pipe(pipes)||write(pipes[1],in,item.n)!=(ssize_t)item.n||close(pipes[1]))return 4;
     stream=fdopen(pipes[0],"r");if(!stream)return 5;
   }
   errno=37;
   if(mode<2) {
    int (*fn)(const char*,const char*,...)=(mode==0)?sscanf:vs;
    if(j>=30&&j<=32)ret=fn(in,f,&first,dst,&count);
    else if(j>=26&&j<=29)ret=fn(in,f,&count);
    else ret=fn(in,f,dst,&count);
   }else{
    int (*fn)(FILE*,const char*,...)=(mode%2==0)?fscanf:vf;
    if(j>=30&&j<=32)ret=fn(stream,f,&first,dst,&count);
    else if(j>=26&&j<=29)ret=fn(stream,f,&count);
    else ret=fn(stream,f,dst,&count);
   }
   int err=errno;
   if(stream){
     end=!!feof(stream);bad=!!ferror(stream);
     if(mode<4)logical=(int)ftell(stream);
     next=fgetc(stream);
     if(fclose(stream))return 9;
   }
   printf("%d %zu %zu %d %d %d %d %d %d %d %d %u ",loc,i,j,mode,ret,err,count,logical,end,bad,next,(unsigned char)first);
   for(int k=-1;k<CELLS;k++)printf("%08x",(unsigned int)dst[k]);
   puts("");
  }
 }
 return 0;
}
