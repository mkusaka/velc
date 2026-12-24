#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <locale.h>
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <wchar.h>

enum { N=8, LOOPS=1512, WIDTH=5 };
static FILE *shared;
static atomic_int ready, progressed;
static int tids[N];
static void check(int ok,const char *what){
    if(!ok){dprintf(2,"%s errno=%d\n",what,errno);_Exit(3);}
}
static void *worker(void *ptr){
    unsigned slot=(unsigned)(uintptr_t)ptr;
    tids[slot]=gettid();
    check(tids[slot]>0,"worker tid");
    if (ftrylockfile(shared)==0) _Exit(4); /* caller holds across rendezvous */
    atomic_fetch_add_explicit(&ready,1,memory_order_release);
    for(unsigned j=0;j<LOOPS;++j){
        flockfile(shared);
        check(ftrylockfile(shared)==0,"recursive trylock");
        flockfile(shared);
        unsigned char row[WIDTH]={0xfb,(unsigned char)slot,(unsigned char)j,(unsigned char)(j>>8),0xff};
        for(unsigned i=0;i<WIDTH;++i)check(fputc(row[i],shared)==row[i],"paired stream byte");
        funlockfile(shared);funlockfile(shared);funlockfile(shared);
        atomic_fetch_add_explicit(&progressed,1,memory_order_relaxed);
    }
    return ptr;
}
static void *short_worker(void *token) {
    check(gettid()>0,"fresh lifetime tid");
    flockfile(shared);
    check(ftrylockfile(shared)==0,"fresh lifetime trylock");
    funlockfile(shared);funlockfile(shared);
    return token;
}
static void completion(pid_t p,int code){
    int status=-1;
    check(p>0&&waitpid(p,&status,0)==p&&WIFEXITED(status)&&WEXITSTATUS(status)==code,"fork exit");
}
static void check_cache(FILE *f){
    const unsigned char data[]={0,16,255,9};
    check(fwrite(data,1,sizeof data,f)==sizeof data,"one-byte sentinel seed");
    rewind(f);
    check(fgetc(f)==0,"raw zero byte");
    check(ungetc(0xfe,f)==0xfe&&fgetc(f)==0xfe&&fgetc(f)==16&&fgetc(f)==255&&fgetc(f)==9,"pushback/cache order");
    check(fgetc(f)==EOF&&feof(f)&&!ferror(f),"EOF retains state");
}
static void wide(void){
    check(setlocale(LC_ALL,"C.UTF-8")!=NULL,"wide test locale");
    int p[2];check(pipe(p)==0,"private wide input pipe");
    const char chars[]="\xce\xb2\xe2\x82\xac";
    check(write(p[1],chars,sizeof chars-1)==(ssize_t)(sizeof chars-1)&&close(p[1])==0,"seed UTF-8");
    FILE *f=fdopen(p[0],"r");check(f!=NULL&&fwide(f,1)>0,"wide ownership");
    check(fgetwc(f)==0x3b2&&ungetwc(0x20ac,f)==0x20ac&&fgetwc(f)==0x20ac&&fgetwc(f)==0x20ac,"wide pushback and byte cache");
    check(fgetwc(f)==WEOF&&!ferror(f)&&fclose(f)==0,"wide EOF");
}
int main(int argc,char **argv){
    if(argc==2&&strcmp(argv[1],"exec-child")==0){
        FILE *f=tmpfile();check(f!=NULL,"post fork exec file");check_cache(f);
        check(fclose(f)==0,"post fork exec close");return 37;
    }
    if(argc==2&&strcmp(argv[1],"pthread-exit")==0){
        check(fputs("last-thread-flush",stdout)>=0,"last thread pending output");pthread_exit(NULL);
    }
    shared=tmpfile();check(shared!=NULL,"private stream");
    pid_t child=fork();
    if(child==0){check_cache(shared);_Exit(31);}
    completion(child,31);
    check(ftruncate(fileno(shared),0)==0&&fseek(shared,0,SEEK_SET)==0,"reset inherited file");
    pthread_t threads[N];
    flockfile(shared);
    for(unsigned i=0;i<N;++i)check(pthread_create(&threads[i],NULL,worker,(void *)(uintptr_t)i)==0,"create worker");
    struct timespec delay={.tv_sec=0,.tv_nsec=1000000};
    while(atomic_load_explicit(&ready,memory_order_acquire)!=N)nanosleep(&delay,NULL);
    check(atomic_load_explicit(&progressed,memory_order_relaxed)==0,"workers must not bypass file lock");
    child=fork();
    if(child==0){char *args[]={argv[0],"exec-child",NULL};execv(argv[0],args);_Exit(90);}
    completion(child,37);
    funlockfile(shared);
    for(unsigned i=0;i<N;++i){
        void *out=0;
        check(pthread_join(threads[i],&out)==0&&(uintptr_t)out==i,"join worker");
        for(unsigned j=0;j<i;++j)check(tids[j]!=tids[i],"unique live kernel tid");
    }
    check(atomic_load_explicit(&progressed,memory_order_relaxed)==N*LOOPS,"all contending waiters woke");
    rewind(shared);
    unsigned char seen[N][LOOPS]={{0}};
    for(unsigned i=0;i<N*LOOPS;++i){
        unsigned char r[WIDTH];
        check(fread(r,1,sizeof r,shared)==sizeof r,"read stream record");
        unsigned j=(unsigned)r[2]+256u*r[3];
        check(r[0]==0xfb&&r[4]==0xff&&r[1]<N&&j<LOOPS&&!seen[r[1]][j],"owned record has no interleaving");
        seen[r[1]][j]=1;
    }
    check(fgetc(shared)==EOF&&feof(shared)&&!ferror(shared),"shared EOF");
    for(unsigned i=0;i<32;++i){
        pthread_t t;void *out=0;
        check(pthread_create(&t,NULL,short_worker,(void *)(uintptr_t)i)==0&&pthread_join(t,&out)==0&&(uintptr_t)out==i,"repeated TCB lifetimes");
    }
    check(fclose(shared)==0,"close shared stream");
    wide();
    puts("12096 recursive/contended FILE records; single/multi fork, exec, 32 TCB lifetimes and wide cursor exact");
    return 0;
}
