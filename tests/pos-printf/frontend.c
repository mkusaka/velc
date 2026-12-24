#include <stdarg.h>
#include <unistd.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>

#define FORMAT "%2$s:%3$+.3Lf:%1$08x%4$n"
#define ARGS 291u,"value",0x1.001p+0L,&count
static const char expected[]="value:+1.000:00000123";

static int va_stream(FILE *out,const char *format,...) {
 va_list ap; va_start(ap,format);
 int n=vfprintf(out,format,ap);
 va_end(ap); return n;
}
static int va_out(const char *format,...) {
 va_list ap; va_start(ap,format);
 int n=vprintf(format,ap); va_end(ap); return n;
}
static int va_fd(int fd,const char *format,...) {
 va_list ap; va_start(ap,format);
 int n=vdprintf(fd,format,ap);
 va_end(ap); return n;
}
static int va_string(char *out,const char *format,...) {
 va_list ap; va_start(ap,format);
 int n=vsprintf(out,format,ap);
 va_end(ap); return n;
}
static int va_alloc(char **out,const char *format,...) {
 va_list ap; va_start(ap,format);
 int n=vasprintf(out,format,ap);
 va_end(ap); return n;
}
static int matches(const char *out,int n,int count) {
 return out&&n==21&&count==21&&!strcmp(out,expected);
}
int main(void) {
 int count=-1;
 char out[64], *heap=0;
 errno=37;
 int n=sprintf(out,FORMAT,ARGS);
 if(!matches(out,n,count)||errno!=37) return 1;
 count=-1; n=va_string(out,FORMAT,ARGS);
 if(!matches(out,n,count))return 2;
 count=-1; n=asprintf(&heap,FORMAT,ARGS);
 if(!matches(heap,n,count))return 3;
 free(heap);
 count=-1; n=va_alloc(&heap,FORMAT,ARGS);
 if(!matches(heap,n,count))return 4;
 free(heap);
 size_t used=0;
 FILE *file=open_memstream(&heap,&used);
 if(!file)return 5;
 count=-1; n=fprintf(file,FORMAT,ARGS);
 if(n!=21||count!=21||fclose(file)||used!=21||!matches(heap,n,count))return 6;
 free(heap);
 file=open_memstream(&heap,&used);
 if(!file)return 7;
 count=-1; n=va_stream(file,FORMAT,ARGS);
 if(n!=21||count!=21||fclose(file)||used!=21||!matches(heap,n,count))return 8;
 free(heap);
 for(int i=0;i<2;i++){
   int p[2];
   if(pipe(p))return 9;
   count=-1;
   n=i?va_fd(p[1],FORMAT,ARGS):dprintf(p[1],FORMAT,ARGS);
   if(close(p[1])||read(p[0],out,21)!=21||read(p[0],out+21,1)!=0||close(p[0]))return 10;
   out[21]=0;
   if(!matches(out,n,count))return 11;
 }
 char with_dollar[48];
 if(snprintf(with_dollar,sizeof with_dollar,"$ %d %% %s",8,"literal")!=13||strcmp(with_dollar,"$ 8 % literal"))return 12;
 count=-1; errno=0;
 const char *bad="prefix %2$n";
 if(asprintf(&heap,bad,7,&count)!=-1||errno!=EINVAL||count!=-1)return 13;
 const char *limits[]={"%1$+.2147483647d","%1$#.2147483647x"};
 for(int i=0;i<2;i++){
     memset(out,0x5a,sizeof out);
     errno=0;
     n=i?snprintf(out,sizeof out,limits[i],1u):snprintf(out,sizeof out,limits[i],1);
     if(n!=-1||errno!=EOVERFLOW||out[0]||out[1]!=0x5a)return 16;
 }
 count=-1;
 if(printf(FORMAT,ARGS)!=21||count!=21||putchar(10)!=10)return 14;
 count=-1;
 if(va_out(FORMAT,ARGS)!=21||count!=21||putchar(10)!=10)return 15;
 return 0;
}
