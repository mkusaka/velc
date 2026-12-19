#ifndef VELC_TERMIOS_H
#define VELC_TERMIOS_H
#include <features.h>
#include <bits/types.h>
#include <sys/ioctl.h>
typedef unsigned char cc_t;
typedef unsigned int speed_t;
typedef unsigned int tcflag_t;
#define NCCS 32
#include <bits/termios.h>
__VELC_BEGIN
speed_t cfgetospeed(const struct termios *);
speed_t cfgetispeed(const struct termios *);
int cfsetospeed(struct termios *, speed_t);
int cfsetispeed(struct termios *, speed_t);
int tcgetattr(int, struct termios *);
int tcsetattr(int, int, const struct termios *);
int tcgetwinsize(int, struct winsize *);
int tcsetwinsize(int, const struct winsize *);
int tcsendbreak(int, int);
int tcdrain(int);
int tcflush(int, int);
int tcflow(int, int);
pid_t tcgetsid(int);
#ifdef __VELC_EXT
void cfmakeraw(struct termios *);
int cfsetspeed(struct termios *, speed_t);
#endif
__VELC_END
#endif
