#ifndef _SYS_MSG_H
#define _SYS_MSG_H


#include <sys/ipc.h>


#include <sys/types.h>
#include <time.h>

typedef unsigned long msgqnum_t;
typedef unsigned long msglen_t;

struct msqid_ds {
	struct ipc_perm msg_perm;
	time_t msg_stime;
	time_t msg_rtime;
	time_t msg_ctime;
	unsigned long msg_cbytes;
	msgqnum_t msg_qnum;
	msglen_t msg_qbytes;
	pid_t msg_lspid;
	pid_t msg_lrpid;
	unsigned long __unused[2];
};

#define __msg_cbytes msg_cbytes

#define MSG_NOERROR 010000
#define MSG_EXCEPT  020000

#define MSG_STAT (11 | (IPC_STAT & 0x100))
#define MSG_INFO 12
#define MSG_STAT_ANY (13 | (IPC_STAT & 0x100))

struct msginfo {
	int msgpool, msgmap, msgmax, msgmnb, msgmni, msgssz, msgtql;
	unsigned short msgseg;
};

__VELC_BEGIN
int msgctl (int, int, struct msqid_ds *);
__VELC_END
__VELC_BEGIN
int msgget (key_t, int);
__VELC_END
__VELC_BEGIN
ssize_t msgrcv (int, void *, size_t, long, int);
__VELC_END
__VELC_BEGIN
int msgsnd (int, const void *, size_t, int);
__VELC_END

#if defined(_GNU_SOURCE) || defined(_BSD_SOURCE)
struct msgbuf {
	long mtype;
	char mtext[1];
};
#endif


#endif
