#define _GNU_SOURCE 1
#include <shadow.h>
#include <stdio.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>
#include <stdint.h>
#include <errno.h>
struct ins {uint16_t code;uint8_t jt,jf;uint32_t k;};
struct prog {unsigned short n;struct ins*p;};
#define DENY(n) {0x15,0,1,n},{0x06,0,0,0x00030000}
static int guard(void){
 struct ins i[]={{0x20,0,0,4},{0x15,1,0,0xc000003e},{0x06,0,0,0x00030000},{0x20,0,0,0},
 DENY(SYS_open),DENY(SYS_openat),DENY(SYS_openat2),DENY(SYS_creat),DENY(SYS_socket),
 DENY(SYS_connect),DENY(SYS_execve),DENY(425),{0x06,0,0,0x7fff0000}};
 struct prog p={sizeof i/sizeof *i,i};
 return syscall(157L,38L,1L,0L,0L,0L)==0&&syscall(317L,1L,0L,&p)==0;
}
int main(void){
 if(!guard())return 77;
 char input[]="fake-user:synthetic:12:0::7:9223372036854775807:2:\ninvalid\nnext:sample:::::::\nlast:x:::::::";
 FILE *in=fmemopen(input,sizeof input-1,"r"); if(!in)return 1;
 struct spwd *a=fgetspent(in);
 if(!a||strcmp(a->sp_namp,"fake-user")||strcmp(a->sp_pwdp,"synthetic")||a->sp_lstchg!=12||a->sp_min!=0||a->sp_max!=-1||a->sp_warn!=7||a->sp_inact!=INT64_MAX||a->sp_expire!=2||a->sp_flag!=UINT64_MAX)return 2;
 if(fgetspent(in))return 3;
 if(fgetspent(in)!=a||strcmp(a->sp_namp,"next")||a->sp_flag!=UINT64_MAX||a->sp_min!=-1)return 4;
 if(fgetspent(in)||fgetspent(in)||fclose(in))return 5;
 char buf[128]={0}; FILE *out=fmemopen(buf,sizeof buf,"w");if(!out)return 6;
 struct spwd val={0,"fake",0,-1,-2,0,123,-1,UINT64_MAX-1};
 if(putspent(&val,out)||fclose(out)||strcmp(buf,":fake:0::-2:0:123::18446744073709551614\n"))return 7;
 if(write(1,buf,strlen(buf))!=(ssize_t)strlen(buf))return 8;
 return 0;
}
