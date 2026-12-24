#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <locale.h>
#include <nl_types.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#define K(x) do{if(!(x)){fprintf(stderr,"line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
static void be(unsigned char *p,uint32_t v){p[0]=v>>24;p[1]=v>>16;p[2]=v>>8;p[3]=v;}
static int write_cat(const char *path,int kind){
 static const unsigned char s[]="Hello\0" "Bonjour\0" "world!\0";
 const uint32_t words[]={0xff88ff89,2,60+sizeof s,24,60,
                        1,2,0,7,1,2,
                        2,6,0,9,8,6,1,7,14};
 unsigned char data[80+sizeof s];
 for(size_t i=0;i<sizeof words/sizeof *words;i++)be(data+4*i,words[i]);
 memcpy(data+80,s,sizeof s);
 if(kind==1)be(data,0x89ff88ff);
 if(kind==2)be(data+8,3);
 if(kind==3)be(data+4,99);
 if(kind==4)be(data+52,(uint32_t)sizeof s+4);
 if(kind==5)memset(data+80,'x',sizeof s);
 int f=open(path,O_CREAT|O_TRUNC|O_WRONLY,0600);
 if(f<0)return -1;
 long n=kind==6?1:sizeof data;
 int ok=write(f,data,(size_t)n)==n;return close(f)||!ok?-1:0;
}
static int lookup(nl_catd d){
 const char *fallback="fallback";
 K(d!=(nl_catd)-1);
 errno=EAGAIN;K(strcmp(catgets(d,1,2,fallback),"Hello")==0 && errno==EAGAIN);
 K(strcmp(catgets(d,1,9,fallback),"Bonjour")==0);
 K(strcmp(catgets(d,7,1,fallback),"world!")==0);
 errno=0;K(catgets(d,2,1,fallback)==fallback && errno==ENOMSG);
 errno=0;K(catgets(d,1,-1,fallback)==fallback && errno==ENOMSG);
 K(catclose(d)==0);
 return 0;
}
int main(int argc,char **argv){

 char root[4096],literal[4096],path[4096],template[4096];
 K(getcwd(root,sizeof root)!=0);
 K(snprintf(literal,sizeof literal,"%s/sample",root)>0 && write_cat(literal,0)==0);
 if(argc>1 && strcmp(argv[1],"--secure")==0){
  K(setenv("NLSPATH",":",1)==0);
  K(catopen("sample",0)==(nl_catd)-1 && errno==ENOENT);
  K(lookup(catopen(literal,0))==0);
  return 78;
 }
 if(argc>1){
  for(int i=3;i<=6;i++){
   K(write_cat(literal,i)==0);
   nl_catd c=catopen(literal,0);
   if(i==6){K(c==(nl_catd)-1 && errno==ENOENT);continue;}
   const char *f="miss";
   K(c!=(nl_catd)-1 && catgets(c,1,2,f)==f && errno==ENOMSG && catclose(c)==0);
  }
  K(write_cat(literal,0)==0);
  nl_catd snap=catopen(literal,0);
  K(snap!=(nl_catd)-1 && truncate(literal,0)==0 && lookup(snap)==0);
  return 77;
 }
 K(unsetenv("NLSPATH")==0 && lookup(catopen(literal,0))==0);
 errno=0;K(catopen("sample",0)==(nl_catd)-1 && errno==ENOENT);
 K(snprintf(template,sizeof template,":%s/missing",root)>0 && setenv("NLSPATH",template,1)==0);
 K(lookup(catopen("sample",0))==0);
 K(snprintf(path,sizeof path,"%s/ja-JP-UTF-8-demo-%%.cat",root)>0 && write_cat(path,0)==0);
 K(snprintf(template,sizeof template,"%s/%%Q-skip:%s/%%l-%%t-%%c-%%N-%%%%.cat",root,root)>0);
 K(setenv("LANG","ja_JP.encoding@owned",1)==0 && setenv("NLSPATH",template,1)==0);
 K(lookup(catopen("demo",0))==0);
 for(int i=0;i<2;i++){
   const char *loc=i?"C.UTF-8":"C";
   K(setlocale(LC_MESSAGES,loc)!=0);
   K(snprintf(path,sizeof path,"%s/%s-demo.cat",root,loc)>0 && write_cat(path,0)==0);
   K(snprintf(template,sizeof template,"%s/%%L-%%N.cat",root)>0 && setenv("NLSPATH",template,1)==0);
   K(lookup(catopen("demo",NL_CAT_LOCALE))==0);
 }
 K(write_cat(literal,1)==0 && catopen(literal,0)==(nl_catd)-1 && errno==ENOENT);
 K(write_cat(literal,2)==0 && catopen(literal,0)==(nl_catd)-1 && errno==ENOENT);
 puts("catalog big-endian lookup, errno, literal NLSPATH and C/C.UTF-8");
 return 76;
}
