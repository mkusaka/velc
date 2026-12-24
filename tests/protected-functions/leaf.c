#define PROTECTED __attribute__((visibility("protected"),noinline))
PROTECTED int velc_pf_external(int a) {return a+7;}
PROTECTED __attribute__((weak)) int velc_pf_weak(int a) {return a*3;}
PROTECTED int velc_pf_collision(int a) {return a+47;}
__attribute__((visibility("hidden"))) int velc_pf_hidden(int a) {return a+11;}
int velc_pf_default(int n) {return n-2;}
/* A direct linker-resolved code reference remains local, but GNU ld emits
   an actual R_X86_64_64 for the volatile pointer below. */
static int (*volatile protected_slot)(int)=velc_pf_collision;
static int (*volatile default_slot)(int)=velc_pf_default;
int velc_pf_local(int a) {return protected_slot(a);}
int velc_pf_interpose(int a) {return default_slot(a);}
int velc_pf_direct(int a) {return velc_pf_collision(a);}
