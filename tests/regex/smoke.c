#include <regex.h>
#include <locale.h>
#include <stdio.h>
#include <string.h>
struct C{const char *p,*s;int c,e;};
static const struct C cases[]={
 {"a|ab","zab",1,0},{"(a|ab)(b?)","ab",1,0},{"(a*)(a*)","aaa",1,0},
 {"((ab)|a)+","aba",1,0},{"(ab){2,3}","abababx",1,0},{"((a?)*)","aaa",1,0},
 {"(a|aa)*","aa",1,0},{"(aa|a)*","aa",1,0},{"^(ab)?c$","c",1,0},
 {"^x.*$","q\nxzy\np",5,0},{"^x.*$","xzy",5,REG_NOTBOL},
 {"[^A-c]","bD",3,0},{"[[:alpha:]][[:digit:]]","--x3",1,0},
 {"a\\(b*\\)c","aabbc",0,0},{"x\\{2,4\\}","-xxxxx",0,0},
 {"[[.a.]]","a",1,0},{"[[=a=]]","a",1,0},{"[a-b-c]","c",1,0},{"a?","",1,0},{"a|","z",1,0},{"","xx",1,0},{"[","x",1,0},
 {"(","x",1,0},{"[z-a]","x",1,0},{"[[:nonsense:]]","x",1,0},
 {"a\\","x",1,0},{"*a","x",1,0},{"a{6,3}","x",1,0},
 {"a{2","x",1,0},{"a+","AAAA",REG_EXTENDED|REG_ICASE|REG_NOSUB,0}
};
int main(void){
 for(int l=0;l<2;l++){
  if(!setlocale(LC_ALL,l?"C.UTF-8":"C"))return 2;
  for(size_t i=0;i<sizeof cases/sizeof *cases;i++){
   regex_t r;memset(&r,0,sizeof r);regmatch_t m[5];
   for(int j=0;j<5;j++)m[j]=(regmatch_t){-99,-99};
   int c=regcomp(&r,cases[i].p,cases[i].c);
   printf("%zu:%d",i,c);
   if(!c){
    int e=regexec(&r,cases[i].s,5,m,cases[i].e);
    printf(":%zu:%d",r.re_nsub,e);
    for(int j=0;j<5;j++)printf(":%ld,%ld",(long)m[j].rm_so,(long)m[j].rm_eo);
    regfree(&r);
   }
   puts("");
  }
 }
 return 0;
}
