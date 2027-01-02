#include <errno.h>
#include <iconv.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#define C(c,n) do{if(!(c))return n;}while(0)
static uint64_t h=14695981039346656037ULL;
static void put(unsigned v){h^=v;h*=1099511628211ULL;}
static iconv_t open_(const char *to,const char *from){return iconv_open(to,from);}
static size_t one(iconv_t cd,const void *p,size_t n,void *q,size_t m,size_t *used,size_t *written){
 char *in=(char *)p,*out=q;
 size_t a=n,b=m;
 size_t r=iconv(cd,&in,&a,&out,&b);
 *used=in-(char *)p;*written=out-(char *)q;
 if(*used!=n-a || *written!=m-b)return (size_t)-2;
 return r;
}
int main(void){
 const char *encodings[]={
  "iso88592","iso88593","iso88594","iso88595","iso88596","iso88597","iso88598",
  "iso88599","iso885910","iso885911","iso885913","iso885914","iso885915","iso885916",
  "cp1250","cp1251","cp1252","cp1253","cp1254","cp1255","cp1256","cp1257","cp1258",
  "koi8r","koi8u","cp437","cp850","cp858","cp866","ibm1047"
 };
 char area[64],dst[64];size_t used,written,r;
 C(open_("UTF-8//TRANSLIT","UTF-8")== (iconv_t)-1 && errno==EINVAL,101);
 C(open_("bad-codeset","ASCII")== (iconv_t)-1 && errno==EINVAL,102);
 C(open_("UTF-8","EUC-KR/")== (iconv_t)-1 && errno==EINVAL,139);
 C(open_("UTF-8","windows-12529")== (iconv_t)-1 && errno==EINVAL,140);
 iconv_t alias=open_("-uTf-8","WiNdOwS_1252");C(alias!=(iconv_t)-1,141);
 r=one(alias,"\x80",1,area,4,&used,&written);
 C(!r&&used==1&&written==3&&!memcmp(area,"\xe2\x82\xac",3)&&!iconv_close(alias),142);
 iconv_t a=open_("UTF--8","utf_32le"), b=open_("UCS-4LE",""),u=open_("UTF-16LE","wchar_t");
 C(a!=(iconv_t)-1 && b!=(iconv_t)-1 && u!=(iconv_t)-1,103);
 C(setlocale(LC_CTYPE,"C")!=0,104);
 for(uint32_t c=0;c<0x110000;c++){
  if(c>=0xd800 && c<=0xdfff)continue;
  uint32_t back=0xffffffff;
  r=one(a,&c,4,area,4,&used,&written);
  C(r==0 && used==4 && written>=1 && written<=4,105);
  for(size_t i=0;i<written;i++)put((unsigned char)area[i]);
  r=one(b,area,written,&back,4,&used,&written);
  C(r==0 && written==4 && back==c,106);
  r=one(u,&c,4,area,4,&used,&written);
  C(r==0 && used==4 && written==(c>=65536?4u:2u),107);
  for(size_t i=0;i<written;i++)put((unsigned char)area[i]);
 }
 C(iconv_close(a)==0 && iconv_close(u)==0,108);
 for(unsigned c=0;c<65536;c++){
  unsigned char in[2]={c>>8,c};
  memset(area,0xa7,8);errno=177;
  r=one(b,in,2,area,8,&used,&written);
  put(r);put(errno);put(used);put(written);
  for(unsigned j=0;j<8;j++)put((unsigned char)area[j]);
 }
 C(iconv_close(b)==0,109);
 iconv_t d=open_("UTF-8","UTF-16"),e=open_("UTF-8","UTF-32"),t=open_("UTF-16","UTF-8");
 C(d!=(iconv_t)-1&&e!=(iconv_t)-1&&t!=(iconv_t)-1,110);
 static const unsigned char in16[]={0xff,0xfe,0x41,0,0x3d,0xd8,0,0xde};
 r=one(d,in16,8,area,0,&used,&written);C(r==(size_t)-1&&errno==E2BIG&&used==2&&written==0,111);
 r=one(d,in16+2,6,area,1,&used,&written);C(r==(size_t)-1&&errno==E2BIG&&used==2&&written==1&&area[0]=='A',112);
 C(iconv(d,0,0,0,0)==0,113);
 r=one(d,in16+4,3,area,4,&used,&written);C(r==(size_t)-1&&errno==EINVAL&&!used&&!written,114);
 r=one(d,in16+4,4,area,4,&used,&written);C(r==0&&used==4&&written==4&&!memcmp(area,"\xf0\x9f\x98\x80",4),115);
 r=one(t,area,4,dst,4,&used,&written);C(r==0&&used==4&&written==4&&!memcmp(dst,"\xd8\x3d\xde\x00",4),116);
 static const unsigned char in32[]={0xff,0xfe,0,0,0x41,0,0,0};
 r=one(e,in32,4,area,0,&used,&written);C(r==0&&used==4&&!written,117);
 r=one(e,in32+4,4,area,1,&used,&written);C(r==0&&used==4&&written==1&&area[0]=='A',118);
 C(iconv_close(d)==0&&iconv_close(e)==0&&iconv_close(t)==0,119);
 const char utf[]="X\xc3\xa9\xf0\x9f\x98\x80";
 const char *to[]={"ASCII","latin1","UCS-2LE"};
 const size_t sub[]={2,1,0};
 for(unsigned j=0;j<3;j++){
  a=open_(to[j],"UTF-8");C(a!=(iconv_t)-1,120);
  memset(area,0x63,sizeof(area));r=one(a,utf,7,area,sizeof(area),&used,&written);
  C(r==sub[j]&&used==7&&written==(j==2?6u:3u),121);
  for(size_t k=0;k<written;k++)put((unsigned char)area[k]);
  C(iconv_close(a)==0,122);
 }
 for(unsigned j=0;j<sizeof(encodings)/sizeof(*encodings);j++){
  const char *page=encodings[j];
  a=open_("UTF-32LE",page);b=open_(page,"UTF-32LE");
  iconv_t fast=open_("UTF-8",page);C(a!=(iconv_t)-1&&b!=(iconv_t)-1&&fast!=(iconv_t)-1,123);
  for(unsigned v=0;v<256;v++){
   unsigned char byte=v,out=0;uint32_t c=0;
   for(size_t room=0;room<=3;room++){
    memset(dst,0xa7,4);errno=177;
    r=one(fast,&byte,1,dst,room,&used,&written);
    put(r);put(errno);put(used);put(written);
    for(size_t i=0;i<4;i++)put((unsigned char)dst[i]);
   }
   r=one(a,&byte,1,&c,4,&used,&written);
   if(r==(size_t)-1){C(errno==EILSEQ&&!used&&!written,124);put(0xffffffff);continue;}
   C(r==0&&used==1&&written==4,125);
   r=one(b,&c,4,&out,1,&used,&written);
   C(r==0&&used==4&&written==1,126);put(c);put(out);
  }
  C(iconv_close(a)==0&&iconv_close(b)==0&&iconv_close(fast)==0,127);
 }
 const char *single[]={"ISO-8859-1","ISO-8859-15","ASCII"};
 for(unsigned j=0;j<3;j++){
  a=open_("UTF-8",single[j]);C(a!=(iconv_t)-1,129);
  const char src[]="A\xa4";
  const char *expected=j?"A\xe2\x82\xac":"A\xc2\xa4";
  size_t need=j?4:3;
  for(size_t room=1;room<=need;room++){
   memset(area,0x63,sizeof area);
   r=one(a,src,2,area,room,&used,&written);
   if(j==2||room<need){
    C(r==(size_t)-1&&errno==(j==2?EILSEQ:E2BIG),130);
    C(used==1&&written==1&&area[0]=='A'&&area[1]==0x63&&area[2]==0x63,131);
    if(j!=2){
     r=one(a,src+1,1,area+1,need-1,&used,&written);
     C(!r&&used==1&&written==need-1&&!memcmp(area,expected,need)&&area[need]==0x63,134);
    }
   }else C(!r&&used==2&&written==need&&!memcmp(area,expected,need),132);
  }
  if(j==0){
   memcpy(area+1,"\xe9X!",4);
   r=one(a,area+1,2,area,3,&used,&written);
   C(!r&&used==2&&written==3&&!memcmp(area,"\xc3\xa9X!",4),138);
  }
  C(iconv_close(a)==0,133);
 }
 /* A zero table entry denotes NUL for byte zero and an error for an unmapped byte. */
 a=open_("UTF-8","ISO-8859-3");C(a!=(iconv_t)-1,135);
 for(size_t room=1;room<=2;room++){
  memset(area,0x63,sizeof area);
  r=one(a,"\0\xa5",2,area,room,&used,&written);
  C(r==(size_t)-1&&errno==EILSEQ&&used==1&&written==1&&!area[0]&&area[1]==0x63,136);
 }
 C(iconv_close(a)==0,137);
 C(!strcmp(setlocale(LC_CTYPE,0),"C"),128);
 printf("%016llx\n",(unsigned long long)h);
 return 61;
}
