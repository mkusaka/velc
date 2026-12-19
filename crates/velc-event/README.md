# Linux x86-64 event descriptors

Native epoll, eventfd and timerfd objects do not depend on a host runtime.
The error interval, ENOSYS fallback selection, short 64-bit transfer, legacy
epoll size check and timer syscall selection run through Verus-checked
decisions. Kernel scheduling, Rust/asm ABI, pointer storage, and cancellation
are not proven. The current libc has no POSIX thread cancellation mechanism.
Local fixtures use private event counter, epoll set, pipe and monotonic
timer descriptors, not a network socket or a host clock modification.
