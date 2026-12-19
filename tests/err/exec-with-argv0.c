/* Host fixture only: the target path is separate from its argv[0]. */
#include <stdio.h>
#include <unistd.h>

extern char **environ;

int main(int argc, char **argv)
{
    if (argc != 4)
        return 125;
    execve(argv[1], argv + 2, environ);
    perror("exec-with-argv0");
    return 126;
}
