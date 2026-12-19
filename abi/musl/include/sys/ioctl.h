#ifndef VELC_SYS_IOCTL_H
#define VELC_SYS_IOCTL_H
#include <features.h>
struct winsize { unsigned short ws_row, ws_col, ws_xpixel, ws_ypixel; };
#define TIOCGWINSZ 0x5413
#define TIOCSWINSZ 0x5414
#define FIONREAD 0x541b
#define FIONBIO 0x5421
#define TIOCINQ FIONREAD
#define FIOCLEX 0x5451
#define FIONCLEX 0x5450
#define SIOCATMARK 0x8905
__VELC_BEGIN
int ioctl(int, int, ...);
#define TCGETS 0x5401
#define TCSETS 0x5402
#define TCSETSW 0x5403
#define TCSETSF 0x5404
#define TCSBRK 0x5409
#define TCXONC 0x540a
#define TCFLSH 0x540b
#define TIOCSCTTY 0x540e
#define TIOCGPGRP 0x540f
#define TIOCSPGRP 0x5410
#define TIOCGSID 0x5429
#define TIOCGPTN 0x80045430
#define TIOCSPTLCK 0x40045431
__VELC_END
#endif
