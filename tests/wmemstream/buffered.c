#define _GNU_SOURCE 1
#include <stdio.h>
#include <stdio_ext.h>
#include <locale.h>
#include <wchar.h>
#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static void emit(FILE *f, const char *step, wchar_t *s, size_t len) {
    printf("%s len=%zu before=%ld pending=%zu cap=%zu line=%d first=%x\n",
        step,len,ftell(f),__fpending(f),__fbufsize(f),__flbf(f),(unsigned int)*s);
}
static int null_profile(void) {
    wchar_t *s=NULL; size_t len=0;
    FILE *f=open_wmemstream(&s,&len);
    if(!f || setvbuf(f,NULL,_IOFBF,5000))return 1;
    emit(f,"null-initial",s,len);
    if(fputwc(L'\u00e9',f)==WEOF)return 2;
    emit(f,"null-write",s,len);
    if(fclose(f)||len!=1||s[0]!=L'\u00e9'||s[1])return 3;
    free(s); return 0;
}
static int small_profile(size_t bytes) {
    unsigned char backing[14];
    memset(backing,0xa5,sizeof backing);
    wchar_t *s=NULL; size_t len=0;
    FILE *f=open_wmemstream(&s,&len); if(!f)return 4;
    int configured=setvbuf(f,(char*)backing+2,_IOLBF,bytes);
    printf("small %zu status=%d\n",bytes,configured);
    if(fputwc(L'x',f)==WEOF)return 5;
    emit(f,"small-write",s,len);
    if(fclose(f)||len!=1||s[0]!=L'x'||s[1])return 6;
    if(backing[1]!=0xa5||backing[2+bytes]!=0xa5)return 7;
    free(s); return 0;
}
static int full_profile(void) {
    unsigned char backing[46];
    memset(backing,0xa5,sizeof backing);
    wchar_t *s=NULL;size_t len=99;
    FILE *f=open_wmemstream(&s,&len);
    if(!f||setvbuf(f,(char*)backing+3,_IOFBF,40))return 8;
    errno=0;
    if(fileno(f)!=-1||errno!=EBADF)return 9;
    if(fputwc(L'\u00e9',f)==WEOF||fwprintf(f,L"%ls",L"\U0001f601")!=1)return 10;
    emit(f,"buffered before",s,len);
    if(fflush(f)||len!=2||s[0]!=L'\u00e9'||s[1]!=L'\U0001f601'||s[2])return 11;
    emit(f,"buffered after",s,len);
    if(fseek(f,5,SEEK_SET)||fputwc(L'z',f)==WEOF)return 12;
    emit(f,"hole pending",s,len);
    if(fseek(f,-2,SEEK_END)||ftell(f)!=4||len!=6||s[2]||s[3]||s[4]||s[5]!=L'z'||s[6])return 13;
    if(fputwc(L'y',f)==WEOF||fclose(f)||len!=5||s[4]!=L'y'||s[5]!=L'z'||s[6])return 14;
    if(backing[2]!=0xa5||backing[43]!=0xa5)return 15;
    free(s);return 0;
}
static int line_profile(void) {
    char backing[24];
    wchar_t *s=NULL;size_t len=0;
    FILE *f=open_wmemstream(&s,&len);if(!f||setvbuf(f,backing,_IOLBF,sizeof backing))return 16;
    if(fputwc(L'\u00f1',f)==WEOF)return 17;
    emit(f,"line pending",s,len);
    if(fputws(L"\n\u00e9",f)<0||len!=2||s[0]!=L'\u00f1'||s[1]!=L'\n'||s[2])return 18;
    emit(f,"line flushed",s,len);
    if(fclose(f)||len!=3||s[2]!=L'\u00e9'||s[3])return 19;
    free(s);return 0;
}
int main(void) {
    if(!setlocale(LC_ALL,"C.UTF-8"))return 30;
    int s;
    if((s=null_profile())||(s=small_profile(7))||(s=small_profile(8))||
       (s=full_profile())||(s=line_profile()))return s;
    return 0;
}
