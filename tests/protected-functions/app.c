#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
#include <dlfcn.h>
#define C(p) do { if (!(p)) {fprintf(stderr,"protected function check %d\n",__LINE__);return 1;} } while(0)
typedef int (*fn)(int);
int velc_pf_collision(int a) {return a-31;}
int velc_pf_default(int a) {return a-37;}
#ifdef STARTUP
extern int velc_pf_direct(int),velc_pf_external(int),velc_pf_weak(int),velc_pf_local(int),velc_pf_interpose(int);
#endif
int main(int argc,char **argv) {
 C(argc==3);int indirect=argv[2][0]=='g'?49:-29;
#ifdef STARTUP
 C(velc_pf_external(9)==16 && velc_pf_weak(9)==27);
 C(velc_pf_direct(2)==49 && velc_pf_local(2)==indirect && velc_pf_interpose(2)==-35);
 C((fn)dlsym(RTLD_DEFAULT,"velc_pf_external")!=NULL);
#else
 C(dlsym(RTLD_DEFAULT,"velc_pf_external")==NULL);(void)dlerror();
#endif
 void *handle=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL);C(handle);
 fn outer=(fn)dlsym(handle,"velc_pf_external"),weakfn=(fn)dlsym(handle,"velc_pf_weak");
 fn own=(fn)dlsym(handle,"velc_pf_collision"),local=(fn)dlsym(handle,"velc_pf_local"),pre=(fn)dlsym(handle,"velc_pf_interpose");
 fn direct=(fn)dlsym(handle,"velc_pf_direct");
 fn main_choice=(fn)dlsym(RTLD_DEFAULT,"velc_pf_collision");
 C(direct && direct(2)==49 && outer && weakfn && own && local && pre && main_choice);
 C(outer(9)==16 && weakfn(9)==27 && own(2)==49 && local(2)==indirect && pre(2)==-35 && main_choice(2)==-29);
 C(dlsym(handle,"velc_pf_hidden")==NULL);(void)dlerror();
 Dl_info info={0};C(dladdr((void*)outer,&info)!=0 && info.dli_sname && !strcmp(info.dli_sname,"velc_pf_external") && info.dli_saddr==(void*)outer);
#ifndef STARTUP
 C(dlsym(RTLD_DEFAULT,"velc_pf_external")==NULL);(void)dlerror();
#endif
 C(!dlclose(handle));puts("external strong+weak and direct protected definition; default preemption and hidden isolation");return 0;
}
