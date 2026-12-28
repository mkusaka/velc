#define _GNU_SOURCE
#include <errno.h>
#include <fnmatch.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
static const char *p[]={"","?","??","*","*?","?*","*?*","*a","*a*","a*","é","É","Δ","[é]","[À-Ö]","[á-ü]",
 "[![:alpha:]]","[[:alpha:]]","[[:upper:]]","[[:lower:]]","[[:blank:]]","[[:space:]]","[[:digit:]]","[[:print:]]","[[:cntrl:]]",
 "[[:alnum:]]","[[:graph:]]","[[:punct:]]","[[:xdigit:]]","\\" "é","[é-å]","[à-éx]","[a-é]","[=[.e.]=]","[[:broken]]",
 "[!]", "[", "[abc", "foo/??","foo\\/?","*/.*","*/?","[α-ω]","[!α-ω]","*?*é","?[é]*","[é/é]",
 "a*?*a","a*?a","[ÿ-ÿ]","[\xff]", "\xff","*\xff","[\xc3-\xff]","[[:alpha:]é-ö]","*[[:alpha:]]*","[2[::]]*[/\xac][^0]0*","*[/\xac]a*"};
static const char *s[]={"","a","A","b","é","É","ß","Ɑ","ɑ","éé","aé","éa","aaé","Δ","δ","Ω","ς","σ","中",
 "🐈","\t","\x7f"," ","　","9","٢","Ａ","ａ","􏿿","𐐀","𐐨","ÿ","\xff","\xc3","\xc0\xaf","\x80","a\xff""a","\xff""é","\xff""a","é\xff","/a","é/","foo/é","foo/éé","foo/.é",".é","foo//é","a/é","foo/\xff","é","à","å","x","2/a"};
int main(void){
 size_t page=(size_t)sysconf(_SC_PAGESIZE);
 char *m=mmap(0,4*page,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(m==MAP_FAILED||mprotect(m,page,PROT_READ|PROT_WRITE)||mprotect(m+2*page,page,PROT_READ|PROT_WRITE))return 1;
 for(unsigned l=0;l<2;l++){
   if(!setlocale(LC_ALL,l?"C.UTF-8":"C"))return 2;
   for(unsigned i=0;i<sizeof p/sizeof *p;i++)for(unsigned j=0;j<sizeof s/sizeof *s;j++){
      char *a=m+page-strlen(p[i])-1,*b=m+3*page-strlen(s[j])-1;
      strcpy(a,p[i]);strcpy(b,s[j]);
      for(int f=0;f<32;f++){
        if(l && (f&FNM_PATHNAME) && (p[i][p[i][0]=='*' ? 1 : 0]==(char)0xff)){if(putchar(0)==EOF)return 3;continue;}
        errno=73;int r=fnmatch(a,b,f);
        if(putchar((r?128:0)|(errno&127))==EOF)return 3;
      }
   }
 }
 return munmap(m,4*page)!=0;
}
