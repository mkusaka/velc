#ifndef VELC_PTY_H
#define VELC_PTY_H
#include <features.h>
#include <termios.h>
__VELC_BEGIN
int openpty(int *, int *, char *, const struct termios *, const struct winsize *);
int forkpty(int *, char *, const struct termios *, const struct winsize *);
__VELC_END
#endif
