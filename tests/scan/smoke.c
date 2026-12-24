#include <stdio.h>
#include <stdint.h>
#include <stdarg.h>
#include <unistd.h>
#include <errno.h>
#include <stddef.h>
extern int __isoc99_sscanf(const char *,const char *,...);
static uint64_t buf[4096];static unsigned used;
static void flush(void){size_t n=used*sizeof *buf;char *p=(char*)buf;while(n){ssize_t k=write(1,p,n);if(k<=0)_exit(18);p+=k;n-=(size_t)k;}used=0;}
static void out(uint64_t x){buf[used++]=x;if(used==4096)flush();}
static void name(const char *s){while(*s)out((unsigned char)*s++);out(0);}
static uint32_t rnd=389243;
static unsigned randn(unsigned n){rnd^=rnd<<13;rnd^=rnd>>17;rnd^=rnd<<5;return rnd%n;}
static int vs(const char *s,const char *f,...){va_list a;va_start(a,f);int r=vsscanf(s,f,a);va_end(a);return r;}
static void emit(const char *s,const char *f,int kind,int vseq){
 int n=-999; long long z=0x3333222211110dadLL;unsigned long long u=0x3333222211110dadULL;char text[32];void *p=(void*)(uintptr_t)14;
 for(int j=0;j<32;j++)text[j]=(char)0xa5;
 errno=161;int r;
 if(kind==0){unsigned j=0;while(f[j]&&f[j]!=37)j++;while(f[j]&&f[j]!=100&&f[j]!=105&&f[j]!=117&&f[j]!=111&&f[j]!=120&&f[j]!=88)j++;if(f[j]==117||f[j]==111||f[j]==120||f[j]==88){r=vseq?vs(s,f,&u,&n):sscanf(s,f,&u,&n);z=(long long)u;}else r=vseq?vs(s,f,&z,&n):sscanf(s,f,&z,&n);}
 else if(kind==1)r=vseq?vs(s,f,text,&n):sscanf(s,f,text,&n);
 else r=vseq?vs(s,f,&p,&n):sscanf(s,f,&p,&n);
 int e=errno;name(s);name(f);out((uint64_t)r);out((uint64_t)e);out((uint64_t)n);out((uint64_t)z);out((uintptr_t)p);
 for(unsigned j=0;j<32;j++)out((unsigned char)text[j]);
}
static long kern(long no,long a,long b,long c,long d,long e,long f){
 register long r10 __asm__("r10")=d,r8 __asm__("r8")=e,r9 __asm__("r9")=f;
 __asm__ volatile("syscall":"+a"(no):"D"(a),"S"(b),"d"(c),"r"(r10),"r"(r8),"r"(r9):"rcx","r11","memory");return no;
}
int main(void){
 const char *nf[]={"%lld%n","%2lld%n","%3lli%n","%lli%n","%llu%n","%llx%n","%2llx%n","%llo%n"," %lli%n","literal%lld%n","%%%lld%n"};
 const char *tf[]={"%s%n","%3s%n","%c%n","%4c%n","%[a-z]%n","%[^0-9]%n","%[]-a]%n","%[-a-z]%n","%2[]a]%n","%[^.]%n","%[a-A]%n","%[^]]%n","%[ab-cde]%n"};
 const char *ins[]={"","+","-"," +","0","-0","-0x","0x","0xg","0xF","  +0Xf","aef","-012","09","-9","   ","4e","48","-9223372036854775808","9223372036854775807","18446744073709551615","-18446744073709551615","18446744073709551616","literal123","   %123","]-a","abc ","-","\xff"};
 for(unsigned j=0;j<sizeof ins/sizeof *ins;j++){
  for(unsigned k=0;k<sizeof nf/sizeof *nf;k++)if(j<18||j>22||k==4)emit(ins[j],nf[k],0,(j+k)&1);
  for(unsigned k=0;k<sizeof tf/sizeof *tf;k++)emit(ins[j],tf[k],1,(j+k)&1);
  if(j<17)emit(ins[j],"%p%n",2,j&1);
 }
 long p=kern(9,0,12288,0,0x22,-1,0);
 if(p<0||kern(10,p+4096,4096,3,0,0,0))return 20;
 char *end=(char*)(p+8192);
 for(unsigned j=0;j<6000;j++){
  unsigned n=randn(14);char *s=end-n-1;
  for(unsigned k=0;k<n;k++)s[k]="01234567aA.-+ x/"[randn(16)];
  s[n]=0;
  emit(s,tf[randn(sizeof tf/sizeof *tf)],1,j&1);
  emit(s,nf[randn(sizeof nf/sizeof *nf)],0,j&1);
 }
 int i[8]={0};if(sscanf("1 2 3 4 5 6 7 8","%d%d%d%d%d%d%d%d",i,i+1,i+2,i+3,i+4,i+5,i+6,i+7)!=8)return 21;
 for(int q=0;q<8;q++)if(i[q]!=q+1)return 22;
 short h=-5;signed char c=-5;long l=-5;ptrdiff_t t=-5;
 if(vs("1 -2 -3 -4 -5","%*d%hd%hhd%ld%td",&h,&c,&l,&t)!=4||h!=-2||c!=-3||l!=-4||t!=-5)return 23;
 int n=-1;
 if(__isoc99_sscanf("","%n",&n)!=0||n!=0)return 24;
 n=-1;
 if(vs("","%*d%n",&n)!=-1||n!=-1)return 25;
 int x=-1;
 if(vs("12","%*d%d",&x)!=-1||x!=-1)return 26;
 flush();return 0;
}
