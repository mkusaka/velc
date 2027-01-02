#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <wchar.h>
#include <wctype.h>

static const wint_t ascii[8] = {0, 9, '\n', ' ', '0', 'x', 13, 127};
static const wint_t rare[8] = {0x85, 0xa0, 0x1680, 0x2006, 0x2007, 0x205f, 0x3000, WEOF};
static const wchar_t plain[] = L"1.5!";
static const wchar_t spaced[] = L" \t1.5!";
static const wchar_t unicode_space[] = L"\u200a\u20291.5!";
static const wchar_t rejected[] = L"\u20071.5!";
static const wchar_t long_text[] = L"3.14159265358979323846264338327950288419716939937510582097494459!";
static volatile unsigned sum_sink;
static volatile double double_sink;
static volatile long double extended_sink;

static uint64_t ns(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC_RAW, &t)) exit(1);
    return (uint64_t)t.tv_sec*1000000000 + t.tv_nsec;
}

#define TIME(label,n,op) do {                                       \
    unsigned count = timed ? (n) : 1;                               \
    uint64_t start = ns();                                          \
    for (unsigned i=0; i<count; ++i) { op; }                         \
    if (timed) printf("%s %llu %u\n",(label),                        \
                      (unsigned long long)(ns()-start),count);      \
} while(0)

int main(int argc, char **argv) {
    (void)argv;
    int timed = argc > 1;
    unsigned sa=0, su=0;
    TIME("iswspace/ascii",262144,sa += iswspace(ascii[i%8]) != 0);
    TIME("iswspace/rare",262144,su += iswspace(rare[i%8]) != 0);
    if (timed && (sa!=4*32768 || su!=4*32768)) return 2;
    sum_sink=sa+su;
    wchar_t *end = NULL;
    TIME("wcstod/plain",32768,double_sink=wcstod(plain,&end));
    if (double_sink!=1.5 || *end!=L'!') return 3;
    TIME("wcstod/space",32768,double_sink=wcstod(spaced,&end));
    if (double_sink!=1.5 || *end!=L'!') return 4;
    TIME("wcstod/unicode-prefix",32768,double_sink=wcstod(unicode_space,&end));
    if (double_sink!=1.5 || *end!=L'!') return 5;
    TIME("wcstod/nonspace",32768,double_sink=wcstod(rejected,&end));
    if (double_sink!=0 || end!=rejected) return 6;
    TIME("wcstod/decimal-long",8192,double_sink=wcstod(long_text,&end));
    if (double_sink<3.14 || double_sink>3.15 || *end!=L'!') return 7;
    TIME("wcstold/space",32768,extended_sink=wcstold(spaced,&end));
    if (extended_sink!=1.5L || *end!=L'!') return 8;
    wchar_t s[3]={0};
    TIME("swscanf/space",8192,sum_sink=swscanf(unicode_space,L"%2ls",s));
    if (sum_sink!=1 || s[0]!=L'1' || s[1]!=L'.' || s[2]) return 9;
    return 0;
}
