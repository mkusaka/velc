#define _GNU_SOURCE 1
#include <errno.h>
#include <err.h>
#include <string.h>
int dependency_name(void);
int main(void) {
    if(!dependency_name()||strcmp(program_invocation_name,"private/child"))return 94;
    warnx("constructor name retained");
    return 0;
}
