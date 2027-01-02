#define _GNU_SOURCE 1
#include <stdio_ext.h>
#include <locale.h>
#include <wchar.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>

static int window(FILE *f, const char *tag, const char *expected, size_t n) {
    size_t extent=101;
    const char *p=__freadptr(f,&extent);
    if (!n) {
        if(p || extent!=101 || __freadahead(f))return 1;
    } else if(!p || extent!=n || __freadahead(f)!=n || memcmp(p,expected,n)) {
        return 2;
    }
    printf("%s %zu\n",tag,n);
    return 0;
}
static int cases(void) {
    FILE *f=tmpfile();
    if(!f||fputs("abcdefgh",f)<0||fseek(f,0,SEEK_SET))return 1;
    flockfile(f);
    if(window(f,"fresh",NULL,0)||fgetc_unlocked(f)!='a'||window(f,"cached","bcdefgh",7))return 2;
    if(ungetc('Y',f)!='Y'||ungetc('X',f)!='X'||window(f,"combined","XYbcdefgh",9))return 3;
    __freadptrinc(f,1);
    if(window(f,"after-prefix","Ybcdefgh",8))return 4;
    __freadptrinc(f,3);
    if(window(f,"after-cross-boundary","defgh",5)||ftell(f)!=3)return 5;
    __freadptrinc(f,5);
    if(window(f,"exhausted",NULL,0)||fgetc_unlocked(f)!=EOF)return 6;
    if(ungetc('Q',f)!='Q'||window(f,"after-eof","Q",1)||!__freading(f))return 7;
    if(__fpurge(f)||window(f,"purged",NULL,0)||__freading(f))return 8;
    funlockfile(f);
    if(fclose(f))return 9;
    char src[]="012345";
    f=fmemopen(src,6,"r");
    if(!f||setvbuf(f,NULL,_IONBF,0))return 10;
    flockfile(f);
    if(fgetc_unlocked(f)!='0'||window(f,"unbuffered",NULL,0)||ungetc('B',f)!='B'||
       ungetc('A',f)!='A'||window(f,"only-pushback","AB",2))return 11;
    __freadptrinc(f,1);
    if(fgetc_unlocked(f)!='B'||fgetc_unlocked(f)!='1')return 12;
    funlockfile(f);
    if(fclose(f))return 13;
    // Decode normally after calling the borrowed byte cursor on a wide C.UTF-8 FILE.
    if (!strcmp(setlocale(LC_CTYPE,NULL),"C.UTF-8")) {
        f=tmpfile();
        if(!f||fputws(L"A\u00e9B",f)<0||fseek(f,0,SEEK_SET)||fgetwc(f)!=L'A')return 14;
        flockfile(f);
        if(ungetwc(L'\u00f1',f)!=L'\u00f1'||window(f,"wide-prefix","\xc3\xb1\xc3\xa9""B",5))return 15;
        __freadptrinc(f,2);
        if(fgetwc_unlocked(f)!=L'\u00e9'||fgetwc_unlocked(f)!=L'B')return 16;
        funlockfile(f);
        if(fclose(f))return 17;
    }
    return 0;
}
static int size_in_backing(void) {
    FILE *f = tmpfile();
    size_t backing[128];
    if (!f || setvbuf(f, (char *)backing, _IOFBF, sizeof backing) ||
        fputs("hello", f) < 0 || fseek(f, 0, SEEK_SET) || fgetc(f) != 'h') return 1;
    size_t n = 0;
    const char *p = __freadptr(f, &n);
    if (!p || n != 4 || (uintptr_t)p < (uintptr_t)backing ||
        (uintptr_t)p >= (uintptr_t)backing + sizeof backing) return 2;
    if (__freadptr(f, &backing[0]) != p || backing[0] != n || fclose(f)) return 3;
    puts("size in backing 4");
    return 0;
}
int main(void) {
    if (size_in_backing()) return 30;
    int s=cases();if(s)return 32+s;
    if(!setlocale(LC_ALL,"C.UTF-8"))return 80;
    s=cases();return s?80+s:0;
}
