#define _GNU_SOURCE
#include <getopt.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <time.h>
#include <unistd.h>

/* Mutable C data must be identical whether accessed as an application
 * copy relocation or via the runtime's own GOT. Merely initializing the
 * copy once would break each of these write/read sequences. */
static char alt[] = "VELC_ALT=yes";
static char *replacement[]={alt,NULL};
int main(int argc,char **argv) {
    if (argc!=2 || !argv[0] || !environ || !*environ || !getenv("VELC_TEST"))
        return 71;
    if (!stdout || !stdin || !stderr || fileno(stdin)!=0 || fileno(stdout)!=1 ||
        fileno(stderr)!=2) return 72;
    environ=replacement;
    if (!getenv("VELC_ALT") || strcmp(getenv("VELC_ALT"),"yes") ||
        getenv("VELC_TEST")) return 73;
    if (setenv("TZ","JST-9",1)!=0 || environ==replacement ||
        !environ[1] || strcmp(environ[1],"TZ=JST-9")) return 74;
    tzset();
    if (timezone!=-32400 || daylight || !tzname[0] || strcmp(tzname[0],"JST"))
        return 75;
    if (setenv("TZ","EST5EDT,M3.2.0,M11.1.0",1)!=0) return 76;
    tzset();
    if (timezone!=18000 || !daylight || strcmp(tzname[0],"EST") ||
        strcmp(tzname[1],"EDT")) return 77;
    if (optind!=1 || opterr!=1 || optarg) return 78;
    char arg0[]="cmd",arg1[]="-x",arg2[]="pick";
    char *args[]={arg0,arg1,arg2,NULL};
    optind=0;
    if (getopt(3,args,"x:")!='x' || optarg!=arg2 || optind!=3) return 79;
    if (clearenv()!=0 || environ || getenv("TZ")) return 80;
    if (write(1,"copy\n",5)!=5) return 81;
    return 43;
}
