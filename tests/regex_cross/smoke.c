#include <regex.h>
#include <stdio.h>
static const char *pat[]={
 "(a|aa)*", "(aa|a)*", "(a?)*", "((ab)?)*", "(a*)*", "(a*|b?)*",
 "((a)?|b)*", "(a+)(a*)", "((aa)?a?)*", "((a)|(aa))*", "(a|ab)(b?)",
 "(a*)(a+)?", "((a|b){1,3})(a*)", "^(a|aa)?(a*)$", "(((a))?b?)*"
};
static const char *bre[]={
 "a*b*", "^a*b$", "\\(aa*\\)\\1", "[ab]*a", "\\(aa*\\)b\\1", "a\\{1,3\\}b*", "\\(a\\)\\{0,2\\}", "[[:lower:]][^b]", "^\\(a*\\)$"
};
int main(void){
 for(int grammar=0;grammar<2;grammar++)
 for(size_t p=0;p<(grammar?sizeof bre/sizeof *bre:sizeof pat/sizeof *pat);p++){
  regex_t r;if(regcomp(&r,grammar?bre[p]:pat[p],grammar?0:REG_EXTENDED))return 1;
  for(unsigned m=0;m<63;m++){
   unsigned k=m+1, len=0;char s[7];
   for(;k>1;k>>=1)s[len++]=k&1?'b':'a';
   s[len]=0;
   regmatch_t out[6];
   for(int j=0;j<6;j++)out[j]=(regmatch_t){-9,-9};
   int code=regexec(&r,s,6,out,0);printf("%d:%zu:%u:%d",grammar,p,m,code);
   for(int j=0;j<6;j++)printf(":%ld,%ld",(long)out[j].rm_so,(long)out[j].rm_eo);
   puts("");
  }
  regfree(&r);
 }
}
