#define _GNU_SOURCE
#include <unistd.h>
#include <getopt.h>
#include <stdint.h>
#include <stddef.h>
extern int optreset;
static uint64_t out[4096];
static unsigned pos;
static void flush(void){
  size_t n=pos*sizeof *out;
  char *p=(char*)out;
  while(n){ssize_t k=write(1,p,n);if(k<=0)_exit(9);p+=k;n-=(size_t)k;}
  pos=0;
}
static void emit(uint64_t v){out[pos++]=v;if(pos==4096)flush();}
static void str(const char *p){if(!p){emit(256);return;}while(*p)emit((unsigned char)*p++);emit(0);}
static char *ts[]={"a-file","-","--","-a","-abc","-acx","-aa","-cc","-b","-bV","-bX","-cY","-d","-xyz","--alpha","--al","--alp","--alphabet","--al=x","--alpha=z","--bar","--bar=","--bar=z","--car","--car=z","--flag","--flag=x","-alpha","-alph","-bar","-car=Z","---","--x","--=z","-a-b"};
static const char *ss[]={"ab:c::","-ab:c::","+ab:c::",":ab:c::","+:",":","a:b:c:","","c::b:a","a"};
static uint32_t rng=58313;
static unsigned num(unsigned m){rng^=rng<<13;rng^=rng>>17;rng^=rng<<5;return rng%m;}
int main(void){
 for(unsigned test=0;test<13000;test++){
  unsigned argc=2+num(5),which=test%3;
  const char *s=ss[num(sizeof(ss)/sizeof(*ss))];
  char *av[9]={"fixture"};
  for(unsigned j=1;j<argc;j++)av[j]=ts[num(sizeof(ts)/sizeof(*ts))];
  int flag=909;
  struct option cfg[]={{"alpha",0,0,'A'},{"alphabet",0,0,'B'},{"bar",1,0,'C'},{"car",2,0,'D'},{"flag",0,&flag,99},{"alias",0,&flag,10},{0,0,0,0}};
  if(test%2){optind=0;}else{optreset=1;optind=2;}
  opterr=test%113==0;optopt=212;optarg=NULL;
  for(unsigned step=0;step<20;step++){
   int i=555,r;
   if(which==0)r=getopt((int)argc,av,s);
   else if(which==1)r=getopt_long((int)argc,av,s,cfg,&i);
   else r=getopt_long_only((int)argc,av,s,cfg,&i);
   emit((uint64_t)r);emit((uint64_t)optind);emit((uint64_t)optopt);emit((uint64_t)optreset);emit((uint64_t)i);emit((uint64_t)flag);str(optarg);
   for(unsigned j=0;j<=argc;j++)str(av[j]);
   if(r==-1)break;
  }
 }
 flush();return 0;
}
