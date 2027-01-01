#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <unistd.h>

int main(void)
{
    int fd = open(".", O_RDONLY);
    if (fd < 0) return 2;
    errno = EBUSY;
    long path = pathconf(".", _PC_ASYNC_IO);
    int path_errno = errno;
    errno = EBUSY;
    long file = fpathconf(fd, _PC_ASYNC_IO);
    int file_errno = errno;
    if (close(fd) || path != -1 || file != -1) return 3;
    printf("supported -1: pathconf errno=%d, fpathconf errno=%d\n", path_errno, file_errno);
    if (path_errno == EBUSY && file_errno == EBUSY) return 0;
    if (path_errno == EINVAL && file_errno == EINVAL) return 17;
    return 4;
}
