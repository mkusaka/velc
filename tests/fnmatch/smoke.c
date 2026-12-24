#include <fnmatch.h>
#include <unistd.h>
#include <stdint.h>
#include <stddef.h>
static unsigned char record[65536];static unsigned used;
static void flush(void){size_t left=used;unsigned char *p=record;while(left){ssize_t t=write(1,p,left);if(t<1)_exit(12);left-=(size_t)t;p+=t;}used=0;}
static void byte(unsigned char x){record[used++]=x;if(used==sizeof record)flush();}
static void data(const char *s){while(*s)byte((unsigned char)*s++);byte(0);}
static void test(const char *a,const char *b){data(a);data(b);for(int f=0;f<32;f++)byte((unsigned char)fnmatch(a,b,f));}
static uint32_t rnd=36019;
static uint32_t random32(void){rnd^=rnd<<13;rnd^=rnd>>17;rnd^=rnd<<5;return rnd;}
static long kernel(long no,long a,long b,long c,long d,long e,long f){
 register long r10 __asm__("r10")=d,r8 __asm__("r8")=e,r9 __asm__("r9")=f;
 __asm__ volatile("syscall":"+a"(no):"D"(a),"S"(b),"d"(c),"r"(r10),"r"(r8),"r"(r9):"rcx","r11","memory");return no;
}
static char *guard(void){
 long p=kernel(9,0,12288,0,0x22,-1,0);
 if(p<0||kernel(10,p+4096,4096,3,0,0,0))_exit(13);
 return (char*)(p+8192);
}
static unsigned width(const char *s){unsigned n=0;while(s[n])n++;return n;}
int main(void){
 const char *pats[]={"", "*", "?", ".", "\\.", ".*", "*.*", "*/.*","a*?", "*ba*a","a?","a**b","//","a/b","a\\/b","*/","x*/a","*/*","a/*/z","[.]","[[]","[]]","[!]","[^]","[]a]","[-a]","[a-]","[a-z]","[a-A]","[A-z]","[a-b-c]","[a\\-z]","[[:alpha:]]","[[:upper:]]","[[:lower:]]","[[:digit:]]","[[:blank:]]","[[:space:]]","[[:cntrl:]]","[[:ascii:]]","[[:word:]]","[[:xdigit:]]","[[:nope:]]","[![:digit:]]","[[.a.]]","[[=a=]]","[![[.a.]]]","[[:alpha:]","[[:]]","[","[a","[a\\","a\\","\\","\\*","[a/b]","[!/]","é","é?","[é]","[à-ÿ]","*é","[\xff]"};
 const char *strs[]={"","a","A","B","b","ab","baaa","abc","0","1",".",".a","/a","a/b","Xa",".b/a","a/.b","a/b/z","a/b/a","a///z","//", "/","/.", "]","[","[a-","a\n"," ","\t","-", "\\","*","é","É","à","ÿ","éa","\xff","\x80","\x7f","_"};
 char *pa=guard(),*st=guard();
 for(unsigned j=0;j<sizeof pats/sizeof(*pats);j++)for(unsigned k=0;k<sizeof strs/sizeof(*strs);k++){
   unsigned a=width(pats[j]),b=width(strs[k]);char *p=pa-a-1,*s=st-b-1;
   for(unsigned i=0;i<=a;i++)p[i]=pats[j][i];
   for(unsigned i=0;i<=b;i++)s[i]=strs[k][i];
   test(p,s);
 }
 static const char chars[]="aaAB./?*[-]\\^!:b=Z";
 static const char txt[]="aaaAA/..z-]\\[Bx";
 for(unsigned k=0;k<35000;k++){
   unsigned a=random32()%26,b=random32()%26;char *p=pa-a-1,*s=st-b-1;
   for(unsigned i=0;i<a;i++)p[i]=chars[random32()%(sizeof chars-1)];
   for(unsigned i=0;i<b;i++)s[i]=txt[random32()%(sizeof txt-1)];
   p[a]=0;s[b]=0;test(p,s);
 }
 for(unsigned k=0;k<25000;k++){
   unsigned z=random32()%24,n=0;char pat[180],str[26];int parts=0;
   for(unsigned j=0;j<z;j++){
     char c="aaaaAAz./b0"[random32()%11];str[j]=c;
     unsigned g=random32()%7;
     if(g==0){pat[n++]='*';parts++;}
     else if(g==1){pat[n++]='?';}
     else if(g==2){pat[n++]='[';pat[n++]=c;pat[n++]=']';}
     else if(g==3){pat[n++]='\\';pat[n++]=c;}
     else{pat[n++]=c;}
   }
   if(parts && k%3==0)pat[n++]='*';
   pat[n]=0;str[z]=0;
   test(pat,str);
 }
 flush();return 0;
}
