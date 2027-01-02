/* One isolated caller per link. Keep calls to other library roots out of witnesses. */
#define _GNU_SOURCE 1
#include <arpa/inet.h>
#include <fenv.h>
#include <iconv.h>
#include <locale.h>
#include <math.h>
#include <netdb.h>
#include <pthread.h>
#include <regex.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <wchar.h>

static __attribute__((unused)) int cmp(const void *a, const void *b)
{
    return (*(const int *)a > *(const int *)b) - (*(const int *)a < *(const int *)b);
}

static __attribute__((unused)) void *identity(void *x) { return x; }

int main(int argc, char **argv)
{
    (void)argc;
    (void)argv;
#define WITNESS(...) do { __VA_ARGS__ } while (0)
    ROOT;
    return 0;
}
