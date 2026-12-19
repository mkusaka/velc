#define _GNU_SOURCE
#include <stdio.h>
#include <ctype.h>
#include <errno.h>
#include <fenv.h>
#include <float.h>
#include <locale.h>
#include <pthread.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
_Static_assert(sizeof(long double)==16&&LDBL_MANT_DIG==64&&LDBL_MAX_EXP==16384,"binary80");
static int vstring(const char *s,const char *fmt,...) {
    va_list ap;va_start(ap,fmt);int r=vsscanf(s,fmt,ap);va_end(ap);return r;
}
static int vfile(FILE *f,const char *fmt,...) {
    va_list ap;va_start(ap,fmt);int r=vfscanf(f,fmt,ap);va_end(ap);return r;
}
struct R {
    uint32_t id;
    uint8_t mode,locale,api,form;
    int32_t ret,used,errno_value,flags,remaining;
    uint32_t reserved;
    unsigned char bytes[16];
};
_Static_assert(sizeof(struct R)==48,"wire size");
static const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
static const char *const input[]={
    "", " ", "0", "-0", "+", " + ", " .", "-.", "12.375", "12.375z","\t-12.375!",
    "1.2e3@","1.2E+","1.2e-?", "1.2e", "1.2e--1", "0x", "-0x.", "0x1p", "0X1P-", "0x1p8.",
    "0x1.0000000000000002p0!", "0x1.0000000000000001p0", "0x1.ffffffffffffffffp16383!",
    "0x1.fffffffffffffffep16383?", "0x1p-16382", "0x1p-16446z", "0x1p-16445","-0x1p-16445 ",
    "1e-1000000","-1e-1000000","1e1000000","-1e1000000","1e-4951","3.64e-4951",
    "1e-16573","-1e-16573","Inf","i","in","inf!","infi","infinit","-INFINITY?",
    "NaN","n","na","nan(0)","nan(", "nan(a_09)!", "nan(?)", "nan(a_09)",
    "10000000000000000001X","-18446744073709551615", "18446744073709551617",
    "1.0000000000000000000542101086242752217003726400434970855712890625",
};
static const char *const formats[][2] = {
    {"%Lf%n","%*Lf%n"},{"%1Le%n","%*1Le%n"},{"%2LA%n","%*2LA%n"},{"%3Lg%n","%*3Lg%n"},
    {"%4LG%n","%*4LG%n"},{"%5LE%n","%*5LE%n"},{"%6La%n","%*6La%n"},{"%7LF%n","%*7LF%n"},
    {"%20Lf%n","%*20Lf%n"},{"%35Lg%n","%*35Lg%n"},
};
static int matrix(void){
    char *mem=mmap(0,8192,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(mem==MAP_FAILED||mprotect(mem+4096,4096,PROT_NONE))return 1;
    for(unsigned loc=0;loc<2;loc++){
        if(!setlocale(LC_ALL,loc?"C.UTF-8":"C")) return 2;
        for(unsigned id=0;id<sizeof input/sizeof *input;id++){
            size_t len=strlen(input[id]);
            char *s=mem+4095-len;
            memcpy(s,input[id],len+1);
            for(unsigned f=0;f<sizeof formats/sizeof *formats;f++) for(unsigned mode=0;mode<4;mode++)
            for(unsigned api=0;api<3;api++) for(unsigned discard=0;discard<2;discard++){
                FILE *fp=0;
                if(api==1) fp=fmemopen(s,len,"r");
                if(api==2) {
                    int desc[2]; if(pipe(desc)) return 3;
                    if(write(desc[1],s,len)!=(ssize_t)len||close(desc[1]))return 4;
                    fp=fdopen(desc[0],"r");
                }
                if(api&&!fp)return 5;
                if(fesetround(modes[mode])||feclearexcept(FE_ALL_EXCEPT))return 6;
                union {long double fp; unsigned char raw[16];} value;
                memset(value.raw,0xA5,sizeof(value.raw));
                int used=-99;
                errno=97;
                int n;
                if(api) {
                    if(discard)n=vfile(fp,formats[f][discard],&used);
                    else n=vfile(fp,formats[f][discard],&value.fp,&used);
                }else{
                    if(discard)n=vstring(s,formats[f][discard],&used);
                    else n=vstring(s,formats[f][discard],&value.fp,&used);
                }
                struct R row={(uint32_t)id,(uint8_t)mode,(uint8_t)loc,(uint8_t)api,(uint8_t)(2*f+discard),
                    n,used,errno,fetestexcept(FE_ALL_EXCEPT),-2,0,{0}};
                memcpy(row.bytes,value.raw,16);
                if(api){
                    row.remaining=fgetc(fp);
                    if(fclose(fp))return 7;
                }
                if(write(1,&row,sizeof(row))!=(ssize_t)sizeof(row))return 8;
            }
        }
    }
    return 0;
}
static char wide[20000],deep[20000];
static void *thread(void *arg) {
    (void)arg;
    const char *vals[]={ "12","12.375","0x1.0000000000000002p0","1e-4951",wide,deep };
    const long double values[]={12.0L,12.375L,0x1.0000000000000002p0L,0,12.375L,0};
    const int errs[]={91,91,91,ERANGE,91,ERANGE};
    for(unsigned k=0;k<sizeof vals/sizeof *vals;k++) {
        for(unsigned f=0;f<2;f++){
            long double value=1;
            int used=-1,ret;
            FILE *fp=f?fmemopen((void *)vals[k],strlen(vals[k]),"r"):0;
            if(f&&!fp)return(void *)(uintptr_t)90;
            errno=91;
            if(f)ret=fscanf(fp,"%Lf%n",&value,&used);
            else ret=sscanf(vals[k],"%Lf%n",&value,&used);
            if(ret!=1||used!=(int)strlen(vals[k])||value!=values[k]||errno!=errs[k]) return (void *)(uintptr_t)(10+2*k+f);
            if(f&&fclose(fp))return(void *)(uintptr_t)91;
        }
    }
    return 0;
}
static int stack(void) {
    memset(wide,'0',sizeof wide);memcpy(wide+sizeof(wide)-7,"12.375",7);
    memset(deep,'1',sizeof deep);memcpy(deep+sizeof(deep)-8,"e-27000",8);
    void *base=mmap(0,24576,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(base==MAP_FAILED||mprotect((char *)base+4096,16384,PROT_READ|PROT_WRITE))return 50;
    pthread_attr_t attr;pthread_t t;void *result=0;
    if(pthread_attr_init(&attr)||pthread_attr_setstack(&attr,(char*)base+4096,16384))return 51;
    if(pthread_create(&t,&attr,thread,0)||pthread_join(t,&result))return 52;
    return (int)(uintptr_t)result;
}
int main(int argc,char **argv){(void)argv;return argc==1?matrix():stack();}
