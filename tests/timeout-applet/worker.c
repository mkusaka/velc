#define _POSIX_C_SOURCE 200809L
#include <string.h>
#include <time.h>
#include <unistd.h>
int main(int argc,char **argv)
{
    if (argc!=2) return 93;
    if (!strcmp(argv[1],"fast")) {
        if (write(1,"fast\n",5)!=5) return 94;
        return 7;
    }
    if (strcmp(argv[1],"slow") || write(1,"slow-ready\n",11)!=11) return 95;
    struct timespec ts={4,0};
    nanosleep(&ts,0);
    return 96; /* The genuine watcher must deliver SIGTERM first. */
}
