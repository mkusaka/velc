#define _GNU_SOURCE
#include <dlfcn.h>
#include <locale.h>
#include <stdio.h>
#include <string.h>
static const char *names[]={"isalnum","isalpha","isascii","isblank","iscntrl","isdigit","isgraph","islower","isprint","ispunct","isspace","isupper","isxdigit","tolower","toupper","toascii"};
static unsigned checks;
static void *get(void *handle,const char *name,const char *file){
    void *p=dlsym(handle,name);
    Dl_info i;
    if(!p || !dladdr(p,&i) || !i.dli_fname || strcmp(i.dli_fname,file)){
        fprintf(stderr,"Incorrect binding: %s (%s)\n",name,p&&i.dli_fname?i.dli_fname:"missing");
        return NULL;
    }
    return p;
}
int main(int argc,char**argv){
    if(argc!=2)return 2;
    void *h=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL);
    if(!h){fprintf(stderr,"%s\n",dlerror());return 3;}
    for(unsigned j=0;j<sizeof(names)/sizeof(*names);j++){
        const char *name=names[j];int (*ref)(int)=dlsym(RTLD_DEFAULT,name),(*cand)(int)=get(h,name,argv[1]);
        if(!ref||!cand)return 4;
        for(int c=-1;c<=255;c++){if(ref(c)!=cand(c))return 5;checks++;}
        if(!strcmp(name,"isascii")||!strcmp(name,"toascii"))continue;
        char n[32],internal[32];
        snprintf(n,sizeof(n),"%s_l",name);
        snprintf(internal,sizeof(internal),"__%s_l",name);
        int (*rf)(int,locale_t)=dlsym(RTLD_DEFAULT,n),(*rc)(int,locale_t)=get(h,n,argv[1]);
        if(!rf||!rc||dlsym(h,internal)!=dlsym(h,n)||dlsym(RTLD_DEFAULT,internal)!=dlsym(RTLD_DEFAULT,n))return 6;
        locale_t l=newlocale(LC_CTYPE_MASK,"C",NULL);
        if(!l)return 7;
        for(int c=-1;c<=255;c++){if(rf(c,l)!=rc(c,l))return 8;checks++;}
        freelocale(l);
    }
    printf("%u DSO ownership-checked ctype comparisons\n",checks);
    return 0;
}
