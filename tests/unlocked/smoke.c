#define _GNU_SOURCE
#include <stdio.h>
#include <fcntl.h>
#include <errno.h>
#include <unistd.h>
#include <stdint.h>
#include <string.h>

static long sys6(long n,long a,long b,long c,long d,long e,long f){
    register long r10 __asm__("r10")=d;
    register long r8 __asm__("r8")=e;
    register long r9 __asm__("r9")=f;
    long ret;
    __asm__ volatile("syscall":"=a"(ret):"a"(n),"D"(a),"S"(b),"d"(c),"r"(r10),"r"(r8),"r"(r9):"rcx","r11","memory");
    return ret;
}
int main(int argc,char **argv){
    if(argc!=2 || getchar_unlocked()!='A')return 10;
    const char *path=argv[1];
    FILE *s=fopen(path,"w+xbe");
    if(!s)return 11;
    if(sys6(72,fileno_unlocked(s),1,0,0,0,0)!=1)return 12;
    if(fputs_unlocked("start\n",s)<0||fputc_unlocked(0xff,s)!=255||putc_unlocked('Q',s)!='Q'||fprintf(s,"%03d\n",17)!=4)return 13;
    if(fwrite_unlocked("partial",2,3,s)!=3||fflush_unlocked(s)!=0||fclose(s)!=0)return 14;
    errno=0;
    if(fopen(path,"wx")!=NULL||errno!=EEXIST)return 15;
    s=fopen(path,"rb");
    if(!s ||ferror_unlocked(s)||feof_unlocked(s))return 16;
    unsigned char b[32];
    memset(b,0xdd,sizeof(b));
    if(fgets_unlocked((char *)b,1,s)!=(char *)b || b[0]!=0 || b[1]!=0xdd)return 17;
    if(fgets_unlocked((char *)b,7,s)!=(char *)b || memcmp(b,"start\n\0",7) ||b[7]!=0xdd)return 18;
    if(fgetc_unlocked(s)!=255 || getc_unlocked(s)!='Q')return 19;
    if(fread_unlocked(b,4,3,s)!=2 || memcmp(b,"017\npartia",10) || b[10]!=0xdd ||!feof_unlocked(s)||ferror_unlocked(s))return 20;
    if(fgetc_unlocked(s)!=EOF)return 21;
    clearerr_unlocked(s);
    if(feof_unlocked(s)||ferror_unlocked(s)||fgetc_unlocked(s)!=EOF||!feof_unlocked(s))return 22;
    if(fclose(s)!=0)return 23;
    int fd=open(path,O_WRONLY);
    if(fd<0)return 24;
    s=fdopen(fd,"ae");
    if(!s || fileno_unlocked(s)!=fd ||sys6(72,fd,1,0,0,0,0)!=1 || !(sys6(72,fd,3,0,0,0,0)&O_APPEND))return 25;
    if(fprintf(s,"%c%s",'!',"final")!=6||fclose(s)!=0)return 26;
    if(sys6(72,fd,1,0,0,0,0)!=-EBADF)return 27;
    s=fopen(path,"r");
    if(!s)return 28;
    long mem=sys6(9,0,8192,3,0x22,-1,0);
    if(mem<0||sys6(10,mem+4096,4096,0,0,0,0)!=0)return 29;
    char *guard=(char *)(uintptr_t)mem+4096-7;
    if(fgets_unlocked(guard,7,s)!=guard||memcmp(guard,"start\n\0",7))return 30;
    memset(b,0xdd,sizeof(b));
    if(fgets_unlocked((char *)b,7,s)!=(char *)b||memcmp(b,"\xffQ017\n\0",7)||b[7]!=0xdd)return 31;
    if(fgets_unlocked((char *)b,20,s)!=(char *)b||memcmp(b,"partia!final\0",13)||!feof_unlocked(s))return 32;
    b[0]=0xdd;
    if(fgets_unlocked((char *)b,20,s)!=NULL||b[0]!=0xdd||fclose(s)!=0)return 33;
    if(sys6(11,mem,8192,0,0,0,0)!=0)return 34;
    s=fopen(path,"r");
    if(!s||close(fileno_unlocked(s))!=0)return 35;
    errno=0;
    if(fread_unlocked(b,1,sizeof(b),s)!=0||!ferror_unlocked(s)||feof_unlocked(s)||errno!=EBADF)return 36;
    clearerr_unlocked(s);
    if(ferror_unlocked(s)||feof_unlocked(s)||fclose(s)!=EOF)return 37;
    if(unlink(path)!=0)return 38;
    if(putchar_unlocked('o')!='o'||fputc_unlocked('k',stdout)!='k'||puts("")<0)return 39;
    return 0;
}
