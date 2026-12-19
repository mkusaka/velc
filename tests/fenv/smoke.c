#include <stdint.h>
#include <fenv.h>
#include <stdio.h>
#include <stddef.h>
extern int __flt_rounds(void);
_Static_assert(sizeof(fenv_t)==32 && _Alignof(fenv_t)==4,"fenv_t");
_Static_assert(offsetof(fenv_t,__status_word)==4 && offsetof(fenv_t,__mxcsr)==28,"offsets");
_Static_assert(sizeof(fexcept_t)==2,"fexcept_t");
static uint64_t hash=1469598103934665603ULL;
static unsigned checks;
static void mix(unsigned v) {hash=(hash^v)*1099511628211ULL;}
static void sample(int outcome){
  unsigned short cw,sw; unsigned mx;
  __asm__ volatile("fnstcw %0; fnstsw %1; stmxcsr %2":"=m"(cw),"=m"(sw),"=m"(mx)::"memory");
  mix((unsigned)outcome);mix(cw);mix(sw);mix(mx);checks++;
}
static void seed(unsigned x87,unsigned mx, unsigned mode){
  unsigned state[8]={0x37f|((mode^3)<<10),x87,0xffff,0,0,0,0,0x1f80|(mode<<13)|mx};
  __asm__ volatile("fldenv %0; ldmxcsr %1"::"m"(state),"m"(state[7]):"memory");
}
int main(void){
  static const int masks[]={0,1,2,3,4,8,13,16,32,48,63,64,0x4021,-1};
  static const int modes[]={0,0x400,0x800,0xc00,1,0x2000,-1};
  for(unsigned a=0;a<64;a++) for(unsigned b=0;b<64;b++) {
    for(unsigned j=0;j<sizeof masks/sizeof masks[0];j++) {
      int m=masks[j]; unsigned mode=j%4;
      seed(a,b,mode); sample(fetestexcept(m));
      seed(a,b,mode); sample(feclearexcept(m));
      seed(a,b,mode); sample(feraiseexcept(m));
      seed(a,b,mode); fexcept_t f=65535; sample(fegetexceptflag(&f,m));mix(f);
      seed(a,b,mode); f=(a^b)|0x7e00; sample(fesetexceptflag(&f,m));
    }
    for(unsigned j=0;j<sizeof modes/sizeof modes[0];j++){
      seed(a,b,j%4); sample(fegetround());sample(__flt_rounds());sample(fesetround(modes[j]));
    }
    fenv_t env;
    seed(a,b,(a+b)%4); sample(fegetenv(&env));mix(env.__mxcsr);mix(env.__control_word);mix(env.__status_word);
    seed(b,a,b%4); sample(fesetenv(&env));
    sample(feholdexcept(&env)); mix(env.__mxcsr);mix(env.__control_word);mix(env.__status_word);
    seed(63-a,63-b,a%4);sample(feupdateenv(&env));
    sample(fesetenv(FE_DFL_ENV));
  }
  printf("fenvdiff %u states digest %016llx\n",checks,(unsigned long long)hash);
}
