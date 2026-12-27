#define _GNU_SOURCE
#include <locale.h>
#include <langinfo.h>
#include <limits.h>
#include <stddef.h>
#include <stdlib.h>
#include <wchar.h>
#include <unistd.h>
#include <stdint.h>
#include <errno.h>
#include <string.h>
_Static_assert(sizeof(struct lconv)==96,"LP64 lconv");
_Static_assert(offsetof(struct lconv,int_frac_digits)==80,"lconv flags offset");
/* The allocator of the library itself, as a malloc of the program is not
 * called. musl has no such names, and only velc runs the part that needs them. */
extern __attribute__((weak)) void *__real___velc_malloc(size_t);
extern __attribute__((weak)) void __real___velc_free(void *);
/* A weak name takes nothing out of an archive; this one does. */
void *(*volatile allocator)(size_t)=malloc;
static unsigned inject, frees;
void *__wrap___velc_malloc(size_t n){if(inject){inject=0;errno=ENOMEM;return NULL;}return __real___velc_malloc(n);}
void __wrap___velc_free(void *p){frees++;__real___velc_free(p);}
static uint64_t b[4096],cases;static unsigned used;
static void flush(void){size_t n=used*sizeof *b;char*p=(char*)b;while(n){ssize_t k=write(1,p,n);if(k<=0)_exit(18);p+=k;n-=(size_t)k;}used=0;}
static void o(uint64_t x){b[used++]=x;if(used==4096)flush();}
static void str(const char *s){if(!s)_exit(13);while(*s)o((unsigned char)*s++);o(0);cases++;}
static void info(locale_t l){
 for(int cat=0;cat<6;cat++){
   str(nl_langinfo_l(NL_LOCALE_NAME(cat),l));
   for(int i=0;i<53;i++)str(nl_langinfo_l((cat<<16)|i,l));
 }
 str(nl_langinfo_l(CODESET,l));
}
static void active(void){
 o(MB_CUR_MAX);str(nl_langinfo(CODESET));str(nl_langinfo(NL_LOCALE_NAME(LC_CTYPE)));
 mbstate_t st={0};wchar_t c=0;errno=177;const char *s="\xc3\xa9";
 o(mbrtowc(&c,s,2,&st));o((uint64_t)c);o((uint64_t)errno);
 char dst[4]={0};o(wcrtomb(dst,L'é',&st));o((uint64_t)errno);
 for(unsigned i=0;i<4;i++)o((unsigned char)dst[i]);
}
int main(int argc,char **argv){
 (void)argv;
 if(argc>1){
   if(!setlocale(LC_ALL,"C"))return 31;
   locale_t utf=newlocale(LC_ALL_MASK,"C.UTF-8",NULL);
   if(!utf||uselocale(utf)!=LC_GLOBAL_LOCALE)return 32;
   /* As in musl, any well-formed name is a UTF-8 locale that keeps its name. */
   const char *name=setlocale(LC_CTYPE,"fr_FR.UTF-8");
   if(!name||strcmp(name,"fr_FR.UTF-8")||MB_CUR_MAX!=4||uselocale(NULL)!=utf)return 33;
   if(uselocale(LC_GLOBAL_LOCALE)!=utf||MB_CUR_MAX!=4||uselocale(utf)!=LC_GLOBAL_LOCALE)return 42;
   if(strcmp(setlocale(LC_ALL,NULL),"fr_FR.UTF-8;C;C;C;C;C")||!setlocale(LC_ALL,"C"))return 43;
   locale_t ja=newlocale(LC_CTYPE_MASK,"ja_JP.UTF-8",NULL);
   if(!ja||strcmp(nl_langinfo_l(NL_LOCALE_NAME(LC_CTYPE),ja),"ja_JP.UTF-8")||uselocale(NULL)!=utf)return 34;
   freelocale(ja);
   /* Without memory for a new name the character type falls back to C.UTF-8. */
   inject=1;
   if(newlocale(LC_CTYPE_MASK,"xx_UNSEEN",utf)!=utf||inject)return 44;
   locale_t dup=duplocale(utf);
   if(!dup||dup==utf)return 36;
   if(newlocale(LC_CTYPE_MASK,"fr_FR.UTF-8",dup)!=dup||strcmp(nl_langinfo_l(NL_LOCALE_NAME(LC_CTYPE),dup),"fr_FR.UTF-8"))return 37;
   if(nl_langinfo_l(CODESET,dup)[0]!='U'||uselocale(NULL)!=utf)return 38;
   inject=1;
   errno=0;if(duplocale(LC_GLOBAL_LOCALE)||errno!=ENOMEM||inject||uselocale(NULL)!=utf)return 39;
   if(uselocale(LC_GLOBAL_LOCALE)!=utf||MB_CUR_MAX!=1)return 35;
   unsigned before=frees;
   freelocale(utf);if(frees!=before)return 40;
   freelocale(dup);if(frees!=before+1)return 41;
   return 0;
 }
 str(setlocale(LC_ALL,NULL));o(uselocale(NULL)==LC_GLOBAL_LOCALE);
 active();
 locale_t c=newlocale(LC_ALL_MASK,"C",NULL),u=newlocale(LC_ALL_MASK,"C.UTF-8",NULL);
 if(!c||!u||c==u)return 21;
 o(c==newlocale(LC_ALL_MASK,"POSIX",NULL));o(u==newlocale(LC_ALL_MASK,"C.UTF-8",NULL));
 info(c);info(u);
 /*
  * Compare selector identity only within this process: C does not
  * promise numeric pointer equality across independently linked ELFs.
  */
 o(uselocale(u)==LC_GLOBAL_LOCALE);o(uselocale(NULL)==u);
 active();str(setlocale(LC_ALL,"C"));active();
 o(uselocale(c)==u);active();str(setlocale(LC_ALL,"C.UTF-8"));active();
 o(uselocale(LC_GLOBAL_LOCALE)==c);active();
 locale_t saved=duplocale(LC_GLOBAL_LOCALE);
 o(saved&&saved!=u&&saved!=c);str(nl_langinfo_l(CODESET,saved));
 str(setlocale(LC_CTYPE,"C"));str(nl_langinfo_l(CODESET,saved));active();
 o(newlocale(LC_CTYPE_MASK,"POSIX",saved)==saved);str(nl_langinfo_l(CODESET,saved));freelocale(saved);
 for(unsigned mask=0;mask<64;mask++){
   for(unsigned id=0;id<3;id++){
     const char *name=id==0?"C":id==1?"C.UTF-8":"";
     locale_t a=newlocale((int)mask,name,NULL);
     locale_t a2=newlocale((int)mask,name,u);
     locale_t d=duplocale(a2);
     if(!a||!a2||!d)return 22;
     str(nl_langinfo_l(CODESET,a));str(nl_langinfo_l(CODESET,a2));str(nl_langinfo_l(CODESET,d));
     for(unsigned j=0;j<6;j++)str(nl_langinfo_l(NL_LOCALE_NAME(j),a2));
     o(uselocale(a2)==LC_GLOBAL_LOCALE);active();o(uselocale(LC_GLOBAL_LOCALE)==a2);
     freelocale(d);freelocale(a2);freelocale(a);
   }
 }
 struct lconv *x=localeconv();
 str(x->decimal_point);str(x->thousands_sep);str(x->grouping);str(x->int_curr_symbol);
 str(x->currency_symbol);str(x->mon_decimal_point);str(x->mon_thousands_sep);str(x->mon_grouping);
 str(x->positive_sign);str(x->negative_sign);
 const unsigned char *data=(const unsigned char*)x;
 for(unsigned j=80;j<94;j++)o(data[j]);
 o(cases);flush();return 0;
}
