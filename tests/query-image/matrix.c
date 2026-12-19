#define _POSIX_C_SOURCE 200809L
#include <resolv.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <time.h>

static unsigned calls,rows;
static long nsec;
static uint64_t digest=UINT64_C(1469598103934665603);
int __wrap_clock_gettime(clockid_t id, struct timespec *p) {
 if (id!=CLOCK_REALTIME) abort();
 p->tv_sec=42;p->tv_nsec=nsec;calls++;return 0;
}
static void record(unsigned c) {digest=(digest^c)*UINT64_C(1099511628211);}
static int encode(const char *s,unsigned char *p) {
 const char *base=s; size_t n=strlen(s);
 if(n && s[n-1]=='.')n--;
 if(n>253 || (n && s[n-1]=='.'))return -1;
 unsigned used=0;
 while(s-base<(int)n) {
  const char *t=s;while(t-base<(int)n && *t!='.') t++;
  int k=(int)(t-s);if(k<1||k>63)return -1;
  p[used++]=(unsigned char)k;memcpy(p+used,s,(size_t)k);used+=(unsigned)k;
  if(t-base==(int)n)break;
  s=t+1;
 }
 p[used++]=0;return (int)used;
}
static int one(const char *s,int op,int cl,int ty,int cap,int fixed) {
 unsigned char region[320],expect[320],label[260],data[3]={2,1,3};
 memset(region,0xab,sizeof region);memcpy(expect,region,sizeof region);
 int w=encode(s,label),n=w<0?-1:w+16;
 if(cap<n || op<0 || op>15 || cl<0 || cl>255 || ty<0 || ty>255)n=-1;
 nsec=(long)((uint64_t)(rows+1)*UINT64_C(1013904223)%1000000000);
 unsigned prior=calls;errno=EBUSY;
 int got=res_mkquery(op,s,cl,ty,data,3,data,region+8,cap);
 if(got!=n || errno!=EBUSY || (fixed && calls-prior!=(unsigned)(got>=0)))return 1;
 if(n>=0) {
  unsigned char *q=expect+8;
  memset(q,0,(size_t)n);
  if(fixed){unsigned u=(unsigned)(nsec+nsec/65536)&65535;q[0]=(unsigned char)(u/256);q[1]=(unsigned char)u;}
  else{q[0]=region[8];q[1]=region[9];}
  q[2]=(unsigned char)(8*op+1);q[3]=32;q[5]=1;
  memcpy(q+12,label,(size_t)w);q[n-3]=(unsigned char)ty;q[n-1]=(unsigned char)cl;
 }
 if(memcmp(expect,region,sizeof region))return 2;
 if(!fixed && n>=0){region[8]=0;region[9]=0;}
 record((unsigned)(got+1));for(size_t j=0;j<sizeof region;j++)record(region[j]);
 rows++;return 0;
}
int main(int argc,char **argv) {
 const int fixed=argc==2&&strcmp(argv[1],"fixed")==0;
 char l63[64],l64[65],longer[260],dot[260],wide[64];
 memset(l63,'q',63);l63[63]=0;memset(l64,'q',64);l64[64]=0;
 for(int i=0;i<253;i++)longer[i]=i%64==63?'.':(char)('a'+i%19);
 longer[253]=0;memcpy(dot,longer,254);dot[253]='.';dot[254]=0;
 memset(wide,'Z',sizeof wide);wide[1]=(char)0xfe;wide[9]='.';wide[63]=0;
 const char *names[]={"",".","app.example","App.a.","one","..","app..","a..b",".a",l63,l64,longer,dot,wide};
 const int params[][3]={{0,1,1},{0,1,28},{0,0,0},{15,255,255},{3,3,42},{-1,1,1},{16,1,1},{0,-1,1},{0,256,1},{0,1,-1},{0,1,256}};
 for(unsigned i=0;i<sizeof names/sizeof*names;i++) {
  unsigned char tmp[260];int w=encode(names[i],tmp);int n=w<0?17:w+16;
  const int caps[]={-1,0,1,16,n-1,n,n+1,271,290};
  for(unsigned j=0;j<sizeof params/sizeof*params;j++)
   for(unsigned k=0;k<sizeof caps/sizeof*caps;k++) {
    int err=one(names[i],params[j][0],params[j][1],params[j][2],caps[k],fixed);if(err){fprintf(stderr,"case %u/%u/%u error %d\n",i,j,k,err);return err;}
   }
 }
 printf("%u %016llx %u\n",rows,(unsigned long long)digest,calls);
 return rows!=1386;
}
