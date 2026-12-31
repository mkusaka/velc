#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <stdio_ext.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <unistd.h>
extern int fpurge(FILE *);
static void ck(int yes){if(!yes)_Exit(8);}
static long bytes(FILE *f){struct stat s;ck(fstat(fileno(f),&s)==0);return (long)s.st_size;}
static void state(const char *tag,FILE *f){
 printf("%s %d %d %d %zu %zu %zu %d %d %ld\n",tag,__freadable(f),__fwritable(f),__flbf(f),__fbufsize(f),__fpending(f),__freadahead(f),!!feof(f),!!ferror(f),bytes(f));
}
int main(void){
 ck(__flbf(stdin)==1);
 printf("standard input %d %d\n",__freadable(stdin),__fwritable(stdin));
 printf("standard output %d %d\n",__freadable(stdout),__fwritable(stdout));
 FILE *f=tmpfile();ck(f!=NULL);
 state("default",f);ck(fputs("discard",f)>=0);state("pending",f);
 ck(__fpurge(f)==0);state("purged",f);
 ck(fputs("0123456789",f)>=0);_flushlbf();state("globally flushed",f);
 rewind(f);
 ck(fgetc(f)=='0'&&ungetc('z',f)=='z');state("cached and pushed",f);
 ck(fpurge(f)==0);state("purged cache",f);
 ck(fgetc(f)==EOF&&feof(f));__fseterr(f);ck(__fpurge(f)==0);state("status retained",f);
 clearerr(f);
 printf("locking %d %d %d\n",__fsetlocking(f,FSETLOCKING_QUERY),__fsetlocking(f,FSETLOCKING_INTERNAL),__fsetlocking(f,FSETLOCKING_BYCALLER));
 errno=179;
 ck(__fsetlocking(f,FSETLOCKING_BYCALLER)==0 && errno==179);
 ck(__fsetlocking(f,FSETLOCKING_QUERY)==0 && errno==179);
 ck(fclose(f)==0);
 f=tmpfile();ck(f!=NULL);setlinebuf(f);state("line",f);
 ck(fputs("line\n",f)>=0);state("line flushed",f);
 ck(fclose(f)==0);
 for(unsigned sz=7;sz<=9;++sz){
  char buf[64];
  f=tmpfile();ck(f!=NULL);setbuffer(f,buf,sz);state("boundary",f);ck(fclose(f)==0);
 }
 {
  char buf[64];f=tmpfile();ck(f!=NULL);
  setbuffer(f,buf,sizeof buf);state("caller",f);ck(fputs("hi",f)>=0);state("caller pending",f);ck(fclose(f)==0);
 }
 f=tmpfile();ck(f!=NULL);setbuffer(f,NULL,42);state("unbuffered",f);
 ck(fputs("hi",f)>=0);state("unbuffered output",f);ck(fclose(f)==0);
 return 0;
}
