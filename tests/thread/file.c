#define _GNU_SOURCE
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <errno.h>
static _Atomic int step;
static FILE *s;
static void *other(void *x){
 (void)x;
 if(ftrylockfile(s)==0){funlockfile(s);atomic_store(&step,-1);return NULL;}
 atomic_store(&step,1);
 if(fprintf(s,"other\n")!=6){atomic_store(&step,-2);return NULL;}
 atomic_store(&step,2);
 for(int i=0;i<100;i++)if(fprintf(s,"%s:%02d\n","B",i)!=5)return (void *)1;
 return NULL;
}
int main(int argc,char **argv){
 if(argc!=2)return 1;
 s=fopen(argv[1],"w+");char buf[1024];
 if(!s||setvbuf(s,buf,_IOFBF,sizeof buf))return 2;
 flockfile(s);
 if(ftrylockfile(s)!=0)return 3;
 pthread_t th;if(pthread_create(&th,0,other,0))return 4;
 while(!atomic_load(&step)){}
 if(atomic_load(&step)!=1)return 5;
 funlockfile(s);
 if(fputs_unlocked("main",s)<0||putc_unlocked('\n',s)!='\n')return 6;
 if(atomic_load(&step)!=1)return 7;
 funlockfile(s);
 for(int i=0;i<100;i++)if(fprintf(s,"%s:%02d\n","A",i)!=5)return 8;
 void *status;if(pthread_join(th,&status)||status||atomic_load(&step)!=2)return 9;
 rewind(s);
 char ln[12];
 if(!fgets(ln,sizeof ln,s)||strcmp(ln,"main\n"))return 10;
 int other_line=0,counts[2]={0,0};
 while(fgets(ln,sizeof ln,s)){
   if(!strcmp(ln,"other\n")){other_line++;continue;}
   if(strlen(ln)!=5||ln[1]!=':'||ln[4]!='\n'||(ln[0]!='A'&&ln[0]!='B'))return 11;
   const int k=ln[0]-'A';
   if(ln[2]!='0'+counts[k]/10||ln[3]!='0'+counts[k]%10)return 12;
   counts[k]++;
 }
 if(other_line!=1||counts[0]!=100||counts[1]!=100||ferror(s)||!feof(s))return 13;
 clearerr(s);
 if(fseek(s,0,99)!=-1||errno!=EINVAL||ftrylockfile(s)!=0)return 14;
 funlockfile(s);
 if(fclose(s)||unlink(argv[1]))return 15;
 puts("recursive owner, contention, unlocked and normal records PASS");
 return 0;
}
