#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#ifdef OWNER
#include <dlfcn.h>
#include <sys/stat.h>
static int owned(const void *p,const char *file){
 Dl_info d;struct stat a,b;
 return dladdr(p,&d)&&!stat(d.dli_fname,&a)&&!stat(file,&b)&&a.st_dev==b.st_dev&&a.st_ino==b.st_ino;
}
#endif
static int stop=-1, grow;
void *__real_malloc(size_t);
void *__real_realloc(void *,size_t);
void *__wrap_malloc(size_t n){if(stop==0){errno=ENOMEM;return NULL;}if(stop>0)--stop;return __real_malloc(n);}
void *__wrap_realloc(void *p,size_t n){if(grow){errno=ENOMEM;return NULL;}return __real_realloc(p,n);}
static void check(int p,int n){if(!p){fprintf(stderr,"failure=%d errno=%d\n",n,errno);exit(n);}}
static void data(const char *what,const void *p,size_t n){
 const unsigned char *a=p; printf("%s:",what);
 for(size_t i=0;i<n;i++){printf("%02x",a[i]);}
 puts("");
}
int main(int argc,char **argv){
#ifdef OWNER
 check(argc>1 && owned((void *)fmemopen,argv[1]) && owned((void *)open_memstream,argv[1]),39);
#else
 (void)argv;
#endif
 char slot[12]="hello";char *dyn=NULL;size_t len=99;
 FILE *m=open_memstream(&dyn,&len);
 check(m&&dyn&&len==0&&dyn[0]==0,40);
 check(putc('a',m)=='a'&&fputs("bc",m)>=0,41);
 printf("dpend:%ld,%zu\n",ftell(m),len);
 check(fflush(m)==0&&len==3,42); data("dyn",dyn,4);
 errno=0;int fd=fileno(m);printf("dfd:%d,%d\n",fd,errno);
 check(fseek(m,2,SEEK_CUR)==0&&fputc('z',m)=='z',43);
 check(fflush(NULL)==0&&len==6,44);data("hole",dyn,7);
 check(fseek(m,0,SEEK_SET)==0&&fputs("Q",m)>=0&&fflush(m)==0,45);data("overwrite",dyn,7);printf("published:%zu\n",len);
 errno=0;int s=fseek(m,-100,SEEK_CUR);printf("invalid:%d,%d,%ld\n",s,errno,ftell(m));
 check(fclose(m)==0,46);free(dyn);
 FILE *f=fmemopen(slot,sizeof slot,"r+");check(!!f,47);
 check(fputc('H',f)=='H'&&fseek(f,0,SEEK_SET)==0,48);
 char b[12];check(fread(b,1,5,f)==5,49);data("update",b,5);
 check(ungetc('X',f)=='X',50);printf("unget-pos:%ld\n",ftell(f));
 check(fgetc(f)=='X'&&fseek(f,0,SEEK_CUR)==0&&ftell(f)==5,51);
 fclose(f);
 f=fmemopen(slot,sizeof slot,"a+");check(!!f,52);printf("append-start:%ld\n",ftell(f));
 check(fseek(f,0,SEEK_SET)==0&&fgetc(f)=='H'&&fseek(f,0,SEEK_CUR)==0&&fputs("104",f)>=0&&fflush(f)==0,53);
 printf("append-end:%ld\n",ftell(f));data("append",slot,10);fclose(f);
 f=fmemopen(NULL,5,"w+");check(!!f,54); check(fputs("abc",f)>=0&&fseek(f,0,SEEK_SET)==0,55);
 size_t k=fread(b,1,sizeof b,f);printf("owned:%zu,%d\n",k,feof(f));data("owned-data",b,3);
 check(fclose(f)==0,56);
 for(int mode=0;mode<2;mode++){
  char fixed[5]="####"; f=fmemopen(fixed,sizeof fixed,mode?"w+":"w");check(!!f,73);
  check(fputs("abcdefg",f)>=0&&ftell(f)==7,74);
  errno=0;int flushed=fflush(f);int e=errno;
  printf("fixed-cap:%d,%d,%d,%ld,%d\n",mode,flushed,e,ftell(f),ferror(f));data("fixed-data",fixed,5);
  check(fclose(f)==0,75);
 }
 f=fmemopen(slot,0,"r");check(!!f,57);int c=fgetc(f);printf("zero:%d,%d\n",c,feof(f));fclose(f);
#ifndef OWNER
 if(argc>1){
  // Without memory: what the caller gets, and what is left of its variables.
  for (int n=0;n<3;n++){
   dyn=(char *)(uintptr_t)8;len=9;errno=0;stop=n;m=open_memstream(&dyn,&len);stop=-1;
   printf("deny:%d,%d,%d,%d,%zu\n",n,!!m,errno,dyn==(char *)(uintptr_t)8,len);
   if(m){check(!fclose(m),62);free(dyn);}
  }
  char fixed[8]="stable";errno=0;stop=0;f=fmemopen(fixed,sizeof fixed,"w+");stop=-1;
  printf("deny-fixed:%d,%d\n",!!f,errno);data("deny-fixed-data",fixed,8);
  m=open_memstream(&dyn,&len);check(!!m,66);
  check(fputs("first",m)>=0,67);
  grow=1;errno=0;int r=fflush(m);int e=errno;grow=0;
  printf("grow:%d,%d,%d,%zu,%d,%ld\n",r,e,ferror(m),len,dyn[0],ftell(m));
  clearerr(m);errno=0;r=fflush(m);printf("again:%d,%d,%zu\n",r,errno,len);
  check(fputs("second",m)>=0,68);r=fflush(m);printf("more:%d,%zu\n",r,len);data("more-data",dyn,len+1);
  check(!fclose(m),70);free(dyn);
 }
#endif
}
