#include <sys/signalfd.h>
#include <stddef.h>
const unsigned long layout[]={sizeof(sigset_t),sizeof(struct signalfd_siginfo),
__alignof__(struct signalfd_siginfo),offsetof(struct signalfd_siginfo,ssi_pid),
offsetof(struct signalfd_siginfo,ssi_ptr),offsetof(struct signalfd_siginfo,ssi_addr_lsb),
offsetof(struct signalfd_siginfo,ssi_syscall),offsetof(struct signalfd_siginfo,ssi_call_addr),
offsetof(struct signalfd_siginfo,ssi_arch),offsetof(struct signalfd_siginfo,__pad),
SFD_NONBLOCK,SFD_CLOEXEC};
int (*f)(int,const sigset_t *,int)=signalfd;
