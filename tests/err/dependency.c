#define _GNU_SOURCE 1
#include <errno.h>
#include <string.h>
static const char *captured;
__attribute__((constructor)) static void dependency_start(void) {
    captured=program_invocation_short_name;
    program_invocation_short_name="dependency-override";
}
int dependency_name(void) {
    return captured && !strcmp(captured,"child") &&
        !strcmp(program_invocation_short_name,"dependency-override");
}
