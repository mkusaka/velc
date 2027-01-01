#define _GNU_SOURCE
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <errno.h>
#include <time.h>
#include <unistd.h>
#include <sys/mman.h>
#include <locale.h>
static unsigned ordinal;
static char *s_end,*f_end;
static const char mark[]="unmodified-zone";
struct Observation {uint32_t record;int mode,end,err;int tm[9];uint32_t padding;long east;uint32_t zone,asynchronous_pad;};
_Static_assert(sizeof(struct Observation)==72, "record");
static void row(const char *s,const char *f,int mode){
    size_t sn=strlen(s),fn=strlen(f);
    char *sp=s_end-sn-1,*fp=f_end-fn-1;
    memcpy(sp,s,sn+1);memcpy(fp,f,fn+1);
    struct tm t;
    memset(&t,0x47,sizeof(t));
    t.tm_sec=51;t.tm_min=-3;t.tm_hour=mode&2?-23:19;t.tm_mday=13;
    t.tm_mon=8;t.tm_year=77;t.tm_wday=5;t.tm_yday=333;t.tm_isdst=-7;
    t.tm_gmtoff=-76543;t.tm_zone=mark;
    errno=91;
    char *p=strptime(sp,fp,&t);
    const int error=errno;
    uint32_t pad;
    memcpy(&pad,((unsigned char *)&t)+36,4);
    struct Observation out={ordinal++,mode,p?(int)(p-sp):-1,error,{t.tm_sec,t.tm_min,t.tm_hour,t.tm_mday,t.tm_mon,
         t.tm_year,t.tm_wday,t.tm_yday,t.tm_isdst},pad,t.tm_gmtoff,t.tm_zone==mark,0};
    if(write(1,&out,sizeof(out))!=(ssize_t)sizeof(out))_Exit(3);
}
static void boundaries(int mode){
    static const char *const conv[]={"d","e","H","I","j","m","M","S","U","W","V","u","w"};
    for(unsigned j=0;j<sizeof(conv)/sizeof(*conv);j++){
        for(int i=0;i<1100;i++){
            char val[16],fmt[12];
            snprintf(val,sizeof val,"%d!",i);
            snprintf(fmt,sizeof fmt,"%%2%s!",conv[j]);
            row(val,fmt,mode);
            snprintf(fmt,sizeof fmt,"%%%s?",conv[j]); /* Force prior field to persist on literal mismatch. */
            row(val,fmt,mode);
        }
    }
    static const char *const values[]={"", " ", "+", "-", "0", "1", "68", "69", "99", "100", "1900", "1999", "2000",
      "0!", "2026z", "+00", "-00", "+1", "-1", "+68", "-69", "+10000", "-10000", "2147483647","-2147481748",
      "9999-01-07!!","000000001970-07-26!", "-00000000010-03-14", "+00000000042-07-02", "00000000000-0-1",
      "2026-07-", "2026-99-18", "2026-07-99", "2026-07-05 xyz", "077-002-003", "+120000-1-1",
      "99/12/31x", "09/03/68", "07/31/69", "Jan", "mAr", "mAY", "SeptembeR", "SEPTEMBER", "JANU",
      "Monday", "ThUrS", "Saturday", "SUN", "SuNdAy!", "Sundayx", "january+1", "2026-10", "9", "13:30:59",
      "5:12:1 pm!", "12:04:30 Am", "23 pm","am","PM","pmx", " 	", " ", "\tZ", "\r\n",
      "Fri Dec 19 23:51:33 2025!", "fri DEC 19 23:51:33 2025!", "Fri Dec 32 23:51:33 2025!",
      "1991 09 05", "2021 69 18", "20 99", "19 -03", "2 007", "69 1900 20", "19 68 2026", "20 68 1999 15",
      "-0001 +0001", "2026 1 2 trailing", " 2026 1 2", "100 68 foo", "682020", "Tue Apr 20 junk",
      "+0000","+0200","-0530","-06","+99","+9999","-0001","+0561","-00:01","Z","GMT","PST","UTC","UTC+00","uTc!","! GMT", " ÿ"};
    static const char *const formats[]={"%d","%e","%H","%I","%j","%m","%M","%S","%U","%W","%V","%u","%w",
       "%s","%1s","%0G","%1g","%G","%g","%C","%y","%Y","%+5Y","%0Y","%0C","%C %y","%y %C","%y %Y %C",
       "%C %Y %y","%C %y %Y %y","%C %y foo","%y foo","%Y %C x", "%Y %y x", "%C %Y x", "%2C%2y%4Y",
       "%F","%0F","%+005F","%6F","%7F","%10F","%200F","%Y-%m-%d","%D","%a","%b","%A","%B","%h","%b+%H","%7a",
       "%p", "%H %p", "%I %p", "%I:%M:%S %p","%r","%R","%T","%c","%x","%X","%c x", "%n", "%t", "%n%t", " %Y",
       "%Z","%z","%1z","%12Z","%Y %z","%Y %Z","%z%n","%Z %z","%Z!","", "%%","%%%","%","%+","%E","%OY","%Ey",
       "%Ec","%Od","%O","%f","%Y %Od","%p %E","%0","%18446744073709551616Y","%18446744073709551616m","%2147483648Y",
       "%Y/%Y","%Y %F","%F %Y","%C %D","%D %y","%H %r", "%I %p?"};
    for(unsigned j=0;j<sizeof(values)/sizeof(*values);j++)
        for(unsigned k=0;k<sizeof(formats)/sizeof(*formats);k++) row(values[j],formats[k],mode);
    /* %T updates each field before testing its range or following separator. */
    row("8:2:60!", "%T", mode);
    row("24:2:3", "%T", mode);
    row("8:60:3", "%T", mode);
    row("8:2:61", "%T", mode);
    row("08.02:03", "%T", mode);
    row("08:02", "%T", mode);
    row("08:02:", "%T", mode);
    row("8:2:6 PM!", "%2T %p", mode);
    char zone[16];
    for(int h=0;h<=99;h+=3)for(int m=0;m<=99;m+=4)for(int n=0;n<2;n++){
        snprintf(zone,sizeof zone,"%c%02d%02d!",n?'-':'+',h,m);
        row(zone,"%z",mode);row(zone,"%1z!",mode);row(zone,"%z?",mode);
    }
    char extreme[4096];memset(extreme,'0',sizeof extreme);
    memcpy(extreme+sizeof(extreme)-11,"0001-12-31",11);
    row(extreme,"%F",mode);
    memset(extreme,'7',sizeof extreme);extreme[4095]=0;
    row(extreme,"%s",mode);
}
int main(void){
    char *p=mmap(0,16384,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(p==MAP_FAILED||mprotect(p+4096,4096,PROT_NONE)||mprotect(p+12288,4096,PROT_NONE))return 1;
    s_end=p+4096;f_end=p+12288;
    if(setenv("TZ","UTC0",1))return 2;
    tzset();
    for(int mode=0;mode<4;mode++){
        if(!setlocale(LC_ALL,mode&1?"C.UTF-8":"C"))return 4;
        boundaries(mode);
    }
    return 0;
}
