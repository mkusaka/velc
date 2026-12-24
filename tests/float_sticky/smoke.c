#include <stdint.h>
#include <stdio.h>
#include <string.h>

static double bits(uint64_t u){double x;memcpy(&x,&u,8);return x;}
static void save(unsigned short *cw,unsigned *mx){__asm__ volatile("fnstcw %0; stmxcsr %1":"=m"(*cw),"=m"(*mx));}
static void apply(unsigned short cw,unsigned mx){__asm__ volatile("fnclex; fldcw %0; ldmxcsr %1"::"m"(cw),"m"(mx));}
static void seed(void){
  // Set an unrelated x87 sticky divide-by-zero while exceptions are masked.
  __asm__ volatile("fld1; fldz; fdivrp %%st, %%st(1); fstp %%st(0)":::"st");
}
int main(void){
 const uint64_t vals[]={0,1,3,0xfffffffffffffULL,0x3ff0000000000000ULL,0x3ff8000000000000ULL,0xbff8000000000000ULL,0x3ff0100000000000ULL,0x7fefffffffffffffULL,0x8000000000000000ULL,0x7ff0000000000000ULL,0x7ff8000000000000ULL};
 const char *fmts[]={"%a","%.0a","%.1A","%.13a","%.20a"};
 unsigned short orig;unsigned omx;save(&orig,&omx);
 for(unsigned mode=0;mode<4;mode++)for(unsigned prior=0;prior<2;prior++)for(unsigned mask=0;mask<2;mask++)
 for(unsigned v=0;v<sizeof vals/sizeof *vals;v++)for(unsigned f=0;f<sizeof fmts/sizeof *fmts;f++){
    unsigned short want=(unsigned short)((orig&~0x0f3fu)|0x0300u|(mask?0x2eu:0x3fu)|(mode<<10));
    unsigned xwant=(omx&~0x603fu)|0x1f80u|(mode<<13)|((prior!=0)?4u:0u);
    apply(want,xwant);
    if(prior)seed();
    unsigned short before,after,cw;unsigned mx;
    __asm__ volatile("fnstsw %0":"=m"(before));
    double x=bits(vals[v]);char text[80];
    int n=snprintf(text,sizeof text,fmts[f],x);
    __asm__ volatile("fnstsw %0":"=m"(after));save(&cw,&mx);
    apply(orig,omx);
    if(cw!=want||(mx & ~0x3fu)!=(xwant & ~0x3fu))return 40;
    printf("%u,%u,%u,%u,%u:%d:%s:x87=%x>%x:mx=%x\n",mode,prior,mask,v,f,n,text,before&63,after&63,mx&63);
 }
 return 0;
}
