#define _GNU_SOURCE
#include <errno.h>
#include <langinfo.h>
#include <limits.h>
#include <locale.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
static uint64_t entries;
static int failed;
static void put(unsigned x){if(putchar((int)x)==EOF)failed=1;}
static void string(const char *s){
  if(!s){failed=1;return;}
  while(*s)put((unsigned char)*s++);
  put(0);entries++;
}
static void descriptor(void){
  errno=113;
  const struct lconv *v=localeconv();
  if(!v||localeconv()!=v||errno!=113){failed=1;return;}
  const char * const data[]={v->decimal_point,v->thousands_sep,v->grouping,v->int_curr_symbol,
   v->currency_symbol,v->mon_decimal_point,v->mon_thousands_sep,v->mon_grouping,v->positive_sign,v->negative_sign};
  const char state[]={v->int_frac_digits,v->frac_digits,v->p_cs_precedes,v->p_sep_by_space,
    v->n_cs_precedes,v->n_sep_by_space,v->p_sign_posn,v->n_sign_posn,v->int_p_cs_precedes,
    v->int_p_sep_by_space,v->int_n_cs_precedes,v->int_n_sep_by_space,v->int_p_sign_posn,v->int_n_sign_posn};
  if(strcmp(data[0],"."))failed=1;
  for(unsigned i=0;i<10;i++){if(i&&data[i][0])failed=1;string(data[i]);}
  for(unsigned i=0;i<14;i++){if(state[i]!=CHAR_MAX)failed=1;put((unsigned char)state[i]);}
}
static void item(nl_item i,locale_t l){
  errno=113;
  const char *v=l?nl_langinfo_l(i,l):nl_langinfo(i);
  if(errno!=113)failed=1;
  string(v);
}
static void all(locale_t l){
  item(CODESET,l);
  for(int group=0;group<6;group++)for(unsigned i=0;i<65536;i++)item((group<<16)|(int)i,l);
  uint32_t rand=0xe58bc11du;
  for(unsigned j=0;j<8192;j++){
    rand^=rand<<13;rand^=rand>>17;rand^=rand<<5;
    // Exclude negative-category NL_LOCALE_NAME extension's undefined reference input.
    if((rand&0xffffu)!=0xffffu)item((int)rand,l);
  }
}
static void errors(locale_t l){
 const int edge[]={INT_MIN,INT_MAX,-1000,0,1,2,64,256,4096};
 for(unsigned i=0;i<sizeof edge/sizeof *edge;i++){
   string(strerror_l(edge[i],l)); string(strsignal(edge[i]));
 }
 for(int i=-25;i<=255;i++){string(strerror_l(i,l));string(strsignal(i));}
}
static void *thread(void *ptr){
 locale_t c=(locale_t)ptr;
 item(CODESET,0);
 if(!uselocale(c)){failed=1;return 0;}
 item(CODESET,0);
 item(NL_LOCALE_NAME(LC_CTYPE),0);
 descriptor();
 uselocale(LC_GLOBAL_LOCALE);
 return 0;
}
int main(void){
 locale_t c=newlocale(LC_ALL_MASK,"C",0),u=newlocale(LC_ALL_MASK,"C.UTF-8",0);
 if(!c||!u)return 1;
 for(int i=0;i<3;i++){
   const char *loc=i==0?"C":i==1?"POSIX":"C.UTF-8";
   if(!setlocale(LC_ALL,loc))return 2;
   descriptor();all(0);all(i==2?u:c);errors(i==2?u:c);
 }
 if(!uselocale(c)||strcmp(nl_langinfo(CODESET),"ASCII")||
    strcmp(nl_langinfo_l(CODESET,u),"UTF-8"))return 3;
 pthread_t t;
 if(pthread_create(&t,0,thread,c)||pthread_join(t,0))return 4;
 item(CODESET,0);
 uselocale(LC_GLOBAL_LOCALE);
 item(CODESET,0);
 printf("%llu\n",(unsigned long long)entries);
 return failed;
}
