#define _GNU_SOURCE 1
#include <netdb.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <errno.h>
#include <locale.h>
#include <string.h>
#undef h_errno
extern int h_errno;
static void *work(void *input){
    int *p=__h_errno_location();
    if(p==&h_errno||*p!=0)return (void *)1;
    *p=*(int *)input;
    if(p!=__h_errno_location()||*p!=*(int *)input||h_errno!=23)return (void *)2;
    herror("worker");
    return NULL;
}
int main(void){
    if(__h_errno_location()!=&h_errno||h_errno!=0)return 1;
    h_errno=23;
    int a=2,b=4;pthread_t first,second;void *p,*q;
    pthread_attr_t attr;void *stack=NULL;
    if(posix_memalign(&stack,4096,65536)||pthread_attr_init(&attr)||
       pthread_attr_setstack(&attr,stack,65536))return 2;
    if(pthread_create(&first,NULL,work,&a)||pthread_create(&second,&attr,work,&b)||
       pthread_join(first,&p)||pthread_join(second,&q)||p||q||h_errno!=23)return 3;
    pthread_attr_destroy(&attr);free(stack);
    for(int lc=0;lc<2;lc++){
        if(lc&&!setlocale(LC_ALL,"C.UTF-8"))return 4;
        for(int i=-1;i<=5;i++){
            errno=93;
            const char *s=hstrerror(i);
            printf("%d:%s:%d\n",i,s,errno);
        }
    }
    h_errno=HOST_NOT_FOUND;herror(NULL);
    h_errno=TRY_AGAIN;herror("");
    h_errno=NO_RECOVERY;herror("local");
    h_errno=NO_DATA;herror("status");
    h_errno=0;herror("zero");
    return 0;
}
