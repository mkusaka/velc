#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <locale.h>
#include <pthread.h>
#include <stdint.h>
#include <string.h>
#include <sys/mman.h>
#include <wchar.h>

static wchar_t zeros[22004],deep[22004];
static void *work(void *ignored) {
 (void)ignored;
 static const wchar_t simple[]=L"\x3000\x2002-12.375#";
 static const wchar_t invalid[]=L"\x3000\x2002!..";
 wchar_t *end;
 errno=91;
 if(wcstold(simple,&end)!=-12.375L||*end!='#'||errno!=91)return (void *)1;
 if(wcstod(simple,&end)!=-12.375||*end!='#'||errno!=91)return (void *)2;
 if(wcstof(simple,&end)!=-12.375f||*end!='#'||errno!=91)return (void *)3;
 if(wcstold(invalid,&end)!=0.0L||end!=invalid||errno!=EINVAL)return (void *)4;
 errno=91;
 if(wcstold(zeros,&end)!=12.375L||*end!='!'||errno!=91)return (void *)5;
 if(wcstod(zeros,&end)!=12.375||*end!='!'||errno!=91)return (void *)6;
 if(wcstof(zeros,&end)!=12.375f||*end!='!'||errno!=91)return (void *)7;
 if(wcstold(deep,&end)!=0.0L||*end!='!'||errno!=ERANGE)return (void *)8;
 errno=91;
 if(wcstod(deep,&end)!=0.0||*end!='!'||errno!=ERANGE)return (void *)9;
 errno=91;
 if(wcstof(deep,&end)!=0.0f||*end!='!'||errno!=ERANGE)return (void *)10;
 return 0;
}
int main(void) {
 if(!setlocale(LC_ALL,"C.UTF-8"))return 11;
 for(size_t j=0;j<22000;j++){zeros[j]=L'0';deep[j]=L'1';}
 memcpy(zeros+21990,L"12.375!",sizeof L"12.375!");
 memcpy(deep+21990,L"e-27000!",sizeof L"e-27000!");
 char *g=mmap(0,24576,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(g==MAP_FAILED||mprotect(g+4096,16384,PROT_READ|PROT_WRITE))return 12;
 pthread_attr_t a;pthread_t t;void *r;
 if(pthread_attr_init(&a)||pthread_attr_setstack(&a,g+4096,16384)||pthread_create(&t,&a,work,0)||pthread_join(t,&r))return 13;
 return (int)(uintptr_t)r;
}
